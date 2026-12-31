//! A single list drives both the visible inventory and the allowed click targets.
use super::{Action, Explorer, Life, Mode, Station, Verb};
use crate::realm::Layer;
use anyhow::{Context, Result};
use rustcraft_survival::{Slot, Stack, creative, labels};
use rustcraft_voxel::player::Player;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn journal(actor: &Explorer) -> Value {
    use rustcraft_survival::progress::{GOALS, Goal};
    let j = &actor.journal;
    let goals: Vec<_> = GOALS
        .iter()
        .map(|&g| {
            let mut row = json!({
                "key":g.key(), "title":g.title(), "kind":g.kind(), "done":j.has(g), "section":g.section(),
                "requires":null, "parent":g.path_parent().map(Goal::key), "secret":g.secret(),
                "count":j.count(g), "total":g.required(), "xp":g.xp()
            });
            if g.required() > 1 {
                row["missing"] = json!(j.remaining(g).collect::<Vec<_>>());
            }
            row
        })
        .collect();
    let counts = |map: &BTreeMap<u16, u32>| {
        map.iter()
            .map(|(&id, &count)| {
                let name = rustcraft_survival::item(id).map_or("Block", |i| i.name);
                (name, count)
            })
            .collect::<Vec<_>>()
    };
    json!({"screen":"journal","goals":goals,
           "foods_tried":j.diet_count().0,"foods_missing":j.missing_foods().collect::<Vec<_>>(),"jumps":j.jumps,"deaths":j.deaths,
        "defeated":j.kills,"minutes":format!("{:.1}", j.ticks as f64/1200.),
        "meters":format!("{:.1}",j.travel_cm as f64/100.),
        "mined":counts(&j.mined),"crafted":counts(&j.made),"used":counts(&j.used)})
}

pub(super) fn instrument(
    view: &mut Value,
    layer: &Layer,
    p: &Player,
    actor: &Explorer,
    held: Stack,
) {
    use rustcraft_voxel::maps::{WINDOW, banner_color, ink, route_marker};
    match held.id {
        345 | 692 | 819 => {
            let [x, z] = if held.id == 345 {
                let spawn = layer.world.generator().spawn(layer.world.seed());
                [spawn[0] as f32, spawn[2] as f32]
            } else {
                let target = if held.id == 692 {
                    held.lodestone_target(&layer.world)
                } else {
                    actor.journey.recovery_target()
                };
                let Some([x, _, z]) = target else {
                    view["compass_spinning"] = json!(true);
                    return;
                };
                [x as f32 + 0.5, z as f32 + 0.5]
            };
            let dx = x - p.feet[0];
            let dz = z - p.feet[2];
            let turn = if dx == 0. && dz == 0. {
                0.
            } else {
                dx.atan2(-dz) - p.yaw
            };
            view["compass_turn"] = json!(turn.sin().atan2(turn.cos()).to_degrees().round() as i32);
        }
        347 => {
            // The analog dial gives a rough time of day, never a server tick.
            view["clock_hour"] = json!((layer.life.world_time() % 24000 / 1000 + 6) % 24);
        }
        358 | 820..=835 => {
            if let Some(origin) = held.map_dimension()
                && origin != actor.journey.dimension
            {
                view["map_of"] = json!(format!("{origin:?}"));
                return;
            }
            let marker = if let Some(kind) = held.explorer_landmark() {
                view["route"] = json!(kind.name());
                if !layer.world.generator().is_overworld() {
                    view["map_of"] = json!("Overworld");
                    return;
                }
                if !layer.world.generator().has_landmarks() {
                    view["route_status"] = json!("Structures are disabled");
                    return;
                }
                let Some(target) = held.explorer_target() else {
                    view["route_status"] = json!("Use to mark a destination");
                    return;
                };
                Some(route_marker(p.feet, target))
            } else {
                None
            };
            let mut colors = BTreeMap::new();
            let rows = actor
                .chart
                .chunks(WINDOW as usize)
                .map(|row| {
                    row.iter()
                        .map(|&id| {
                            let Some(rgb) = ink(id) else { return '.' };
                            let next = (b'A' + colors.len() as u8) as char;
                            *colors.entry(rgb).or_insert(next)
                        })
                        .collect::<String>()
                })
                .collect::<Vec<_>>();
            let palette: BTreeMap<_, _> = colors.into_iter().map(|(rgb, key)| (key, rgb)).collect();
            view["map"] = json!({"north_up":rows,"rgb":palette});
            // Use the owner's visible grid only. An atlas also contains
            // markers outside this window and absolute block coordinates.
            let banners: Vec<_> = actor
                .chart
                .iter()
                .take((WINDOW * WINDOW) as usize)
                .enumerate()
                .filter_map(|(i, &ink)| {
                    let color = banner_color(ink)?;
                    Some(json!({"column": i % WINDOW as usize + 1,
                        "row": i / WINDOW as usize + 1, "color": color}))
                })
                .collect();
            if !banners.is_empty() {
                view["map"]["banners"] = json!(banners);
            }
            if let Some(([east, south], distance)) = marker {
                // Like text inventory slots, grid rows and columns start at one.
                let center = WINDOW / 2 + 1;
                view["map"]["marker"] = json!({
                    "column": center + east.round() as i32,
                    "row": center + south.round() as i32,
                    "range": distance
                });
            }
        }
        _ => {}
    }
}

pub(super) fn label(s: Option<Stack>) -> Option<String> {
    let stack = s?;
    let mut text = labels::name(s);
    if stack.id != 373 {
        for (name, level) in stack.spells().names() {
            text.push_str(&format!(" {name} {level}"));
        }
    }
    if let Some(points) = labels::durability(stack) {
        text.push_str(&format!(" {points}"));
    }
    Some(text)
}

pub(super) fn palette(actor: &Explorer) -> bool {
    actor.mode == Mode::Creative && matches!(actor.station, Station::Pack)
}

fn slots(actor: &Explorer, life: &Life) -> Vec<(String, Slot, Option<Stack>)> {
    let mut slots = Vec::new();
    if palette(actor) || matches!(actor.station, Station::Closed | Station::Sign(_)) {
        return slots;
    }
    let pack = &actor.pack;
    for (i, item) in pack.items.belt.iter().enumerate() {
        slots.push((format!("belt{}", i + 1), Slot::Belt(i as u8), *item));
    }
    for (i, item) in pack.items.bag.iter().enumerate() {
        slots.push((format!("bag{}", i + 1), Slot::Bag(i as u8), *item));
    }
    match actor.station {
        Station::Pack | Station::Table(_) => {
            let table = matches!(actor.station, Station::Table(_));
            if !table {
                for (i, item) in actor.gear.armor.iter().enumerate() {
                    slots.push((format!("armor{}", i + 1), Slot::Armor(i as u8), *item));
                }
                slots.push(("offhand".into(), Slot::Offhand, actor.gear.offhand));
            }
            let size = if table { 3 } else { 2 };
            for i in 0..size * size {
                let at = i / size * 3 + i % size;
                slots.push((
                    format!("grid{}", i + 1),
                    Slot::Grid(at as u8),
                    pack.grid.slots[at],
                ));
            }
            // A new storage ticket or sheet is issued only on collection.
            let result = life.paper_result(actor).or_else(|| pack.grid.result(table));
            slots.push(("result".into(), Slot::CraftResult, result));
        }
        Station::Loom(_) | Station::Cartography(..) => {
            slots.push(("input".into(), Slot::Grid(0), pack.grid.slots[0]));
            slots.push(("material".into(), Slot::Grid(1), pack.grid.slots[1]));
            if matches!(actor.station, Station::Loom(_)) {
                slots.push(("stencil".into(), Slot::Grid(2), pack.grid.slots[2]));
            }
        }
        Station::Workshop(_, kind) => {
            for i in 0..kind.inputs() {
                slots.push((
                    format!("input{}", i + 1),
                    Slot::Grid(i),
                    pack.grid.slots[i as usize],
                ));
            }
        }
        Station::Beacon(_) | Station::Stonecutter(_) => slots.push((
            "input".into(),
            rustcraft_survival::stonecutting::INPUT,
            pack.grid.slots[0],
        )),
        Station::Chest(_)
        | Station::Horse(_)
        | Station::Hopper(_)
        | Station::ChestCart(_)
        | Station::HopperCart(_)
        | Station::Crafter(..)
        | Station::Dropper(_) => {
            let name = if matches!(actor.station, Station::Crafter(..) | Station::Dropper(_)) {
                "slot"
            } else if matches!(actor.station, Station::Chest(_) | Station::Horse(_)) {
                "chest"
            } else {
                "hopper"
            };
            for (i, item) in life
                .viewer_storage(actor)
                .unwrap_or_default()
                .into_iter()
                .enumerate()
            {
                slots.push((format!("{name}{}", i + 1), Slot::Chest(i as u8), item));
            }
        }
        Station::Furnace(pos) => {
            if let Some(f) = life.furnace_at(pos) {
                slots.extend([
                    ("input".into(), Slot::SmeltInput, f.input),
                    ("fuel".into(), Slot::Fuel, f.fuel),
                    ("result".into(), Slot::SmeltResult, f.output),
                ]);
            }
        }
        Station::Brew(_) => {
            if let Some(b) = &actor.gear.stand {
                for (i, item) in b.bottles.iter().enumerate() {
                    slots.push((format!("bottle{}", i + 1), Slot::Brew(i as u8), *item));
                }
                slots.push(("ingredient".into(), Slot::Brew(3), b.ingredient));
                slots.push(("fuel".into(), Slot::Brew(4), b.fuel.powder));
            }
        }
        _ => {}
    }
    slots
}

pub(super) fn click(actor: &Explorer, life: &Life, target: &str) -> Result<Slot> {
    slots(actor, life)
        .into_iter()
        .find(|(name, _, _)| name == target)
        .map(|(_, slot, _)| slot)
        .context("Slot is not on the current screen")
}

// A blank reverse is omitted from the save. The editor still has four empty lines.
pub(super) fn sign_lines(life: &Life, p: [i32; 3], back: bool) -> [&str; 4] {
    life.furnishings
        .signs
        .face(&p, back)
        .map_or([""; 4], |lines| lines.each_ref().map(String::as_str))
}

pub(super) fn panel(
    actor: &Explorer,
    life: &Life,
    world: &rustcraft_voxel::World,
    action: &Action,
) -> Value {
    if palette(actor) {
        let mut result = json!({"screen":"creative","actions":["search","choose","close"]});
        if action.action == Verb::Search {
            let choices: Vec<_> = creative::search(&action.text)
                .map(|(i, _, name)| json!({"index":i+1,"name":name}))
                .collect();
            result["choices"] = json!(choices);
        }
        return result;
    }
    let mut result = json!({"cursor":label(actor.pack.cursor)});
    let screen = match actor.station {
        Station::Closed => unreachable!(),
        Station::Sign(p) => {
            return json!({"screen":"sign","lines":sign_lines(life, p, actor.editing_back())});
        }
        Station::Horse(_) => "horse",
        Station::Pack => "inventory",
        Station::Table(_) => "table",
        Station::Beacon(p) => {
            let info = rustcraft_survival::channel::beacon(world, p);
            let mut choices = Vec::new();
            for (s, suffix) in ["", " II", " + Regeneration"].iter().enumerate() {
                for (i, name) in ["Speed", "Haste", "Resistance", "Jump Boost", "Strength"]
                    .iter()
                    .enumerate()
                {
                    if info.permits(i as u8 + 1, s as u8) {
                        choices.push(
                            json!({"index": s * 5 + i + 1, "name": format!("{name}{suffix}")}),
                        );
                    }
                }
            }
            result["tier"] = json!(info.tier);
            result["actions"] = json!(["click", "choose", "close"]);
            result["choices"] = json!(choices);
            "beacon"
        }
        Station::Loom(_) | Station::Cartography(..) => {
            result["actions"] = json!(["click", "choose", "close"]);
            if let Station::Cartography(_, info) = actor.station {
                if let Some(route) = actor.pack.grid.slots[0].filter(|s| s.marked_route()) {
                    result["route"] = json!(labels::name(Some(route)));
                } else if let Some((level, locked)) = info {
                    result["level"] = json!(level);
                    result["locked"] = json!(locked);
                }
                let choices = rustcraft_survival::stations::map_action(
                    info,
                    actor.pack.grid.slots[0],
                    actor.pack.grid.slots[1],
                )
                .map(|name| json!({"index":1,"name":name}))
                .into_iter()
                .collect::<Vec<_>>();
                result["choices"] = json!(choices);
                "cartography"
            } else {
                use rustcraft_survival::stations::{PATTERNS, pattern_name, stencil_pattern};
                let choices = if let Some(stack) = actor.pack.grid.slots[2] {
                    stencil_pattern(stack)
                        .into_iter()
                        .map(|i| json!({"index":i,"name":pattern_name(i)}))
                        .collect::<Vec<_>>()
                } else {
                    PATTERNS
                        .iter()
                        .enumerate()
                        .map(|(i, name)| json!({"index":i+1,"name":name}))
                        .collect()
                };
                result["choices"] = json!(choices);
                "loom"
            }
        }
        Station::Workshop(_, kind) => {
            result["actions"] = json!(["click", "choose", "close"]);
            let choices: Vec<_> = actor
                .workshop()
                .into_iter()
                .map(|o| {
                    json!({
                        "index": 1, "name": label(Some(o.result)),
                        "levels": o.levels, "affordable": o.affordable
                    })
                })
                .collect();
            result["choices"] = json!(choices);
            match kind {
                rustcraft_survival::workshop::Kind::Anvil => "anvil",
                rustcraft_survival::workshop::Kind::Grindstone => "grindstone",
                rustcraft_survival::workshop::Kind::Smithing => "smithing_table",
            }
        }
        Station::Stonecutter(_) => {
            let choices: Vec<_> = actor.pack.grid.slots[0]
                .into_iter()
                .flat_map(rustcraft_survival::stonecutting::choices)
                .enumerate()
                .map(|(i, output)| json!({"index":i+1,"name":label(Some(output))}))
                .collect();
            result["actions"] = json!(["click", "choose", "close"]);
            result["choices"] = json!(choices);
            "stonecutter"
        }
        Station::Chest(_) => "chest",
        Station::Dropper(_) => "dropper",
        Station::Crafter(_, mask) => {
            result["disabled_slots"] = json!(
                (1..=9)
                    .filter(|i| mask & (1 << (i - 1)) != 0)
                    .collect::<Vec<_>>()
            );
            // A zoom preview carries the source sheet, not the new sheet number.
            result["result"] = if life.paper_result(actor).is_some() {
                json!("Enlarged map")
            } else {
                let preview = life
                    .viewer_storage(actor)
                    .and_then(|s| rustcraft_survival::life::crafter_result(&s));
                json!(label(preview))
            };
            "crafter"
        }
        Station::ChestCart(id) => {
            result["vehicle_id"] = json!(id);
            "chest_minecart"
        }
        Station::HopperCart(id) => {
            result["vehicle_id"] = json!(id);
            "hopper_minecart"
        }
        Station::Hopper(p) => {
            result["comparator_signal"] = json!(life.hopper_signal(p));
            "hopper"
        }
        Station::Brew(_) => {
            if let Some(b) = &actor.gear.stand {
                result["fuel_charges"] = json!(b.fuel.charges);
                result["bottle_mask"] = json!(b.occupancy());
                result["comparator_signal"] = json!(b.signal());
                result["brew_ticks"] = json!(b.remaining);
                if b.remaining > 0 {
                    result["brewing_percent"] =
                        json!(100u16.saturating_sub(b.remaining.div_ceil(4)));
                }
            }
            "brew"
        }
        Station::Enchant(_) => {
            result["costs"] = json!(actor.gear.offers);
            result["lapis_costs"] = json!(actor.enchant_lapis_costs());
            result["lapis_available"] = json!(actor.lapis_count());
            result["enchantments"] = json!(
                [0, 1, 2].map(|index| label(actor.gear.enchant_preview(index, actor.pack.cursor)))
            );
            "enchant"
        }
        Station::Furnace(p) => {
            let block = world
                .edited_block(p)
                .unwrap_or(rustcraft_voxel::Block::Furnace);
            if let Some(f) = life.furnace_at(p) {
                let time = f.recipe_ticks(block);
                result["smelting_percent"] = json!(u32::from(f.cook_ticks) * 100 / u32::from(time));
            }
            match block.launch_id() {
                4294 => "blast_furnace",
                4295 => "smoker",
                _ => "furnace",
            }
        }
    };
    result["screen"] = json!(screen);
    let mut items = serde_json::Map::new();
    for (name, _, item) in slots(actor, life) {
        items.insert(name, json!(label(item)));
    }
    if let Station::Horse(id) = actor.station
        && let Some(tack) = life.horse_tack(id)
    {
        items.insert("saddle".into(), json!(label(tack.saddle)));
        items.insert("barding".into(), json!(label(tack.armor)));
    }
    result["slots"] = Value::Object(items);
    result
}

#[test]
fn ominous_bottle_labels_keep_strength_and_stack_size_separate() {
    for (meta, rank) in ["", " II", " III", " IV", " V"].into_iter().enumerate() {
        let s = Stack {
            meta: meta as u64,
            ..Stack::one(677)
        };
        assert_eq!(label(Some(s)).unwrap(), format!("Ominous Bottle{rank}"));
        assert_eq!(
            label(Some(Stack { count: 2, ..s })).unwrap(),
            format!("Ominous Bottle{rank} ×2")
        );
    }
}

#[test]
fn damaged_labels_keep_the_final_point_visible() {
    let mut pick = Stack::one(278);
    assert_eq!(label(Some(Stack::one(4))), Some("Cobblestone".into()));
    for (damage, expected) in [
        (0, "1561/1561 (100%)"),
        (1, "1560/1561 (99%)"),
        (780, "781/1561 (50%)"),
        (781, "780/1561 (49%)"),
        (1560, "1/1561 (<1%)"),
    ] {
        pick.meta = damage;
        assert_eq!(
            label(Some(pick)).unwrap(),
            format!("Diamond Pickaxe Durability {expected}")
        );
    }
}
