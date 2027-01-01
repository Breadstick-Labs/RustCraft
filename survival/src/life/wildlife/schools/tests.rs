use super::*;
use crate::{
    alchemy::{self, Effect},
    fish::{PRESETS, Tropical},
    progress::Mode,
};
use serde_json::{from_value, to_value};

mod behavior;
mod hatch;
mod interactions;

const WATER: Cell = [0, 116, 0];
const AT: Point = [0.5, 116., 0.5];
const FEET: Point = [0.5, 116., 2.5];

fn use_hand(l: &mut Life, w: &mut World, a: &mut Explorer) {
    let mut p = Player::new(78);
    p.feet = FEET;
    p.yaw = 0.;
    p.pitch = -0.64;
    let target = crate::placement::target(w, &p, a.pack.items.belt[0]);
    let aim = Aim {
        feet: FEET,
        direction: p.forward().into(),
        slot: 0,
        hit: target.map(|t| t.hit),
        can_place: target.is_some_and(|t| t.clear_of(&p)),
    };
    l.act_from(w, a, aim, false, Some(Command::Use), Some(&p));
}

fn tank(wet: bool) -> (Life, World) {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut world = World::new(78);
    for x in -4..=4 {
        for z in -4..=4 {
            world.set(x, 115, z, Block::Stone);
            for y in 116..=118 {
                world.set(
                    x,
                    y,
                    z,
                    if wet && y < 118 && x.abs() < 4 && z.abs() < 4 {
                        Block::Water
                    } else {
                        Block::Air
                    },
                );
            }
        }
    }
    (life, world)
}

fn reload(life: &Life) -> Life {
    let next: Life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
    assert!(next.valid_fish());
    next
}

fn reef() -> Fish {
    Fish::Tropical(Tropical::new(Pattern::Clayfish, 15, 14).unwrap())
}

fn forms() -> impl Iterator<Item = Fish> {
    [Fish::Cod, reef()]
        .into_iter()
        .chain(Size::ALL.map(Fish::Salmon))
        .chain(Puff::ALL.map(Fish::Pufferfish))
        .chain(PRESETS.map(|(_, t)| Fish::Tropical(t)))
        .chain(Pattern::ALL.map(|p| Fish::Tropical(Tropical::new(p, 0, 7).unwrap())))
}

#[test]
fn saves_and_views_cover_every_live_form() {
    let mut life = Life::default();
    let fish: Vec<_> = forms().collect();
    for (i, &f) in fish.iter().enumerate() {
        life.fish_arrival(AT, f, 1 + (i % 3) as u8, i % 2 == 0);
    }
    let life = reload(&life);
    let seen = life.visible(AT);
    let view = life.fish_view(AT, &seen);
    assert!(view.valid(&seen));
    assert_eq!(seen.len(), fish.len());
    for (i, &f) in fish.iter().enumerate() {
        let e = &life.entities[i];
        assert_eq!(e.health, 1 + (i % 3) as u16);
        assert_eq!(life.fish_at(e), Some(f));
        assert_eq!(view.animal(e), Some(f));
        assert_eq!(life.swimmers[&e.id].released, i % 2 == 0);
    }
    let mut mixed = seen.clone();
    let mut other = seen
        .iter()
        .find(|e| e.id == view.patterns[0].0)
        .unwrap()
        .clone();
    other.body = Body::Drop(Stack::one(349));
    mixed.push(other);
    let mixed_view = life.fish_view(AT, &mixed);
    assert!(mixed_view.valid(&mixed));
    assert_eq!(mixed_view, view);
    let mut sorted = view.clone();
    sorted.patterns.reverse();
    assert!(!sorted.valid(&seen));
    let mut duplicate = view.clone();
    duplicate.patterns[1] = duplicate.patterns[0];
    assert!(!duplicate.valid(&seen));
    let mut missing = view;
    missing.patterns.pop();
    assert!(!missing.valid(&seen));
}

#[test]
fn malformed_or_orphaned_swimmers_cannot_be_loaded() {
    let mut life = Life::default();
    assert!(to_value(&life).unwrap().get("swimmers").is_none());
    life.fish_arrival(AT, reef(), 3, true);
    life.fish_arrival(FEET, Fish::Pufferfish(Puff::Warning), 2, false);
    let id = life.entities[0].id;
    let mut bad = life.clone();
    bad.swimmers.remove(&id);
    assert!(!bad.valid_fish());
    let mut bad = life.clone();
    bad.entities[1].id = id;
    assert!(!bad.valid_fish());
    let mut bad = life.clone();
    bad.entities.pop();
    assert!(!bad.valid_fish());
    for why in ["pattern", "pressure", "young", "finite", "zero", "high"] {
        let mut bad = life.clone();
        match why {
            "pattern" => bad.swimmers.get_mut(&id).unwrap().pattern = None,
            "pressure" => bad.entities[1].form = Form::Puffer(Puff::Full),
            "young" => bad.entities[0].body = Body::Young(Creature::TropicalFish),
            "finite" => bad.entities[0].at[0] = f32::NAN,
            "zero" => bad.entities[1].health = 0,
            _ => bad.entities[1].health = 4,
        }
        assert!(!bad.valid_fish(), "{why}");
    }
    for (key, n) in [("dry", 320), ("tension", 101), ("bad_field", 0)] {
        let mut data = to_value(&life).unwrap();
        data["swimmers"][id.to_string()][key] = n.into();
        assert!(from_value::<Life>(data).is_err(), "{key}");
    }
    let raw = serde_json::to_string(&life).unwrap();
    let marker = format!(r#""swimmers":{{"{id}":"#);
    let record = serde_json::to_string(&life.swimmers[&id]).unwrap();
    let broken = raw.replacen(&marker, &format!(r#"{marker}{record},"{id}":"#), 1);
    assert!(serde_json::from_str::<Life>(&broken).is_err());
}

#[test]
fn tropical_defeat_animation_keeps_markings_and_drops_only_once() {
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, reef(), 3, true);
    let mut e = life.entities.remove(0);
    e.health = 0;
    let id = e.id;
    life.finish_creature(&mut world, e, 3);
    let seen = life.visible(AT);
    let view = life.fish_view(AT, &seen);
    assert!(view.valid(&seen));
    assert_eq!(
        view.animal(seen.iter().find(|e| e.id == id).unwrap()),
        Some(reef())
    );
    assert!(life.swimmers.is_empty());
    let drops = |l: &Life| {
        l.entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(515)))
            .count()
    };
    assert_eq!(drops(&life), 1);
    for _ in 1..crate::life::DEATH_TICKS {
        life.tick(&mut world, &[FEET]);
        let seen = life.visible(AT);
        assert_eq!(
            life.fish_view(AT, &seen)
                .animal(seen.iter().find(|e| e.id == id).unwrap()),
            Some(reef())
        );
    }
    life.tick(&mut world, &[FEET]);
    assert!(life.fish_view(AT, &life.visible(AT)).patterns.is_empty());
    assert_eq!(drops(&reload(&life)), 1);
}
