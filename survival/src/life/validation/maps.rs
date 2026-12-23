//! Maps are portable. A foreign sheet number must never address the local atlas.
use super::*;

const LAYERS: [Dimension; 3] = [Dimension::Overworld, Dimension::Nether, Dimension::End];
const CENTER: usize = 15 * 31 + 15;

fn scene(dim: Dimension) -> (Life, World, Explorer) {
    let mut world = World::with_generator(64, dim.generator());
    world.set(4, HEIGHT as i32 - 1, 4, Block::Stone);
    let mut actor = Explorer::default();
    actor.journey.teleported(dim);
    actor.pack.items.belt[0] = Some(Stack::one(358));
    (Life::default(), world, actor)
}

#[test]
fn only_the_home_atlas_can_receive_a_survey() {
    for origin in LAYERS {
        let (mut home, mut world, mut explorer) = scene(origin);
        home.act(&mut world, &mut explorer, AIM, false, None);
        let bound = explorer.pack.items.belt[0].unwrap();
        assert_eq!(bound.map_dimension(), Some(origin));
        assert_eq!(bound.spells().0, 0);
        assert!(crate::labels::name(Some(bound)).contains(&format!("{origin:?}")));
        for dest in LAYERS {
            let (mut local, mut layer, mut resident) = scene(dest);
            local.act(&mut layer, &mut resident, AIM, false, None);
            let local_sheet = resident.pack.items.belt[0].unwrap();
            assert_eq!(local_sheet.meta as u16, bound.meta as u16);
            home.depart_world(&mut world, &mut explorer, AIM.feet);
            assert!(explorer.chart.is_empty());
            explorer.journey.teleported(dest);
            layer.set(4, HEIGHT as i32 - 1, 4, Block::Sand);
            local.time = 1;
            local.act(&mut layer, &mut explorer, AIM, false, None);
            assert_eq!(explorer.pack.items.belt[0], Some(bound));
            assert_eq!(explorer.chart.is_empty(), origin != dest);
            let mut local = reload(&local);
            let mut reader: Explorer = reload(&resident);
            // Read from outside the six-pixel survey radius, within view.
            let mut away = AIM;
            away.feet[0] += 64.;
            local.act(&mut layer, &mut reader, away, false, None);
            let pixel = reader.chart[CENTER - 8];
            assert_eq!(pixel, if origin == dest { 12 } else { 1 });
            local.depart_world(&mut layer, &mut explorer, AIM.feet);
            explorer.journey.teleported(origin);
            home.act(&mut world, &mut explorer, AIM, false, None);
            assert_eq!(explorer.chart[CENTER], 1);
            record(
                "map",
                format!("{origin:?}-{dest:?}"),
                json!({
                    "sheet":bound.meta, "local":local_sheet.meta,
                    "saved_pixel":pixel, "returned_pixel":explorer.chart[CENTER]
                }),
            );
        }
    }
}

#[test]
fn creative_use_and_attacks_keep_one_sheet_and_selection_refreshes_immediately() {
    for dim in LAYERS {
        let (mut life, mut world, mut actor) = scene(dim);
        actor.mode = Mode::Creative;
        for t in 0..=30 {
            life.time = t;
            life.act(
                &mut world,
                &mut actor,
                AIM,
                false,
                Some(if t < 20 {
                    Command::Use
                } else {
                    Command::Attack
                }),
            );
            assert_eq!(actor.pack.items.belt[0].unwrap().map_dimension(), Some(dim));
            assert!(!life.atlas.contains(2));
        }
        let first = actor.pack.items.belt[0].unwrap();
        world.set(4, HEIGHT as i32 - 1, 4, Block::Sand);
        actor.pack.items.belt[1] = Some(Stack::one(358));
        life.time = 31;
        life.act(&mut world, &mut actor, Aim { slot: 1, ..AIM }, false, None);
        let second = actor.pack.items.belt[1].unwrap();
        assert_eq!(second.meta as u16, 2);
        assert_eq!(actor.chart[CENTER], 12);
        life.time = 32;
        let mut away = AIM;
        away.feet[0] += 64.;
        life.act(&mut world, &mut actor, away, false, None);
        assert_eq!(actor.chart[CENTER - 8], 1);
        record(
            "map",
            format!("creative-{dim:?}"),
            json!({
                "first":first.meta,"second":second.meta,"first_pixel":actor.chart[CENTER-8]
            }),
        );
    }
}

#[test]
fn old_sheet_numbers_bind_on_selection_or_departure_only_when_present() {
    for dim in LAYERS {
        let (mut life, mut world, mut actor) = scene(dim);
        let mut id = 0;
        life.atlas.survey(&world, &mut id, [0, 0]);
        let old = Stack {
            meta: u64::from(id),
            ..Stack::one(358)
        };
        actor.pack.items.belt[0] = Some(old);
        actor.pack.items.bag[0] = Some(old);
        actor.pack.cursor = Some(old);
        let mut actor: Explorer = reload(&actor);
        let mut life: Life = reload(&life);
        life.act(&mut world, &mut actor, AIM, false, None);
        let bound = actor.pack.items.belt[0].unwrap();
        assert_eq!(bound.map_dimension(), Some(dim));
        assert_eq!(actor.chart[CENTER], 1);
        actor.journey.teleported(Dimension::End);
        life.depart_world(&mut world, &mut actor, AIM.feet);
        assert_eq!(actor.pack.items.bag[0], Some(bound));
        assert_eq!(actor.pack.items.belt[1], Some(bound));
        for meta in [2, 1 << 16, u64::MAX] {
            actor.pack.items.belt[0] = Some(Stack { meta, ..old });
            life.act(&mut world, &mut actor, AIM, false, None);
            assert_eq!(actor.pack.items.belt[0].unwrap().meta, meta);
            assert!(actor.chart.is_empty());
            assert!(!life.atlas.contains(2));
        }
        record(
            "map",
            format!("legacy-{dim:?}"),
            json!({
                "old":old.meta,"bound":bound.meta,"extra_sheet":life.atlas.contains(2)
            }),
        );
    }
}
