use super::*;

fn complete() -> (Life, World, Explorer, i32) {
    let mut w = World::with_generator(72, Generator::FurnishedEnd);
    let mut l = Life::default();
    let mut d = Dragon::new(w.seed());
    d.crystals = 0;
    assert!(d.hit(200, true));
    d.phase = Phase::Dying(199);
    l.encounter.dragon = Some(d);
    l.encounter_tick(&mut w, &[AIM.feet], &[]);
    let y = (0..120).find(|&y| w.get(1, y, 0) == EndPortal).unwrap();
    let mut a = Explorer::default();
    a.journey.dimension = Dimension::End;
    a.pack.items.belt[0] = Some(Stack {
        count: 4,
        ..Stack::one(724)
    });
    (l, w, a, y)
}

fn use_on(l: &mut Life, w: &mut World, a: &mut Explorer, [x, y, z]: Cell) {
    let dx = x.signum() as f32;
    let dz = z.signum() as f32;
    l.act(
        w,
        a,
        Aim {
            feet: [
                x as f32 + 0.5 + 2. * dx,
                y as f32 + 1.,
                z as f32 + 0.5 + 2. * dz,
            ],
            direction: [-dx * 0.8, -0.6, -dz * 0.8],
            hit: Some(([x, y, z], [x, y + 1, z])),
            can_place: true,
            ..AIM
        },
        false,
        Some(Command::Use),
    );
}

#[test]
fn dragon_refight_waits_for_all_four_sides_and_survives_restart() {
    let (mut l, mut w, mut a, y) = complete();
    for p in [[0, y, 0], [3, y, 2], [4, y, 0]] {
        use_on(&mut l, &mut w, &mut a, p);
    }
    assert_eq!(a.pack.items.belt[0].unwrap().count, 4);
    for p in [[3, y, 1], [3, y, 0], [-3, y, 0], [0, y, -3]] {
        use_on(&mut l, &mut w, &mut a, p);
    }
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(724)));
    for _ in 0..605 {
        l.encounter_tick(&mut w, &[AIM.feet], &[]);
    }
    assert_eq!(w.get(1, y, 0), EndPortal);
    assert_eq!(w.get(0, y + 4, 0), DragonEgg);
    l = reload(&l);
    restore(&mut w);
    use_on(&mut l, &mut w, &mut a, [0, y, 3]);
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(w.get(1, y, 0), Air);
    assert_eq!(w.get(0, y + 4, 0), Air);
    for t in 1..=604 {
        let mut visitor = Explorer {
            owner: 7,
            ..Default::default()
        };
        l.growth_players = vec![AIM.feet, [193., 128., 0.]];
        l.growth_slots = vec![(a.owner, Some(0)), (visitor.owner, Some(1))];
        l.encounter_tick(&mut w, &[AIM.feet], &[]);
        l.achievements.deliver(&mut a);
        l.achievements.deliver(&mut visitor);
        assert_eq!(
            a.journal.has(crate::progress::Goal::RespawnDragon),
            t == 604
        );
        assert!(!visitor.journal.has(crate::progress::Goal::RespawnDragon));
        if [1, 102, 141, 142, 502, 603].contains(&t) {
            l = reload(&l);
            restore(&mut w);
        }
        let d = l.encounter.dragon.as_ref().unwrap();
        assert_eq!(
            d.phase,
            if t == 604 {
                Phase::Flying
            } else {
                Phase::Finished
            },
            "tick {t}"
        );
        assert_eq!(
            d.crystals.count_ones(),
            ((t as u32).saturating_sub(102) / 40).min(10),
            "tick {t}"
        );
    }
    let d = l.encounter.dragon.as_mut().unwrap();
    assert_eq!(d.health, 200);
    d.hit(200, true);
    for _ in 0..200 {
        l.encounter_tick(&mut w, &[AIM.feet], &[]);
    }
    assert_eq!(w.get(1, y, 0), EndPortal);
    assert_eq!(w.get(0, y + 4, 0), Air);
    let state = serde_json::to_value(&l.encounter).unwrap();
    let xp = state["rewards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["xp"].as_u64().unwrap())
        .sum::<u64>();
    assert_eq!(xp, 12500);
}
#[test]
fn dragon_refight_rejects_occupied_blocked_and_untrusted_ring_inputs() {
    let (mut l, mut w, mut a, y) = complete();
    let p = [3, y, 0];
    for block in [Stone, Water] {
        w.set(3, y + 2, 0, block);
        use_on(&mut l, &mut w, &mut a, p);
    }
    w.set(3, y + 2, 0, Air);
    l.growth_players.push([3.5, y as f32 + 1., 0.5]);
    use_on(&mut l, &mut w, &mut a, p);
    l.growth_players.clear();
    for (feet, can_place) in [
        ([5.5, y as f32 + 1., 0.5], false),
        ([15.5, y as f32 + 1., 0.5], true),
    ] {
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet,
                can_place,
                hit: Some((p, [3, y + 1, 0])),
                ..AIM
            },
            false,
            Some(Command::Use),
        );
    }
    assert_eq!(a.pack.items.belt[0].unwrap().count, 4);
    assert_eq!(
        l.encounter
            .dragon
            .as_ref()
            .unwrap()
            .summoning_crystals()
            .count(),
        0
    );
    a.mode = Mode::Creative;
    use_on(&mut l, &mut w, &mut a, p);
    assert_eq!(a.pack.items.belt[0].unwrap().count, 4);
    let d = l.encounter.dragon.as_ref().unwrap();
    assert_eq!(d.summoning_crystals().count(), 1);
    for (k, v) in [
        ("center", json!([17, y, 0])),
        ("center", json!([-40, y, 0])),
        ("victories", json!(22)),
        ("victories", json!(0)),
        ("elapsed", json!(604)),
        ("elapsed", json!(1)),
        ("offsets", json!([2, null, null, null])),
        ("broken", json!(2)),
        ("broken", json!(16)),
    ] {
        let mut invalid = serde_json::to_value(d).unwrap();
        invalid["rematch"][k] = v;
        assert!(serde_json::from_value::<Dragon>(invalid).is_err(), "{k}");
    }
}

#[test]
fn dragon_refight_preserves_a_displaced_legacy_fountain_and_retries_a_blocked_finish() {
    let mut w = World::with_generator(41, Generator::End);
    let mut d = Dragon::new(41);
    for h in 1..w.max_y() {
        w.set(0, h, 0, Stone);
    }
    d.hit(200, true);
    d.phase = Phase::Dying(199);
    let ([x, h, z], _) = d.tick(&mut w, &[[0.5, 65., 0.5]]).experience.unwrap();
    let [x, y, z] = [x, h - 1., z].map(|v| v.floor() as i32);
    assert_ne!([x, z], [0, 0]);
    let mut old = serde_json::to_value(d).unwrap();
    old.as_object_mut().unwrap().remove("rematch");
    let mut d: Dragon = serde_json::from_value(old).unwrap();
    restore(&mut w);
    for [dx, dz] in [[3, 0], [-3, 0], [0, 3], [0, -3]] {
        d.place_crystal(&mut w, [x + dx, y, z + dz]).unwrap();
    }
    for _ in 0..604 {
        d.tick(&mut w, &[]);
    }
    assert!(d.hit(200, true));
    d.phase = Phase::Dying(199);
    w.set(x + 1, y, z, Chest);
    for _ in 0..40 {
        assert!(d.tick(&mut w, &[]).experience.is_none());
    }
    assert_eq!(w.get(x + 1, y, z), Chest);
    d = reload(&d);
    w.set(x + 1, y, z, Air);
    for _ in 0..40 {
        assert!(
            d.tick(&mut w, &[[x as f32 + 1.5, y as f32, z as f32 + 0.5]])
                .experience
                .is_none()
        );
    }
    let prizes: Vec<_> = (0..60)
        .filter_map(|_| d.tick(&mut w, &[]).experience)
        .collect();
    assert_eq!(
        prizes,
        [([x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5], 500)]
    );
    assert_eq!(w.get(x + 1, y, z), EndPortal);
    assert_eq!(w.get(x, y + 4, z), Air);
}

#[test]
fn dragon_refight_restored_spikes_unlock_after_a_broken_crystal_and_allow_another_try() {
    let (mut l, mut w, mut a, y) = complete();
    for p in [[3, y, 0], [-3, y, 0], [0, y, -3], [0, y, 3]] {
        use_on(&mut l, &mut w, &mut a, p);
    }
    let d = l.encounter.dragon.as_mut().unwrap();
    let [x, h, z, _] = rustcraft_voxel::realms::pillars(w.seed())[0];
    w.set(x, h - 3, z, Air);
    for _ in 0..142 {
        d.tick(&mut w, &[]);
    }
    assert_eq!(w.get(x, h - 3, z), Obsidian);
    assert!(!d.shatter(0));
    let p = d.summoning_crystals().next().unwrap();
    assert!(d.hit_at(w.seed(), p, 1));
    let mut d = reload(d);
    w.set(1, y, 0, Chest);
    d.tick(&mut w, &[]);
    assert_eq!(w.get(1, y, 0), Chest);
    assert_eq!(w.get(-1, y, 0), EndPortal);
    assert!(d.shatter(0));
    assert!(d.place_crystal(&mut w, [3, y, 0]).is_none());
    w.set(1, y, 0, Air);
    d.place_crystal(&mut w, [3, y, 0]).unwrap();
    for _ in 0..604 {
        d.tick(&mut w, &[]);
    }
    assert_eq!(d.phase, Phase::Flying);
    assert_eq!(d.crystals, 1023);
}

fn trigger([x, y, z]: Cell) -> Point {
    [x as f32 + 0.5, y as f32, z as f32 + 0.5]
}

#[test]
fn dragon_refight_opens_twenty_routes_and_keeps_paying_after_the_last() {
    use rustcraft_voxel::structures::gateway_pair;
    let (mut l, mut w, _, y) = complete();
    let mut sites = std::collections::BTreeSet::new();
    for victory in 1..=22 {
        if victory > 1 {
            let d = l.encounter.dragon.as_mut().unwrap();
            for [x, z] in [[3, 0], [-3, 0], [0, 3], [0, -3]] {
                d.place_crystal(&mut w, [x, y, z]).unwrap();
            }
            for _ in 0..604 {
                d.tick(&mut w, &[]);
            }
            assert!(d.hit(200, true));
            d.phase = Phase::Dying(199);
            l.time += 810;
            l.encounter_tick(&mut w, &[AIM.feet], &[]);
        }
        assert_eq!(w.get(1, y, 0), EndPortal);
        assert_eq!(w.get(0, y + 4, 0) == DragonEgg, victory == 1);
        if victory == 10 || victory == 20 {
            l = reload(&l);
            restore(&mut w);
        }
        if victory <= 20 {
            let [near, far] = gateway_pair(w.seed(), victory).unwrap();
            assert!(sites.insert(near) && sites.insert(far));
            assert_eq!(w.edited_block(near), Some(EndGateway));
            if victory > 1 {
                assert_eq!(w.loaded_block(far), None);
                assert_eq!(w.edited_block(far), None);
                assert_eq!(near[1], 75);
            }
        } else {
            assert_eq!(gateway_pair(w.seed(), victory), None);
        }
        assert_eq!(l.extra_gateways.len(), usize::from(victory.min(20) - 1));
        assert_eq!(l.gateway_birth, Some(0));
    }
    let mut collector = Explorer::default();
    for p in l.encounter.view(AIM.feet).rewards {
        l.encounter_actor(&mut collector, p);
    }
    let mut expected = Explorer::default().gear;
    expected.gain(12_000 + 500 * 21);
    assert_eq!(
        (collector.gear.levels, collector.gear.progress),
        (expected.levels, expected.progress)
    );
    // The nineteenth gate is in its 40-tick periodic cooldown.
    let site = gateway_pair(w.seed(), 19).unwrap()[0];
    assert!(l.enter_gateway(&mut w, trigger(site)).is_none());
    l.time += 100;
    for victory in 1..=20 {
        let [near, mut far] = gateway_pair(w.seed(), victory).unwrap();
        let arrival = l.enter_gateway(&mut w, trigger(near)).unwrap();
        // Two natural trees on this seed cross the default landing.
        if matches!(victory, 10 | 20) {
            assert!(arrival[1] > far[1] as f32);
            assert_eq!(
                w.get(far[0] - 1, far[1] - 1, far[2] - i32::from(victory == 20)),
                ChorusPlant
            );
            far[1] = arrival[1] as i32;
            l = reload(&l);
            restore(&mut w);
        }
        let mut outward = trigger(far);
        outward[0] += 1.;
        assert_eq!(arrival, outward, "route {victory}");
        assert_eq!(l.enter_gateway(&mut w, outward), None);
        assert_eq!(l.enter_gateway(&mut w, trigger(near)), None);
        let mut inward = trigger(near);
        inward[0] += 1.;
        assert_eq!(l.enter_gateway(&mut w, trigger(far)), Some(inward));
    }
}

#[test]
fn dragon_refight_respects_edits_and_observers_at_both_gateway_pads() {
    use rustcraft_voxel::structures::gateway_pair;
    let (mut l, mut w, _, _) = complete();
    let [near, far] = gateway_pair(w.seed(), 2).unwrap();
    l.time = 80;
    l.open_gateway(&mut w, 2, &[trigger(near)]);
    assert!(l.extra_gateways.is_empty());
    let [x, y, z] = near;
    w.set(x + 1, y, z, Chest);
    l.open_gateway(&mut w, 2, &[]);
    assert!(l.extra_gateways.is_empty());
    assert_eq!(w.get(x + 1, y, z), Chest);
    assert_eq!(w.get(x, y - 1, z), Air);
    assert_eq!(w.loaded_block(far), None);
    let [near, far] = gateway_pair(w.seed(), 3).unwrap();
    l.open_gateway(&mut w, 3, &[]);
    l.time += 100;
    assert_eq!(l.gateway_beams(&w), [Some((near, true, 1.)), None]);
    assert_eq!(w.loaded_block(far), None);
    l.growth_players.push(trigger(far));
    assert!(l.enter_gateway(&mut w, trigger(near)).is_none());
    assert_eq!(w.loaded_block(far), None);
    l.growth_players.clear();
    let [x, y, z] = far;
    w.set(x + 1, y, z, Chest);
    restore(&mut w);
    l = reload(&l);
    assert!(l.enter_gateway(&mut w, trigger(near)).is_none());
    assert_eq!(w.get(x, y - 1, z), Air);
    assert_eq!(w.get(x + 1, y, z), Chest);
    assert_eq!(w.get(60, 68, 0), EndGateway);
    for g in [
        Generator::EndIslands,
        Generator::NaturalEnd,
        Generator::TallEnd,
    ] {
        let mut w = World::with_generator(72, g);
        let mut l = Life::default();
        l.open_gateway(&mut w, 2, &[]);
        assert!(l.extra_gateways.is_empty());
    }
}

#[test]
fn dragon_refight_rejects_unknown_routes_and_remote_heights() {
    let (mut l, mut w, _, _) = complete();
    l.open_gateway(&mut w, 2, &[]);
    let mut data = serde_json::to_value(&l).unwrap();
    let valid = data["extra_gateways"]["2"].clone();
    for key in ["0", "1", "21", "255"] {
        data["extra_gateways"] = serde_json::json!({(key): valid.clone()});
        assert!(serde_json::from_value::<Life>(data.clone()).is_err());
    }
    data["extra_gateways"] = serde_json::json!({"2": valid});
    assert!(serde_json::from_value::<Life>(data.clone()).is_ok());
    data["extra_gateways"]["2"]["lift"] = 49.into();
    assert!(serde_json::from_value::<Life>(data).is_err());
}
