use rustcraft_survival::{Difficulty, Pack, Slot, Stack, Vitals, harvest};

#[test]
fn first_pick_unlocks_stone_and_better_tools() {
    assert!(harvest(1, 0, false, true).unwrap().drop.is_none());
    assert_eq!(
        harvest(1, 270, false, true).unwrap().drop,
        Some(Stack::one(4))
    );
    assert!(harvest(15, 270, false, true).unwrap().drop.is_none());
    assert_eq!(
        harvest(15, 274, false, true).unwrap().drop,
        Some(Stack::one(646)) // Raw iron from a stone pickaxe.
    );
    assert!(harvest(7, 278, false, true).is_none());
}

#[test]
fn inventory_clicks_craft_in_personal_grid_and_preserve_overflow_on_death() {
    let mut pack = Pack::default();
    pack.items.belt[0] = Some(Stack {
        id: 17,
        meta: 0,
        count: 2,
    });
    assert!(pack.click(Slot::Belt(0), true, false, None));
    assert!(pack.click(Slot::Grid(0), false, false, None));
    assert!(pack.click(Slot::CraftResult, false, false, None));
    let mut drops = pack.death_drops();
    drops.sort_by_key(|s| s.id);
    assert_eq!(
        drops,
        vec![
            Stack {
                id: 5,
                meta: 0,
                count: 4
            },
            Stack::one(17)
        ]
    );
    assert!(pack.death_drops().is_empty());
}

#[test]
fn submerged_player_runs_out_of_air_and_resurfacing_restores_it() {
    let mut v = Vitals::default();
    v.food = 17; // Keep food healing out of the drowning clock.
    for tick in 1..=340 {
        v.tick(Difficulty::Normal, true, true, false, false);
        if tick == 300 {
            assert_eq!(v.air, 0);
        }
        let expected = match tick {
            1..=319 => 20,
            320..=339 => 18,
            _ => 16,
        };
        assert_eq!(v.health, expected, "tick {tick}");
    }
    for tick in 1..=80 {
        v.tick(Difficulty::Normal, false, false, false, false);
        assert_eq!(v.air, (4 * tick).min(300));
        assert_eq!(v.health, 16);
    }
}

#[test]
fn starving_in_normal_stops_at_half_a_heart() {
    let mut v = Vitals::default();
    v.food = 0;
    for _ in 0..2000 {
        v.tick(Difficulty::Normal, false, false, false, false);
    }
    assert_eq!(v.health, 1);
    for _ in 0..80 {
        v.tick(Difficulty::Hard, false, false, false, false);
    }
    assert_eq!(v.health, 0);
}
