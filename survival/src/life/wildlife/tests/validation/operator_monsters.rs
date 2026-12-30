use super::*;
use crate::alchemy::Effect;
use rustcraft_voxel::{ChunkPos, Column};

#[test]
fn eggless_adults_require_an_editor_an_open_volume_and_monster_spawning() {
    for (kind, line) in [(Giant, "summon giant"), (Illusioner, "summon illusioner")] {
        let (mut life, mut w) = arena();
        let (mut a, mut p) = player(3, 0);
        p.yaw = 0.;
        p.pitch = -0.5;
        let command = format!("/logic {line}");
        let edit = logic::Edit::parse(line).unwrap();
        life.rules.spawn_monsters = true;
        assert!(life.owner_logic(&mut w, &mut a, &p, &command).is_err());
        a.mode = Mode::Creative;
        life.rules.spawn_monsters = false;
        assert!(life.owner_logic(&mut w, &mut a, &p, &command).is_err());
        life.rules.spawn_monsters = true;
        life.rules.difficulty = Difficulty::Peaceful;
        assert!(life.owner_logic(&mut w, &mut a, &p, &command).is_err());
        life.rules.difficulty = Difficulty::Normal;
        let visitor = if kind == Giant {
            point(2, -3)
        } else {
            point(0, -3)
        };
        assert!(life.edit_logic(&mut w, &a, &p, &[visitor], edit).is_err());
        let [x, y, z] = if kind == Giant {
            [1, Y + 11, -4]
        } else {
            [0, Y + 1, -3]
        };
        w.set(x, y, z, Block::Stone);
        assert!(life.owner_logic(&mut w, &mut a, &p, &command).is_err());
        assert_eq!(life.next_id, 0);
        w.set(x, y, z, Block::Air);
        life.owner_logic(&mut w, &mut a, &p, &command).unwrap();
        assert!(life.owner_logic(&mut w, &mut a, &p, &command).is_err());
        let mut life = reload(&life);
        assert_eq!(life.entities.len(), 1);
        let mob = &life.entities[0];
        assert_eq!(mob.at, point(0, -3));
        assert!(matches!(mob.body, Body::Creature(k) if k == kind));
        assert_eq!(mob.health, kind.max_hp());
        assert_eq!(life.pick_egg(0), None);
        assert_eq!(
            mob.weapon(),
            if kind == Giant {
                Weapon::Bare
            } else {
                Weapon::Bow
            }
        );
        a.mode = Mode::Survival;
        p.feet = point(5, 0);
        for _ in 0..22 {
            life.tick_players(&mut w, [(&a, &p)]);
        }
        match kind {
            Giant => {
                assert_eq!(life.entities[0].at, point(0, -3));
                assert_eq!(life.brains[&1].plan.goal, Goal::Rest);
            }
            Illusioner => assert!(life.alchemy.active(1, Effect::Invisibility).is_some()),
            _ => unreachable!(),
        }
    }
}

#[test]
fn a_giant_cannot_generate_neighboring_terrain_to_make_room() {
    let mut life = Life::default();
    life.rules.spawn_monsters = true;
    let mut w = World::new(7);
    let missing = ChunkPos { x: 1, z: 0 };
    w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
    w.set(15, Y - 1, 8, Block::Stone);
    assert!(w.loaded(missing).is_none());
    assert!(
        life.summon_monster(&mut w, [15, Y, 8], Giant, std::iter::empty())
            .is_err()
    );
    assert!(w.loaded(missing).is_none());
    assert_eq!(life.next_id, 0);
    w.install(missing, Column::empty_for(w.generator()));
    life.summon_monster(&mut w, [15, Y, 8], Giant, std::iter::empty())
        .unwrap();
    assert_eq!(life.entities[0].at, point(15, 8));
}
