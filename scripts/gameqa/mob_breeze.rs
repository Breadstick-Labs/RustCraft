#[test]
fn breeze_returns_the_same_coated_bolt_unless_cover_stops_either_leg() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};
    for cover in [None, Some(0), Some(2)] {
        let mut g = Game::new(39);
        let arrow = Formula::find(Kind::Slowness, Grade::Base)
            .unwrap()
            .stack(Delivery::Tipped);
        g.actor.pack.items.belt[0] = stack(532, 1);
        g.actor.gear.offhand = Some(arrow);
        g.press(0, Command::Use);
        g.wait(25);
        g.press(0, Command::ReleaseWeapon);
        assert_eq!(
            g.actor.pack.items.belt[0].unwrap().loaded_arrow(),
            Some(arrow)
        );
        assert_eq!(g.actor.gear.offhand, None);
        // Keep the first lateral sidestep inside the bolt's path.
        for x in [7, 9] {
            for z in 2..=5 {
                for y in 116..118 {
                    g.world.set(x, y, z, Block::Stone);
                }
            }
        }
        g.life
            .entity([8.5, 116., 3.5], Body::Creature(Creature::Breeze), 30);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0].unwrap().loaded_arrow(), None);
        let shot = g
            .life
            .entities
            .iter()
            .find(|e| e.arrow_sample().is_some())
            .unwrap()
            .id;
        for age in 0..=2 {
            if cover == Some(age) {
                g.world.set(8, 117, 6, Block::Stone);
            }
            if age < 2 {
                g.wait(1);
            }
        }
        g.reload();
        let returning = g
            .life
            .entities
            .iter()
            .find(|e| e.id == shot)
            .and_then(|e| e.arrow_sample());
        if cover == Some(0) {
            assert!(returning.is_none());
        } else {
            let (v, age) = returning.unwrap();
            assert_eq!(age, 2);
            assert!((1.45..1.6).contains(&v[2]), "{v:?}");
        }
        assert_eq!(g.actor.vitals.health, 20);
        g.wait(6);
        g.reload();
        assert_eq!(g.actor.vitals.health < 20, cover.is_none());
        assert_eq!(
            g.actor.gear.active(Effect::Slowness),
            cover.is_none().then_some(0)
        );
        assert_eq!(
            g.life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Breeze)))
                .unwrap()
                .health,
            30
        );
    }
}

#[test]
fn breeze_returns_a_pearl_to_the_near_side_of_cover_or_cancels_an_unsafe_arrival() {
    use rustcraft_survival::progress::Goal;
    for (wall, cramped) in [(false, false), (true, false), (true, true)] {
        let mut g = Game::new(39);
        for x in [7, 9] {
            for z in 2..=5 {
                for y in 116..119 {
                    g.world.set(x, y, z, Block::Stone);
                }
            }
        }
        g.life
            .entity([8.5, 116., 3.5], Body::Creature(Creature::Breeze), 30);
        g.actor.pack.items.belt[0] = stack(368, 1);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], None);
        // Insert the wall after the deflection, before the return crosses it.
        g.wait(3);
        assert!(g.life.entities.iter().any(|e| {
            e.at[2] < 6.
                && matches!(e.body, Body::Thrown { item: 368, velocity } if velocity[2] > 0.)
        }));
        if wall {
            for y in 116..119 {
                g.world.set(8, y, 6, Block::Stone);
            }
        }
        if cramped {
            for z in 3..6 {
                g.world.set(8, 118, z, Block::Stone);
            }
        }
        g.reload();
        let mut impacts = 0;
        let mut arrived = false;
        for _ in 0..14 {
            let out = g.step(None);
            if let Some(hit) = g.life.impacts.iter().find(|h| h.item == 368) {
                impacts += 1;
                assert_eq!(hit.owner, Some(g.actor.owner));
                if wall {
                    assert!((5.999..=6.).contains(&hit.at[2]));
                }
                if let Some(feet) = out.teleport {
                    assert!(!arrived);
                    arrived = true;
                    if wall {
                        assert!((5.5..=5.701).contains(&feet[2]));
                    } else {
                        assert_eq!(feet, hit.at);
                    }
                    g.player.relocate(feet);
                    assert!(!g.player.obstructed_by_edit(&g.world));
                    if wall {
                        g.player.step(&mut g.world, [0., 1.].into(), false, 0.05);
                        assert!(g.player.feet[2] < feet[2]);
                    }
                }
            } else {
                assert!(out.teleport.is_none());
            }
        }
        assert_eq!(impacts, 1);
        assert_eq!(arrived, !cramped);
        assert_eq!(g.actor.vitals.health, if cramped { 20 } else { 15 });
        assert!(!g.actor.journal.has(Goal::Blowback));
        assert!(!g.actor.journal.has(Goal::ShootArrow));
        g.reload();
        assert_eq!(g.step(None).teleport, None);
    }
}

#[test]
fn pearl_wall_contacts_relocate_once_only_if_the_avatar_has_room() {
    use rustcraft_survival::progress::Goal;
    for (wall, cover) in [
        (4, Block::Air),
        (5, Block::Air),
        (6, Block::Air),
        (7, Block::Air),
        (5, Block::IronBars),
        (5, Block::Stone),
    ] {
        let mut g = Game::new(39);
        for y in 116..119 {
            g.world.set(8, y, wall, Block::Stone);
        }
        g.world.set(8, 118, wall + 1, cover);
        g.actor.pack.items.belt[0] = stack(368, 1);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.reload();
        let mut impact = None;
        let mut arrival = None;
        for _ in 0..10 {
            let out = g.step(None);
            if let Some(hit) = g.life.impacts.iter().find(|h| h.item == 368) {
                assert_eq!(hit.owner, Some(g.actor.owner));
                assert_eq!(impact.replace(hit.at), None);
            }
            if let Some(feet) = out.teleport {
                assert_eq!(arrival.replace(feet), None);
                g.player.relocate(feet);
                assert!(!g.player.obstructed_by_edit(&g.world));
                assert!(feet[2] >= wall as f32 + 1.3);
            }
        }
        let contact = impact.unwrap();
        let face = wall as f32 + 1.;
        assert!((contact[2] - face).abs() < 0.001, "{contact:?} {wall}");
        assert_eq!(arrival.is_some(), cover == Block::Air, "{cover:?} {wall}");
        if let Some(feet) = arrival {
            // Swept pearls hit the face, then back up in sixteenths until the avatar fits.
            assert!((feet[2] - face - 5. / 16.).abs() < 0.001, "{feet:?} {wall}");
        }
        assert_eq!(
            g.actor.vitals.health,
            if arrival.is_some() { 15 } else { 20 }
        );
        assert!(!g.actor.journal.has(Goal::Adventure));
        g.reload();
        assert!(g.step(None).teleport.is_none());
    }
}

#[test]
fn breeze_hop_needs_open_headroom_and_a_grounded_cast_after_reload() {
    use rustcraft_survival::life::MobSignal;
    for cap in [4, 5] {
        let mut g = Game::new(39);
        for x in 0..16 {
            for z in 0..16 {
                g.world.set(x, 115, z, Block::Stone);
                if z <= 4 {
                    g.world.set(x, 116 + cap, z, Block::Stone);
                }
            }
        }
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::Breeze), 30);
        let mut peak = 0f32;
        let mut release = None;
        for tick in 1..=50 {
            g.wait(1);
            let e = g
                .life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Breeze)))
                .unwrap();
            peak = peak.max(e.at[1] - 116.);
            if tick == 19 {
                assert_eq!(e.at[1] > 118., cap == 5);
                g.reload();
            }
            if e.mob_signal() == MobSignal::Strike(0) {
                assert_eq!(e.at[1], 116.);
                release = Some(tick);
                break;
            }
        }
        assert_eq!(release, Some(if cap == 4 { 31 } else { 47 }));
        if cap == 4 {
            assert_eq!(peak, 0.);
        } else {
            assert!((2.5..2.7).contains(&peak));
        }
    }
}

#[test]
fn wind_charge_preserves_credit_and_shared_cooldown_across_restart() {
    use rustcraft_survival::life::ShotKind;
    for wall in [true, false] {
        let mut g = Game::new(39);
        for x in [7, 9] {
            for z in 2..=5 {
                for y in 116..118 {
                    g.world.set(x, y, z, Block::Stone);
                }
            }
        }
        g.life
            .entity([8.5, 116., 3.5], Body::Creature(Creature::Breeze), 1);
        g.actor.pack.items.belt[0] = stack(723, 1);
        g.actor.pack.items.belt[1] = stack(723, 2);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.press(1, Command::Use);
        g.reload();
        let mut moving = g.life.entities.iter().filter_map(|e| match e.body {
            Body::Shot {
                kind: ShotKind::WindCharge,
                velocity,
            } => Some(velocity),
            _ => None,
        });
        let velocity = moving.next().unwrap();
        assert!(velocity[0].abs() < 0.026 && velocity[1].abs() < 0.026);
        assert!((-1.526..-1.474).contains(&velocity[2]));
        assert!(moving.next().is_none());
        if wall {
            g.world.set(8, 117, 6, Block::Stone);
        }
        g.wait(7);
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], stack(723, 2));
        assert_eq!(g.actor.journal.kills, u32::from(!wall));
        assert_eq!(
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::Breeze))),
            wall
        );
        assert_eq!(g.actor.vitals.health, 20);
        g.reload();
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], stack(723, 1));
    }
}

#[test]
fn wind_charge_rings_a_bell_and_reaches_a_switch_through_stone() {
    for (screen, signal) in [(Block::Stone, 15), (Block::Bedrock, 0)] {
        let mut g = Game::new(89);
        g.player.pitch = -std::f32::consts::FRAC_PI_2;
        g.actor.pack.items.belt[0] = stack(723, 1);
        let switch = [10, 116, 8];
        for (x, z, b) in [
            (9, 8, screen),
            (10, 8, Block::Lever),
            (7, 8, Block::Bell),
            (8, 9, Block::Campfire),
            (8, 7, Block::LitTwoRedCandle),
            (7, 7, Block::IronTrapdoor),
            (7, 9, Block::FenceGate),
        ] {
            g.world.set(x, 116, z, b);
        }
        g.life
            .machines
            .edit(&mut g.world, switch, [0., 0., -1.], [0, -1, 0]);
        g.press(0, Command::Use);
        g.wait(1);
        assert_eq!(g.life.machines.signal(switch), 0);
        g.reload();
        g.wait(1);
        assert_eq!(
            g.life.notes.iter().filter(|n| n.at == [7, 116, 8]).count(),
            1
        );
        g.wait(2);
        assert_eq!(g.life.machines.signal(switch), signal);
        g.reload();
        assert_eq!(g.life.machines.signal(switch), signal);
        let mut block = |x, z| g.world.get(x, 116, z);
        assert!(block(8, 9).campfire_lit());
        assert_eq!(block(8, 7).candle(), Some((2, false)));
        assert_eq!(block(7, 7), Block::IronTrapdoor);
        assert!(block(7, 9).is_open_gate());
        assert_eq!(g.actor.pack.items.belt[0], None);
        assert_eq!(g.actor.vitals.health, 20);
    }
}

fn wind_course() -> Game {
    let mut g = Game::new(89);
    for x in 4..13 {
        for z in 4..13 {
            for y in 120..131 {
                g.world.set(x, y, z, Block::Air);
            }
        }
    }
    g.player.pitch = -std::f32::consts::FRAC_PI_2;
    g
}

fn advance_wind(g: &mut Game) {
    g.player.step(&mut g.world, Default::default(), false, 0.05);
    g.life.tick_players(&mut g.world, [(&g.actor, &g.player)]);
    g.player.apply_push(&g.world);
    g.life
        .tick_avatar(&mut g.world, &mut g.actor, &mut g.player, false);
}

#[test]
fn wind_charge_launch_covers_only_the_climb_after_restart() {
    for drop in [0, 6] {
        let mut g = wind_course();
        g.actor.pack.items.belt[0] = stack(723, 1);
        g.press(0, Command::Use);
        advance_wind(&mut g);
        advance_wind(&mut g);
        let lift = g.player.launch_velocity().expect("upward wind impulse");
        assert!((21.7..22.).contains(&lift[1]), "{lift:?}");
        let mut high = 116.0_f32;
        for tick in 0..90 {
            advance_wind(&mut g);
            high = high.max(g.player.feet[1]);
            if tick == 7 {
                for x in 4..13 {
                    for z in 4..13 {
                        for y in 116 - drop..116 {
                            g.world.set(x, y, z, Block::Air);
                        }
                        g.world.set(x, 115 - drop, z, Block::Stone);
                    }
                }
                g.reload();
            }
            if g.player.grounded() {
                break;
            }
        }
        assert!(
            high > 121. && g.player.grounded(),
            "{high} {:?}",
            g.player.feet
        );
        assert_eq!(g.player.feet[1], (116 - drop) as f32);
        assert_eq!(g.actor.vitals.health, if drop == 0 { 20 } else { 17 });
        if drop == 0 {
            // The very next ordinary fall must pay its full distance.
            g.reload();
            g.player.relocate([8.5, 122., 8.5]);
            for _ in 0..40 {
                advance_wind(&mut g);
                if g.player.grounded() {
                    break;
                }
            }
            assert_eq!(g.actor.vitals.health, 17);
        }
    }
}

#[test]
fn wind_charge_uses_only_a_loaded_partner_after_reload() {
    use rustcraft_survival::travel::Dimension;
    use rustcraft_voxel::portals;
    for (loaded, intact, blocked) in [
        (true, true, false),
        (true, true, true),
        (false, true, false),
        (true, false, false),
    ] {
        let mut g = Game::new(89);
        let mut home = Game::new(89);
        home.world = World::with_generator(89, g.world.generator().nether());
        home.actor.journey.dimension = Dimension::Nether;
        home.actor.owner = 43;
        for each in [&mut g, &mut home] {
            let gate = portals::build_gate(&mut each.world, [8, 116, 5]);
            each.life.gates.push(gate);
            for x in 7..=10 {
                for z in 1..=10 {
                    if z != 5 {
                        for y in 116..=119 {
                            each.world.set(x, y, z, Block::Air);
                        }
                        each.world.set(x, 115, z, Block::Stone);
                    }
                }
            }
            each.world.set(8, 117, 2, Block::Stone);
            each.world.set(9, 117, 2, Block::Bell);
        }
        if blocked {
            home.world.set(8, 117, 4, Block::Stone);
        }
        if !intact {
            home.world.set(8, 116, 5, Block::Air);
        }
        home.reload();
        if loaded {
            home.world.get(8, 117, 5);
        }
        let loaded_count = home.world.loaded_count();
        let has_shot = |g: &Game| {
            g.life
                .entities
                .iter()
                .any(|e| e.health > 0 && matches!(e.body, Body::Shot { .. }))
        };
        let rang = |g: &Game| g.life.notes.iter().any(|n| n.at == [9, 117, 2]);
        g.actor.pack.items.belt[0] = stack(723, 1);
        g.press(0, Command::Use);
        g.wait(1);
        assert_eq!(g.actor.pack.items.belt[0], None);
        assert!(has_shot(&g));
        g.reload();
        g.wait(1);
        let mut crossings = g.life.wind_passages(&g.world);
        assert_eq!(crossings.len(), 1);
        let shot = crossings.pop().unwrap();
        assert_eq!(shot.destination(), Dimension::Nether);
        shot.arrive_loaded(&mut home.life, &home.world);
        assert_eq!(home.world.loaded_count(), loaded_count);
        assert_eq!(has_shot(&home), loaded && intact);
        assert!(g.life.wind_passages(&g.world).is_empty());
        g.reload();
        home.reload();
        assert!(!has_shot(&g));
        for _ in 0..5 {
            g.wait(1);
            home.wait(1);
            assert!(!rang(&g));
            assert!(g.life.wind_passages(&g.world).is_empty());
            assert!(home.life.wind_passages(&home.world).is_empty());
        }
        assert!(!has_shot(&home));
        assert_eq!(rang(&home), loaded && intact && !blocked);
        assert_eq!(g.actor.journey.dimension, Dimension::Overworld);
        assert_eq!(home.actor.journey.dimension, Dimension::Nether);
    }
}

#[test]
fn wind_charge_lifts_a_trampled_field_landing_without_erasing_fall_damage() {
    for (floor, release) in [
        (Block::Farmland, 10),
        (Block::Farmland, 11),
        (Block::DirtPath, 10),
    ] {
        let mut g = wind_course();
        // The small horizontal impulse can leave a foot over the next cell.
        for z in 7..=9 {
            g.world.set(8, 115, z, floor);
        }
        g.world.set(9, 115, 8, Block::Water);
        g.player.relocate([8.5, 120., 8.5]);
        g.wait(1);
        for _ in 0..release {
            advance_wind(&mut g);
        }
        g.actor.pack.items.belt[0] = stack(723, 1);
        g.press(0, Command::Use);
        advance_wind(&mut g);
        assert_eq!(g.actor.pack.items.belt[0], None);
        assert_eq!(g.actor.vitals.health, if release == 10 { 20 } else { 19 });
        advance_wind(&mut g);
        assert_eq!(
            g.world.get(8, 115, 8),
            if floor == Block::Farmland {
                Block::Dirt
            } else {
                floor
            }
        );
        let landing = if floor == Block::Farmland {
            116.
        } else {
            115.9375
        };
        assert_eq!(g.player.feet, [8.5, landing, 8.5]);
        assert_eq!(g.actor.vitals.health, 19);
        assert!(g.player.launch_velocity().is_some_and(|v| v[1] > 20.));
        for _ in 0..8 {
            advance_wind(&mut g);
        }
        assert!(g.player.feet[1] > 121.);
        g.reload();
        for _ in 0..80 {
            advance_wind(&mut g);
            if g.player.grounded() {
                break;
            }
        }
        assert!(g.player.grounded());
        assert_eq!(g.actor.vitals.health, 19);
        assert_eq!(g.player.feet[1], landing);
        g.player.relocate([8.5, 122., 8.5]);
        for _ in 0..40 {
            advance_wind(&mut g);
            if g.player.grounded() {
                break;
            }
        }
        assert!(g.player.grounded());
        assert_eq!(g.actor.vitals.health, 16);
    }
}

#[test]
fn a_fatal_landing_keeps_its_cause_after_reload() {
    for hp in [20, 1] {
        let mut g = Game::new(0);
        g.actor.vitals.health = hp;
        g.player.relocate([8.5, 123., 8.5]);
        g.wait(1);
        for _ in 0..32 {
            advance_wind(&mut g);
            if g.player.feet[1] == 116. {
                break;
            }
        }
        assert_eq!(g.player.feet, [8.5, 116., 8.5]);
        assert!(g.actor.vitals.health < hp);
        g.reload();
        assert_eq!(g.actor.vitals.health == 0, hp == 1);
        assert_eq!(
            g.actor.vitals.death_message() == "Fell from a height",
            hp == 1
        );
    }
}
