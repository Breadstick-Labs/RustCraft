use super::*;

impl Life {
    pub(in crate::life::wildlife) fn mansion_residents(
        &mut self,
        w: &World,
        feet: Point,
        players: &[Point],
    ) {
        use structures::MansionResident;
        let [x, _, z] = cell(feet);
        for resident in structures::mansion_residents(w.generator(), w.seed(), [x, z]) {
            let (marker, kind) = match resident {
                MansionResident::Evoker(p) => (p, Creature::Evoker),
                MansionResident::Vindicator(p) => (p, Creature::Vindicator),
            };
            if self.sentries.occupied.contains(&marker)
                || dist(base(marker), feet) > ACTIVE_RADIUS * ACTIVE_RADIUS
                || w.loaded_block(marker).is_none()
            {
                continue;
            }
            // A Peaceful visit clears residents for good. An explicitly disabled
            // monster population instead postpones discovery in spawn_near.
            if self.rules.difficulty == Difficulty::Peaceful {
                self.sentries.occupied.insert(marker);
                continue;
            }
            if !self.may_spawn(kind) {
                continue;
            }
            let [x, y, z] = marker;
            let floor = |p| {
                matches!(
                    w.loaded_block(p),
                    Some(Block::BirchPlanks | Block::Cobblestone)
                )
            };
            if !floor([x, y - 1, z]) || w.loaded_block([x, y + 1, z]) != Some(Block::Air) {
                continue;
            }
            // Stamp leaves backing planks at some data markers. Use the
            // nearest clear floor beside those planks, without carving terrain
            // or relocating a resident through a player-made obstruction.
            let offsets: &[[i32; 2]] = match w.loaded_block(marker) {
                Some(Block::Air) => &[[0, 0]],
                Some(Block::DarkOakPlanks) => &[[-1, 0], [1, 0], [0, -1], [0, 1]],
                _ => continue,
            };
            for &[dx, dz] in offsets {
                let p = [x + dx, y, z + dz];
                let mob = Mob::unowned(kind, base(p), false);
                if w.loaded_block(p) == Some(Block::Air)
                    && w.loaded_block([p[0], y + 1, p[2]]) == Some(Block::Air)
                    && w.loaded_block([p[0], y - 1, p[2]])
                        .is_some_and(terrain::spawn_floor)
                    && self.room_for(mob)
                    && self.clear_of_travelers(w, mob, players)
                {
                    self.spawn_creature(mob.at, kind);
                    self.sentries.residents.insert(self.next_id);
                    self.sentries.occupied.insert(marker);
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Creature::{Evoker, Vindicator};

    const SEED: u64 = 3_905_553;
    const ORIGIN: Cell = [-81704, 65, 26280];
    const MAGE: Cell = [-81712, 76, 26292];

    fn estate() -> World {
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        for [x, _, z] in [
            MAGE,
            [-81711, 75, 26285],
            [-81713, 75, 26285],
            [-81713, 76, 26292],
        ] {
            w.column(ChunkPos::at(x, z));
        }
        w
    }

    fn count(l: &Life, kind: Creature) -> usize {
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(k) if k == kind))
            .count()
    }

    #[test]
    fn an_upper_story_assembly_has_one_mage_and_two_guards() {
        let mut w = estate();
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.time = 19;
        let columns = w.loaded_count();
        assert_eq!(w.loaded_block(MAGE), Some(Block::DarkOakPlanks));
        l.tick(&mut w, &[above(base(ORIGIN), 9.)]);
        assert_eq!(count(&l, Evoker), 1);
        assert_eq!(count(&l, Vindicator), 2);
        assert_eq!(w.loaded_block(MAGE), Some(Block::DarkOakPlanks));
        assert_eq!(w.loaded_count(), columns);
    }

    fn reload(life: &Life) -> Life {
        serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
    }

    #[test]
    fn a_shared_room_is_spent_after_death_or_peaceful_even_across_reloads() {
        let mut w = estate();
        let feet = above(base(ORIGIN), 9.);
        let players = [feet, above(feet, 2.)];
        for difficulty in [
            Difficulty::Peaceful,
            Difficulty::Easy,
            Difficulty::Normal,
            Difficulty::Hard,
        ] {
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            l.rules.difficulty = difficulty;
            l.rules.spawn_monsters = false;
            l.spawn_near(&mut w, &players);
            assert!(l.sentries.occupied.is_empty());
            l.rules.spawn_monsters = true;
            l = reload(&l);
            l.spawn_near(&mut w, &players);
            let expected = usize::from(difficulty != Difficulty::Peaceful);
            assert_eq!(
                (count(&l, Evoker), count(&l, Vindicator)),
                (expected, 2 * expected)
            );
            assert_eq!(l.sentries.occupied.len(), 3);
            assert_eq!(l.sentries.residents.len(), 3 * expected);
            l = reload(&l);
            assert!(
                l.sentries
                    .residents
                    .iter()
                    .all(|id| !l.wild_since.contains_key(id))
            );
            l.spawn_near(&mut w, &[players[1], feet]);
            assert_eq!(count(&l, Evoker), expected);
            if difficulty == Difficulty::Normal {
                l.entities.clear();
            }
            l.time = 39;
            l.rules.difficulty = Difficulty::Peaceful;
            l.tick(&mut w, &players);
            assert!(l.sentries.residents.is_empty());
            l = reload(&l);
            l.rules.difficulty = Difficulty::Hard;
            l.spawn_near(&mut w, &players);
            assert_eq!((count(&l, Evoker), count(&l, Vindicator)), (0, 0));
            assert_eq!(l.sentries.occupied.len(), 3);
        }
    }

    #[test]
    fn only_loaded_valid_floors_near_the_marker_can_house_the_resident() {
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        let [x, y, z] = MAGE;
        let west = [x - 1, y, z];
        let east = [x + 1, y, z];
        let feet = base(ORIGIN);
        let mut l = Life::default();
        w.block_state(west);
        let columns = w.loaded_count();
        l.mansion_residents(&w, feet, &[feet]);
        assert_eq!(count(&l, Evoker), 0);
        assert_eq!(w.loaded_count(), columns);
        assert!(w.loaded_block(MAGE).is_none());
        assert_eq!(w.block_state(MAGE), Block::DarkOakPlanks);
        let columns = w.loaded_count();
        l.mansion_residents(&w, above(base(MAGE), ACTIVE_RADIUS + 1.), &[feet]);
        assert_eq!(count(&l, Evoker), 0);
        for (p, b) in [
            (MAGE, Block::Stone),
            ([x, y - 1, z], Block::Air),
            ([x, y + 1, z], Block::Stone),
        ] {
            let [a, h, c] = p;
            let old = w.block_state(p);
            w.set(a, h, c, b);
            l.mansion_residents(&w, feet, &[feet]);
            assert!(!l.sentries.occupied.contains(&MAGE));
            w.set(a, h, c, old);
        }
        l.spawn_creature(base(east), Creature::Cow);
        l.mansion_residents(&w, feet, &[feet, base(west)]);
        assert_eq!(count(&l, Evoker), 0);
        l.mansion_residents(&w, above(base(MAGE), ACTIVE_RADIUS), &[feet]);
        assert!(
            l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Evoker)) && e.at == base(west))
        );
        assert_eq!(w.loaded_count(), columns);
    }

    #[test]
    fn the_jail_guard_uses_its_open_marker_and_never_aliases_the_captive_groups() {
        use structures::MansionResident;
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        let mut l = Life::default();
        let feet = base([-15992, 65, -1224]);
        let center = [-15992, -1224];
        let guard = [-15998, 66, -1236];
        assert_eq!(
            structures::mansion_residents(w.generator(), SEED, center),
            [MansionResident::Vindicator(guard)]
        );
        for g in [
            Generator::Landmarks,
            Generator::WatershedsWilderness,
            Generator::Nether,
        ] {
            assert!(structures::mansion_residents(g, SEED, center).is_empty());
        }
        assert!(
            structures::mansion_residents(w.generator(), SEED, [i32::MAX, i32::MIN]).is_empty()
        );
        for group in structures::allay_homes(w.generator(), SEED, center) {
            w.block_state(group.cell);
        }
        assert_eq!(w.block_state(guard), Block::Air);
        l.captive_residents(&w, feet, &[feet]);
        l.mansion_residents(&w, feet, &[feet, base(guard)]);
        assert_eq!(l.sentries.occupied.len(), 4);
        l = reload(&l);
        l.mansion_residents(&w, feet, &[feet]);
        assert_eq!(l.sentries.occupied.len(), 5);
        assert_eq!(count(&l, Creature::Allay), 8);
        assert_eq!((count(&l, Evoker), count(&l, Vindicator)), (0, 1));
        assert!(
            l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Vindicator)) && e.at == base(guard))
        );
    }

    #[test]
    fn persistent_residents_respect_world_capacity_but_do_not_cost_natural_slots() {
        let w = estate();
        let players = [base(ORIGIN)];
        let mut l = Life::default();
        for _ in 0..256 {
            l.spawn_creature(base(ORIGIN), Creature::Zombie);
        }
        l.mansion_residents(&w, players[0], &players);
        assert!(l.sentries.occupied.is_empty());
        l.entities.truncate(69);
        l.mansion_residents(&w, players[0], &players);
        assert_eq!(l.sentries.occupied.len(), 3);
        let area = spawn::Area::new(&w, &players);
        let room = |l: &Life| area.room(l, &w, MAGE, spawn::Category::Monster);
        l = reload(&l);
        assert!(room(&l));
        l.spawn_creature(base(ORIGIN), Vindicator);
        assert!(!room(&l));
    }
}
