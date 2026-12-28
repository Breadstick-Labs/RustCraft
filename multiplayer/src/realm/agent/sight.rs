//! Only first-surface labels and the active tool's crosshair reading leave
//! the host. Never serialize a world, entity, peer or block state.
use crate::realm::Layer;
use glam::Vec3;
use rustcraft_survival::{
    dragon::{Dragon, Phase},
    life::{Body, Creature},
};
use rustcraft_voxel::{Block, player::Player};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const RANGE: f32 = 16.;
const HALF_WIDTH: i32 = 5;
const HALF_HEIGHT: i32 = 3;

fn material(block: Block) -> String {
    // Color is visible to graphical players. Give a farmer the same cue
    // without exposing age counters or hidden growth progress.
    if let Some(age) = block.wheat_age() {
        return if age == 7 {
            "Ripe wheat"
        } else {
            "Growing wheat"
        }
        .into();
    }
    // Collapse orientation, machine internals and visual lookalikes.
    let visible = match block {
        Block::InfestedStone => Block::Stone,
        b if b.is_water() => Block::Water,
        b if b.is_lava() => Block::Lava,
        Block::PoweredRepeater => Block::Repeater,
        _ => Block::from_launch_id(block.launch_id()).unwrap_or(block),
    };
    format!("{visible:?}")
}

struct Figure {
    label: String,
    offset: Vec3,
    radius: f32,
}

impl Figure {
    fn covers(&self, direction: Vec3, distance: f32) -> bool {
        let depth = self.offset.dot(direction);
        depth > 0.
            && depth < distance
            && (self.offset - direction * depth).length_squared() < self.radius.powi(2)
    }
}

fn figures(layer: &Layer, player: &Player, peers: impl Iterator<Item = [f32; 3]>) -> Vec<Figure> {
    let mut figures = vec![];
    let mut add = |label: String, at: [f32; 3], height: f32, radius: f32| {
        let offset = Vec3::from(at) + Vec3::Y * height - player.eye();
        if (0.05..=RANGE).contains(&offset.length()) {
            figures.push(Figure {
                label,
                offset,
                radius,
            });
        }
    };
    for feet in peers {
        add("Player".into(), feet, 1., 0.45);
    }
    for e in layer.life.visible(player.feet) {
        let (label, height, radius) = match e.body {
            Body::Drop(s) => {
                let name = rustcraft_survival::item(s.id).map_or("item", |i| i.name);
                (format!("Dropped {name}"), 0.22, 0.18)
            }
            Body::Creature(_) if e.zombie_villager().is_some() => {
                ("Zombie Villager".into(), 0.98, 0.45)
            }
            Body::Young(_) if e.zombie_villager().is_some() => {
                ("Young Zombie Villager".into(), 0.49, 0.25)
            }
            Body::Creature(Creature::Shulker) => ("Shulker".into(), 0.5, 0.5),
            Body::Creature(Creature::Horse) => ("Horse".into(), 0.8, 0.69825),
            Body::Young(Creature::Horse) => ("Foal".into(), 0.56, 0.48875),
            Body::Creature(k) => {
                let height = match k {
                    Creature::Chicken | Creature::Spider | Creature::CaveSpider => 0.36,
                    Creature::Enderman => 1.4,
                    _ => 0.7,
                };
                (format!("{k:?}"), height, 0.45)
            }
            Body::Young(k) => (format!("Young {k:?}"), 0.35, 0.25),
            Body::SaddledPig => ("Saddled pig".into(), 0.7, 0.45),
            Body::ChargedCreeper => ("Charged creeper".into(), 0.7, 0.45),
            Body::Vehicle(kind, _) => (format!("{kind:?}"), 0.3, 0.5),
            Body::Missile { arrow: true, .. } => ("Arrow".into(), 0., 0.1),
            Body::Missile { arrow: false, .. } => ("Snowball".into(), 0., 0.125),
            Body::Shot { kind, .. } => match kind {
                rustcraft_survival::life::ShotKind::WindCharge => {
                    ("Wind charge".into(), 0., 0.15625)
                }
                rustcraft_survival::life::ShotKind::Potion => ("Splash potion".into(), 0., 0.125),
                rustcraft_survival::life::ShotKind::Skull => ("Wither skull".into(), 0., 0.15625),
                rustcraft_survival::life::ShotKind::BlueSkull => {
                    ("Blue wither skull".into(), 0., 0.15625)
                }
                rustcraft_survival::life::ShotKind::DragonFireball => {
                    ("Dragon fireball".into(), 0., 0.5)
                }
                rustcraft_survival::life::ShotKind::Fangs => ("Evoker fangs".into(), 0.4, 0.25),
                rustcraft_survival::life::ShotKind::SmallFireball => {
                    ("Small fireball".into(), 0., 0.15625)
                }
                rustcraft_survival::life::ShotKind::Fireball => ("Fireball".into(), 0., 0.5),
                rustcraft_survival::life::ShotKind::Spit => ("Llama spit".into(), 0., 0.125),
                rustcraft_survival::life::ShotKind::IceBall => ("Ice ball".into(), 0., 0.125),
                rustcraft_survival::life::ShotKind::Trident => ("Trident".into(), 0., 0.25),
            },
            Body::ShulkerBullet { .. } => ("Shulker bullet".into(), 0., 0.15625),
            Body::Thrown { .. } => ("Thrown item".into(), 0., 0.1),
            Body::FallingBlock { id, .. } => (format!("Falling block {id}"), 0., 0.49),
            Body::PrimedTnt(_) => ("Primed TNT".into(), 0., 0.49),
        };
        add(label, e.at, height, radius);
    }
    let encounter = layer.life.encounter.view(player.feet);
    for at in encounter.eyes {
        add("Eye".into(), at, 0., 0.2);
    }
    for at in encounter.rewards {
        add("Experience".into(), at, 0., 0.2);
    }
    for d in encounter.summons {
        add("Dragon".into(), d.position, 0., 1.5);
    }
    if let Some(d) = encounter.dragon {
        if d.phase != Phase::Finished {
            add("Dragon".into(), d.position, 0., 1.5);
        }
        for at in d.summoning_crystals() {
            add("Crystal".into(), at, 0., 0.75);
        }
        for (i, at) in Dragon::crystal_positions(layer.world.seed())
            .into_iter()
            .enumerate()
        {
            if d.crystals & (1 << i) != 0 {
                add("Crystal".into(), at, 0., 0.75);
            }
        }
    }
    figures.sort_by(|a, b| {
        a.offset
            .length_squared()
            .total_cmp(&b.offset.length_squared())
    });
    figures
}

fn bearing(player: &Player, dir: Vec3, distance: f32, name: &str) -> Value {
    let turn = dir.x.atan2(-dir.z) - player.yaw;
    let tilt = dir.y.atan2(dir.x.hypot(dir.z)) - player.pitch;
    json!({"name":name,"range":distance.round() as u8,
        "turn":turn.sin().atan2(turn.cos()).to_degrees().round() as i32,
        "tilt":tilt.to_degrees().round() as i32})
}

pub(super) fn view<'a>(
    layer: &mut Layer,
    player: &Player,
    peers: impl Iterator<Item = &'a Player>,
    held: Option<u16>,
) -> Value {
    let forward = player.forward();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let slope = 35f32.to_radians().tan();
    let mut figures = figures(layer, player, peers.map(|p| p.feet));
    let sky = (layer.life.daylight() * 15.).round() as u8;
    let world = &mut layer.world;
    // Native terrain retains some ambient light even underground. Reduce
    // recognition distance in dim Overworld scenes without exporting light levels.
    let range = match world.generator() {
        g if !g.is_overworld() => RANGE,
        _ => match world.light_at(player.eye().floor().as_ivec3().to_array(), sky) {
            0 => 5.,
            1..=7 => 10.,
            _ => RANGE,
        },
    };
    // Test visibility before *any* use, including masking a grid sample. An
    // off-screen or hidden figure must not change even a single symbol.
    figures.retain(|f| {
        let depth = forward.dot(f.offset);
        if depth <= 0.
            || f.offset.length_squared() > range * range
            || right.dot(f.offset).abs() > depth * slope * 16. / 9.
            || up.dot(f.offset).abs() > depth * slope
        {
            return false;
        }
        player
            .sight(world, f.offset.normalize(), f.offset.length())
            .is_none()
    });
    let mut sightings = vec![];
    for (i, f) in figures.iter().enumerate() {
        let d = f.offset.length();
        let dir = f.offset / d;
        if !figures[..i].iter().any(|near| near.covers(dir, d)) {
            sightings.push(bearing(player, dir, d, &f.label));
            if sightings.len() == 12 {
                break;
            }
        }
    }

    let mut rows = vec![];
    let mut nearest = BTreeMap::<String, (char, f32, Vec3)>::new();
    let mut crosshair = Value::Null;
    for y in (-HALF_HEIGHT..=HALF_HEIGHT).rev() {
        let mut row = vec![];
        for x in -HALF_WIDTH..=HALF_WIDTH {
            let dir = (forward
                + right * (x as f32 * slope * 16. / 9. / 5.5)
                + up * (y as f32 * slope / 3.5))
                .normalize();
            let hit = player.sight(world, dir, range);
            if figures
                .iter()
                .any(|f| f.covers(dir, hit.map_or(RANGE, |(_, d)| d)))
            {
                row.push("*".into());
                continue;
            }
            let Some((cell, distance)) = hit else {
                row.push(".".into());
                continue;
            };
            let block = world.get(cell.x, cell.y, cell.z);
            let name = material(block);
            if x == 0 && y == 0 {
                let target = rustcraft_survival::placement::target(
                    world,
                    player,
                    held.map(rustcraft_survival::Stack::one),
                );
                let reachable = target.is_some_and(|h| h.hit.0 == cell.to_array());
                crosshair =
                    json!({"name":name,"range":distance.round() as u8,"reachable":reachable});
                // A bucket can select the source behind a visible current.
                // Keep every other sample in the image at its first surface.
                if held == Some(325)
                    && let Some(p @ [x, y, z]) = target.map(|t| t.hit.0)
                    && let Some(label) =
                        rustcraft_survival::placement::bucket_label(world.get(x, y, z))
                    && let Some(d) = rustcraft_voxel::player::surface_distance(
                        world,
                        p,
                        player.eye().into(),
                        forward.into(),
                    )
                {
                    crosshair = json!({"name":label,"range":d.round() as u8,"reachable":true});
                }
                // Expose only readings that also appear on the graphical HUD.
                if reachable {
                    if let Some(slices) = block.cake_slices() {
                        crosshair["slices"] = json!(slices);
                    } else if let Some(level) = block.cauldron_level() {
                        crosshair["water"] = json!(level);
                    } else if block.launch_id() == 123 {
                        crosshair["signal"] = json!(block.emission());
                    }
                }
                if reachable && let Some(board) = block.sign() {
                    let p = cell.to_array();
                    crosshair["sign"] = json!(super::menu::sign_lines(
                        &layer.life,
                        p,
                        board.back_from(p, player.feet)
                    ));
                }
            }
            let symbol = (b'A' + nearest.len() as u8) as char;
            let entry = nearest.entry(name).or_insert((symbol, distance, dir));
            if distance < entry.1 {
                *entry = (entry.0, distance, dir);
            }
            row.push(format!("{}{}", entry.0, distance.round() as u8));
        }
        rows.push(row.join(" "));
    }
    let mut legend = BTreeMap::new();
    for (name, (symbol, distance, dir)) in nearest {
        legend.insert(symbol, bearing(player, dir, distance, &name));
    }
    let mut view = json!({"view":rows,"legend":legend,"crosshair":crosshair,"sightings":sightings});
    view["visibility"] = json!(range as u8);
    if let Some(weather) = layer
        .life
        .environment
        .weather
        .precipitation(world, player.feet)
    {
        view["precipitation"] = json!(format!("{weather:?}"));
    }
    if let Some(dragon) = &layer.life.encounter.dragon
        && dragon.phase != Phase::Finished
    {
        view["boss_percent"] = json!(dragon.health / 2);
    }
    view
}

#[test]
fn visible_harvest_cues_never_leak_hidden_growth_or_machine_state() {
    for age in 0..7 {
        assert_eq!(material(Block::wheat(age)), "Growing wheat");
    }
    assert_eq!(material(Block::Wheat), "Ripe wheat");
    assert_eq!(material(Block::WaterFlow7), "Water");
    assert_eq!(material(Block::PlacedLeaves), "Leaves");
    assert_eq!(material(Block::DispenserDown), "Dispenser");
}
