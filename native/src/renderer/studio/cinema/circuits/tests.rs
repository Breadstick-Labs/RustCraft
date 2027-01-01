use super::*;

fn read(scene: &Scene, [x, y, z]: [i32; 3]) -> Block {
    let p = scene.origin + IVec3::new(x, y, z);
    scene.world.loaded_block(p.to_array()).unwrap()
}

fn signal(scene: &Scene, [x, y, z]: [i32; 3]) -> u8 {
    let p = scene.origin + IVec3::new(x, y, z);
    scene.life.machines.signal(p.to_array())
}

fn verify_gate(
    source: &str,
    input: impl Fn(u64) -> bool,
    locked: impl Fn(u64) -> bool,
) -> Result<()> {
    let film = Script::parse(source)?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let mut previous = 0;
    for f in 0..shot.length {
        let frame = step(&film, shot, &mut scene, f)?;
        let t = frame.tick;
        let lock = [-25, 0, -1];
        assert_eq!(signal(&scene, lock), if locked(t) { 15 } else { 0 });
        assert_eq!(
            read(&scene, lock),
            Block::repeater([0, 0, 1], locked(t)),
            "tick {t}, south-facing lock"
        );
        assert_eq!(
            read(&scene, [-25, 0, 0]),
            Block::repeater([1, 0, 0], t.checked_sub(2).is_some_and(&input)),
            "tick {t}, entry relay"
        );
        let mut banks = 0;
        for i in 0..16 {
            // Each bank taps another four-tick relay. Attenuation starts
            // at the center tap, independently on each side.
            let up = t.checked_sub(4 * (i + 1)).is_some_and(&input);
            let x = -22 + i as i32 * 3;
            assert_eq!(
                read(&scene, [x - 1, 0, 0]),
                Block::repeater([1, 0, 0], up),
                "tick {t}, bank {i} relay"
            );
            for z in (-9_i32..=9).filter(|&z| z != 0) {
                let head = read(&scene, [x + 1, 1, z]) == PistonHeadUp;
                assert_eq!(head, up, "tick {t}, bank {i}, row {z}");
                let cap = read(&scene, [x + 1, 1 + i32::from(head), z]);
                assert!(matches!(
                    cap,
                    GoldBlock | WhiteConcrete | LightBlueConcrete | CyanConcrete
                ));
                if !head {
                    assert_eq!(read(&scene, [x + 1, 2, z]), Air);
                }
                let level = if up { 15 - z.unsigned_abs() as u8 } else { 0 };
                assert_eq!(read(&scene, [x, 0, z]), Stone);
                assert_eq!(
                    read(&scene, [x, 1, z]),
                    if up { LitWire } else { RedstoneWire }
                );
                assert_eq!(
                    signal(&scene, [x, 1, z]),
                    level,
                    "tick {t}, bank {i}, row {z}"
                );
                if head {
                    banks |= 1 << i;
                }
            }
        }
        if banks != previous {
            assert!(!frame.refresh.is_empty());
            println!("Breakwater frame {f} tick {t} raised {banks:04x}");
            previous = banks;
        }
    }
    assert_eq!(previous, 0);
    Ok(())
}

fn verify_loom(source: &str, input: impl Fn(u64) -> u8) -> Result<()> {
    let film = Script::parse(source)?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let mut previous = [0; 16];
    for f in 0..shot.length {
        let t = step(&film, shot, &mut scene, f)?.tick;
        let mut observed = [0u8; 16];
        for (i, word) in observed.iter_mut().enumerate() {
            let x = -22 + i as i32 * 3;
            let delay = (i as u64 + 1) * 8;
            let expected = t.checked_sub(delay).map_or(0, &input);
            let display = t.checked_sub(delay + 2).map_or(0, &input);
            for bit in 0..8 {
                let z = -10 + bit * 3;
                let live = expected & (1 << bit) != 0;
                assert_eq!(
                    read(&scene, [x - 1, 0, z]),
                    Block::repeater([1, 0, 0], live),
                    "tick {t}, column {i}, bit {bit} relay"
                );
                for (tap, strength) in [(x, 15), (x + 1, 14)] {
                    let level = if live { strength } else { 0 };
                    assert_eq!(
                        read(&scene, [tap, 0, z]),
                        if live { LitWire } else { RedstoneWire }
                    );
                    assert_eq!(signal(&scene, [tap, 0, z]), level);
                    for dz in [-1, 1] {
                        let lamp = read(&scene, [tap, 0, z + dz]);
                        assert_eq!(
                            lamp,
                            Block::repeater([0, 0, dz], display & (1 << bit) != 0),
                            "tick {t}, column {i}, bit {bit}"
                        );
                        // The display reads the powered texture. A powered
                        // repeater no longer adds block light to its neighbors.
                        if lamp.launch_id() == 94 {
                            *word |= 1 << bit;
                        }
                    }
                }
            }
            assert_eq!(*word, display, "tick {t}, column {i}");
        }
        if observed != previous {
            println!("Lantern Loom frame {f} tick {t} lit {observed:02x?}");
            previous = observed;
        }
    }
    assert_eq!(previous, [0; 16]);
    Ok(())
}

#[test]
fn every_output_in_both_films_matches_the_input_history() -> Result<()> {
    // The side lever toggles on ticks 80 and 108. Its relay takes two ticks.
    verify_gate(
        BREAKWATER,
        |t| matches!(t, 10..34 | 110..190),
        |t| (82..110).contains(&t),
    )?;
    // Input oracle in 400 ms slots, starting with the idle word.
    let words = [
        0x00, 0x18, 0x24, 0x42, 0x81, 0x42, 0x24, 0x18, 0, 0x18, 0x3c, 0x7e, 0xff, 0x7e, 0x3c,
        0x18, 0,
    ];
    verify_loom(LOOM, |t| {
        words.get(t as usize / 8).copied().unwrap_or_default()
    })
}

fn test_shot(stage: &str, len: u32, fps: u32, samples: u32) -> String {
    format!(
        "film 1\nfps {fps}\nshutter {samples} 0.6\nshot Test {len}\nworld 16427 15 76 15 2\nstage {stage}\ncamera 0,24,12 | 0,0,0 | 50\n"
    )
}

#[test]
fn all_lanes_fill_and_drain_over_three_cycles() -> Result<()> {
    let mut gate = test_shot("breakwater", 576, 20, 1);
    let mut loom = test_shot("loom", 960, 20, 1);
    for cycle in 0..3 {
        for edge in [8, 104] {
            gate.push_str(&format!("at {} use -26 0 0\n", cycle * 192 + edge));
        }
        for edge in [8, 168] {
            for bit in 0..8 {
                loom.push_str(&format!(
                    "at {} use -24 0 {}\n",
                    cycle * 320 + edge,
                    bit * 3 - 10
                ));
            }
        }
    }
    verify_gate(&gate, |t| (8..104).contains(&(t % 192)), |_| false)?;
    verify_loom(&loom, |t| {
        if (8..168).contains(&(t % 320)) {
            255
        } else {
            0
        }
    })
}

#[test]
fn controls_sample_once_per_game_tick_at_any_frame_rate() -> Result<()> {
    for fps in [7, 24, 30, 60] {
        for samples in [1, 5] {
            let source = test_shot("breakwater", 37, fps, samples) + "at 1 use -26 0 0\n";
            let film = Script::parse(&source)?;
            let shot = &film.shots[0];
            let mut scene = Scene::new(shot)?;
            let mut last = String::new();
            // If frame 1 still belongs to tick 0, the lever is sampled on tick 1.
            let first = u64::from((20 / fps).max(1));
            for f in 0..shot.length {
                let frame = step(&film, shot, &mut scene, f)?;
                let tick = u64::from(f) * 20 / u64::from(fps);
                assert_eq!(frame.tick, tick);
                assert_eq!(read(&scene, [-21, 1, 1]) == PistonHeadUp, tick >= first + 4);
                last = frame.digest;
            }
            assert_eq!(rehearse(&film, |_, _| Ok(()))?, [last]);
        }
    }
    Ok(())
}

#[test]
fn invalid_sets_inputs_and_checks_fail_with_context() -> Result<()> {
    for s in [
        test_shot("breakwater extra", 8, 20, 1),
        test_shot("loom", 8, 20, 1).replace("76 15 2", "76 15 1"),
        test_shot("loom", 8, 20, 1).replace("76 15 2", "110 15 2"),
        test_shot("loom", 8, 20, 1) + "stage breakwater\n",
        test_shot("loom", 8, 20, 1) + "at 1.5 use -24 0 2\n",
    ] {
        assert!(Script::parse(&s).is_err());
    }
    for (s, reason) in [
        // The signal tap is wire. The neighboring display repeater accepts clicks.
        (
            test_shot("loom", 8, 20, 1) + "at 2 use 0 0 -1\n",
            "found RedstoneWire",
        ),
        (
            test_shot("breakwater", 8, 20, 1) + "at 2 expect -21 1 1 PistonHeadUp\n",
            "expected PistonHeadUp",
        ),
        (
            test_shot("loom", 8, 20, 1) + "at 2 break -23 0 -10 RepeaterWest\n",
            "expected RepeaterWest",
        ),
        (
            test_shot("loom", 8, 20, 1) + "at 2 expect -23 0 -10 PoweredRepeater\n",
            "expected PoweredRepeater",
        ),
        (
            test_shot("meadow 8 8", 8, 20, 1) + "place 0 0 0 Lever\nat 2 use 0 0 0\n",
            "found Lever",
        ),
    ] {
        let error = rehearse(&Script::parse(&s)?, |_, _| Ok(()))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("Test frame 2") && error.contains(reason),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn directed_repeaters_keep_their_aim_and_accept_legacy_shot_cues() -> Result<()> {
    let source = test_shot("loom", 7, 20, 1)
        + "place 1 0 -13 Lever
place 0 0 -13 RepeaterWest
place -1 0 -13 RedstoneWire
at 0 expect 0 0 -13 Repeater
at 0 expect 0 0 -13 RepeaterWest
at 1 use 1 0 -13
at 3 expect 0 0 -13 PoweredRepeater
at 3 expect 0 0 -13 PoweredRepeaterWest
at 3 expect -1 0 -13 LitWire
at 4 break 0 0 -13 PoweredRepeater
at 4 expect -1 0 -13 RedstoneWire
at 5 place 0 0 -13 Repeater
at 5 expect 0 0 -13 RepeaterEast
at 6 break 0 0 -13 Repeater\n";
    let film = Script::parse(&source)?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let cell = (scene.origin + IVec3::new(0, 0, -13)).to_array();
    for f in 0..shot.length {
        let frame = step(&film, shot, &mut scene, f)?;
        match f {
            4 => assert_eq!(frame.effects, [(cell, PoweredRepeaterWest)]),
            6 => assert_eq!(frame.effects, [(cell, RepeaterEast)]),
            _ => assert!(frame.effects.is_empty()),
        }
    }
    Ok(())
}

#[test]
fn edits_rewire_a_live_branch_and_buttons_keep_the_full_pulse() -> Result<()> {
    let source = test_shot("loom", 34, 30, 3)
        + "place -2 0 -13 Lever
place -1 0 -13 RedstoneWire
place 0 0 -13 RedstoneWire
place 3 0 -13 StoneButton
at 1 use -2 0 -13
at 1 use 3 0 -13
at 1 expect 0 0 -13 RedstoneWire
at 2 expect 0 0 -13 LitWire
at 2 expect 3 0 -13 DownButton
at 3 break -1 0 -13 LitWire
at 3 expect 0 0 -13 RedstoneWire
at 5 place -1 0 -13 RedstoneWire
at 5 expect 0 0 -13 LitWire
at 6 use -2 0 -13
at 6 expect 0 0 -13 RedstoneWire
at 31 expect 3 0 -13 DownButton
at 32 expect 3 0 -13 StoneButton\n";
    rehearse(&Script::parse(&source)?, |_, _| Ok(()))?;
    Ok(())
}

#[test]
fn examples_only_drive_inputs_and_keep_the_same_state_when_seeking() -> Result<()> {
    for source in [BREAKWATER, LOOM] {
        let film = Script::parse(source)?;
        let shot = &film.shots[0];
        assert!(
            shot.events
                .values()
                .flatten()
                .all(|(_, cue)| matches!(cue, Cue::Use(_) | Cue::Expect(..)))
        );
        let mut uninterrupted = Scene::new(shot)?;
        let mut seek = Scene::new(shot)?;
        let mut digest = String::new();
        for f in 0..shot.length {
            let frame = step(&film, shot, &mut uninterrupted, f)?;
            if f == 216 {
                digest = frame.digest;
            }
        }
        for f in 0..216 {
            step(&film, shot, &mut seek, f)?;
        }
        assert_eq!(step(&film, shot, &mut seek, 216)?.digest, digest);
    }
    Ok(())
}
