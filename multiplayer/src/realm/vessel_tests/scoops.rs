//! Contested and late bucket presses with independent terrain cursors.
use super::*;
use Block::*;

fn arrive(r: &mut Realm, id: Id) -> Result<()> {
    r.join(id, format!("Guest{}", id[0]), 3)?;
    stand_at_rim(r, id, 325);
    Ok(())
}

fn stand_at_rim(r: &mut Realm, id: Id, held: u16) {
    let z = if id == PLAYERS[1] { -3.5 } else { 0.5 };
    r.online
        .get_mut(&id)
        .unwrap()
        .player
        .relocate([0.5, 117., z]);
    r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(held));
}

fn carve(r: &mut Realm, shaft: bool) {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -1..=1 {
        for z in -4..=0 {
            for y in 113..=119 {
                let open = y > 116 || x == 0 && z == -2 && y > if shaft { 113 } else { 115 };
                layer.world.set(x, y, z, if open { Air } else { Stone });
            }
        }
    }
}

impl Realm {
    /// The transport recovery test starts with a connected player.
    pub(crate) fn stage_bucket_pit(
        &mut self,
        id: Id,
        held: u16,
        hot: Option<[i32; 3]>,
    ) -> [i32; 3] {
        carve(self, false);
        stand_at_rim(self, id, held);
        if let Some(p) = hot {
            let layer = self.layers.get_mut(&Dimension::Overworld).unwrap();
            assert!(layer.life.change(&mut layer.world, p, Lava));
        }
        // Publish the pit's initial terrain revision before the guest
        // establishes a baseline or submits the first pour.
        self.step();
        SITE
    }
}

fn pit(dir: &std::path::Path, first: Id, source: Block, shaft: bool) -> Result<Realm> {
    let mut r = Realm::open(dir, "49", None)?;
    r.mode = Mode::Survival;
    arrive(&mut r, first)?;
    carve(&mut r, shaft);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert!(layer.life.change(&mut layer.world, SITE, source));
    r.step();
    Ok(r)
}

fn scoop(r: &Realm, id: Id) -> Result<()> {
    let input = Input {
        yaw: if id == PLAYERS[0] {
            0.
        } else {
            std::f32::consts::PI
        },
        pitch: -0.8,
        edit: Some(Edit::Place(SITE)),
        command: Some(Command::Use),
        ..Default::default()
    };
    r.input(&id, postcard::from_bytes(&postcard::to_allocvec(&input)?)?)
}

fn viewer() -> (Baseline, World) {
    (Baseline::default(), World::new(49))
}

#[test]
fn one_isolated_source_yields_one_bucket_in_either_input_order_even_after_reconnect() -> Result<()>
{
    let [a, b] = PLAYERS;
    for (source, product) in [(Water, 326), (Lava, 327)] {
        for order in [[a, b], [b, a]] {
            let dir = tempfile::tempdir()?;
            let mut r = pit(dir.path(), order[0], source, false)?;
            arrive(&mut r, order[1])?;
            let mut views = PLAYERS.map(|_| viewer());
            for (id, view) in PLAYERS.into_iter().zip(&mut views) {
                deliver(&r, id, view)?;
                assert_eq!(view.1.get(0, 116, -2), source);
            }
            for id in order {
                scoop(&r, id)?;
            }
            let tick = r.advance();
            let mut accepted = tick.actions.iter().filter(|a| a.changed.is_some());
            let winner = accepted.next().expect("one guest collects the source");
            assert_eq!(winner.changed, Some(SITE));
            assert!(accepted.next().is_none());
            for restart in [false, true] {
                if restart {
                    r.checkpoint().write()?;
                    drop(r);
                    r = Realm::open(dir.path(), "49", None)?;
                    join(&mut r)?;
                    views = PLAYERS.map(|_| viewer());
                }
                for (id, view) in PLAYERS.into_iter().zip(&mut views) {
                    let f = deliver(&r, id, view)?;
                    let items = &f.explorer.pack.items;
                    let hand = if id == winner.id { product } else { 325 };
                    assert_eq!(items.belt[0], Some(Stack::one(hand)));
                    assert_eq!(items.belt.iter().chain(&items.bag).flatten().count(), 1);
                    assert_eq!(view.1.get(0, 116, -2), Air);
                    assert!(f.placement.is_none() && f.entities.is_empty());
                    let now = f.simulation_clock;
                    let heard = std::iter::once(f.interaction.gesture(now))
                        .chain(f.peers.iter().map(|peer| peer.gesture))
                        .filter_map(|gesture| gesture.sound)
                        .collect::<Vec<_>>();
                    let cue = if source == Lava {
                        ActionSound::DrawLava
                    } else {
                        ActionSound::DrawWater
                    };
                    assert_eq!(heard, vec![(now, cue); usize::from(!restart)]);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn joining_during_a_fall_then_scooping_leaves_both_observers_and_a_late_guest_dry() -> Result<()> {
    let [a, b] = PLAYERS;
    let late = [3; 32];
    for (source, product, delay) in [(Water, 326, 5), (Lava, 327, 30)] {
        let dir = tempfile::tempdir()?;
        let mut r = pit(dir.path(), a, source, true)?;
        let mut views = [viewer(), viewer(), viewer()];
        deliver(&r, a, &mut views[0])?;
        for _ in 1..delay {
            r.step();
        }
        arrive(&mut r, b)?;
        for (id, view) in PLAYERS.into_iter().zip(&mut views) {
            deliver(&r, id, view)?;
            assert_eq!(view.1.get(0, 116, -2), source);
            assert!(view.1.get(0, 115, -2).is_fluid());
            assert_eq!(view.1.get(0, 114, -2), Air);
        }
        scoop(&r, b)?;
        assert_eq!(r.advance().actions[0].changed, Some(SITE));
        // Skip the intermediate updates, as for a slow observer.
        for _ in 0..(delay * 5) {
            r.step();
        }
        arrive(&mut r, late)?;
        for (id, view) in [a, b, late].into_iter().zip(&mut views) {
            let f = deliver(&r, id, view)?;
            assert_eq!(
                f.explorer.pack.items.belt[0],
                Some(Stack::one(if id == b { product } else { 325 }))
            );
            assert!((114..=116).all(|y| view.1.get(0, y, -2) == Air));
        }
    }
    Ok(())
}
