use super::*;

fn cast(l: &Life, id: u64, at: Point) -> Spell {
    let view = l.visible(at).into_iter().find(|e| e.id == id).unwrap();
    let wire: ActorView = serde_json::from_slice(&serde_json::to_vec(&view).unwrap()).unwrap();
    assert_eq!(wire.mob_signal(), view.mob_signal());
    assert_eq!(wire.spell(), view.spell());
    assert_eq!(mob(l, id).as_view().spell(), None);
    wire.spell().unwrap()
}

fn helpers(l: &Life) -> impl Iterator<Item = &Entity> {
    l.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Vex)))
}

#[test]
fn outlying_arrivals_resume_when_their_column_streams_in() {
    use rustcraft_voxel::{ChunkPos, Column, Generator};
    for x in [0.8, 15.2] {
        let mut w = World::with_generator(7, Generator::Void);
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.set_world_time(17_999);
        for x in 0..16 {
            for z in 0..16 {
                w.set(x, Y - 1, z, Block::Stone);
            }
        }
        let eye = [if x < 8. { x + 6. } else { x - 6. }, Y as f32, 7.8];
        l.spawn_creature([x, Y as f32, 7.8], Evoker);
        ticks(&mut l, &mut w, eye, 19);
        assert_eq!(helpers(&l).count(), 3);
        assert_eq!(w.loaded_count(), 1);
        let seam = ChunkPos::at(if x < 8. { -1 } else { 16 }, 7);
        let (off, here): (Vec<_>, Vec<_>) =
            helpers(&l).map(|v| (v.id, v.at)).partition(|(_, p)| {
                let [x, _, z] = cell(*p);
                ChunkPos::at(x, z) == seam
            });
        assert!(!off.is_empty() && !here.is_empty());
        let remaining = |l: &Life, id| {
            serde_json::to_value(&l.brains[&id]).unwrap()["summoned"]["ticks"]
                .as_u64()
                .unwrap()
        };
        let paused = off[0].0;
        let running = here[0].0;
        let left = remaining(&l, paused);
        let active = remaining(&l, running);
        reload(&mut l);
        // An idle helper can spend its first active step building
        // velocity. By the second step every active body has moved.
        ticks(&mut l, &mut w, eye, 2);
        assert_eq!(w.loaded_count(), 1);
        assert_eq!(remaining(&l, paused), left);
        assert_eq!(remaining(&l, running), active - 2);
        for &(id, at) in &off {
            assert_eq!(mob(&l, id).at, at);
        }
        for &(id, at) in &here {
            assert_ne!(mob(&l, id).at, at);
        }
        reload(&mut l);
        w.install(seam, Column::empty_for(w.generator()));
        l.tick(&mut w, &[eye]);
        assert_eq!(w.loaded_count(), 2);
        assert_eq!(remaining(&l, paused), left - 1);
        reload(&mut l);
        l.tick(&mut w, &[eye]);
        assert_eq!(w.loaded_count(), 2);
        assert_eq!(remaining(&l, paused), left - 2);
        for &(id, at) in &off {
            assert_ne!(mob(&l, id).at, at);
        }
    }
}

#[test]
fn calls_compete_with_fangs_on_all_eight_draws_including_unseen_helpers() {
    let (mut base, mut w) = arena();
    let id = add(&mut base, Evoker, 0, 0);
    let (a, p) = player(3, 6);
    // A wall obscures the helpers, but the caster can see its target.
    for y in Y..=Y + 3 {
        w.set(-3, y, 0, Block::Stone);
    }
    for (distance, n) in (0..=8).map(|n| (16., n)).chain([(16.01, 8), (15.99, 8)]) {
        let mut spells = Vec::new();
        for draw in 0..8 {
            let mut l = base.clone();
            l.time = (0..256u64)
                .find(|t| mix(w.seed() ^ id.rotate_left(31) ^ (t + 1)) % 8 == draw)
                .unwrap();
            for _ in 0..n {
                let mut at = point(0, 0);
                at[0] -= distance;
                l.entity(at, Body::Creature(Vex), 14);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            let seen = cast(&l, id, p.feet);
            assert_eq!(seen, cast(&l, id, point(-4, 0)));
            spells.push(seen);
        }
        let calls = spells.iter().filter(|&&s| s == Spell::Summon).count();
        assert_eq!(
            calls,
            if distance > 16. { 8 } else { 8 - n },
            "distance={distance} nearby={n}"
        );
        assert!(
            spells
                .iter()
                .all(|s| matches!(s, Spell::Summon | Spell::Fangs))
        );
    }
}

#[test]
fn later_arrivals_do_not_cancel_or_shorten_the_committed_trio() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Evoker, 0, 0);
    let (a, p) = player(3, 6);
    for t in 1..=19 {
        if t == 18 {
            for _ in 0..8 {
                add(&mut l, Vex, -6, 1);
            }
            reload(&mut l);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(cast(&l, id, p.feet), Spell::Summon);
        assert_eq!(
            helpers(&l).count(),
            if t == 19 {
                11
            } else if t == 18 {
                8
            } else {
                0
            }
        );
    }
    assert_eq!(pose(&l, id), MobSignal::Strike(0));
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(helpers(&l).count(), 11);
}

#[test]
fn a_committed_summon_samples_cells_independently_even_inside_stone() {
    let (base, mut w) = arena();
    let at = [-0.15, Y as f32 + 0.5, -3.8];
    let source = Mob {
        id: 43,
        ..Mob::unowned(Evoker, at, false)
    };
    for x in -3..=1 {
        for z in -6..=-2 {
            w.set(x, Y + 1, z, Block::Stone);
        }
    }
    let before = w.loaded_count();
    let mut overlap = false;
    let mut occupied = BTreeSet::new();
    for tick in 1..=96 {
        let mut l = base.clone();
        l.time = tick;
        l.summon(&w, source);
        assert_eq!(helpers(&l).count(), 3);
        let mut batch = BTreeSet::new();
        for v in helpers(&l) {
            let [x, y, z] = cell(v.at);
            assert!((-3..=1).contains(&x) && (-6..=-2).contains(&z));
            assert_eq!(y, Y + 1);
            assert_eq!(v.at, above(point(x, z), 1.));
            assert_eq!(l.brains[&v.id].home, v.at);
            assert_eq!(v.health, 14);
            occupied.insert([x, z]);
            overlap |= !batch.insert([x, z]);
        }
    }
    assert_eq!(occupied.len(), 25);
    assert!(overlap);
    assert_eq!(w.loaded_count(), before);
}

#[test]
fn simultaneous_casters_keep_their_chosen_cells_across_reload_and_observer_order() {
    let (mut l, mut w) = arena();
    let (a, p) = player(4, 6);
    let (b, q) = player(3, 8);
    for z in -3..=3 {
        add(&mut l, Evoker, 0, z);
    }
    for _ in 0..18 {
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    }
    assert_eq!(helpers(&l).count(), 0);
    let mut saved = l.clone();
    reload(&mut saved);
    let before = w.loaded_count();
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    saved.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    assert_eq!(helpers(&l).count(), 21);
    let positions = |l: &Life| helpers(l).map(|e| (e.id, e.at)).collect::<Vec<_>>();
    assert_eq!(positions(&l), positions(&saved));
    assert_eq!(w.loaded_count(), before);
}
