use super::*;
use rustcraft_survival::life::Form;
use std::ffi::OsString;

const BASIC: &str =
    "film 1\nshot Test 12\nworld 73 8 95 8 1\nstage meadow 6 6\ncamera 0,2,5 | 0,1,0 | 48\n";

fn check_text(source: &str) -> Result<()> {
    check(&Script::parse(source)?, |_, _| Ok(()))
}

#[test]
fn scripted_chest_lids_share_a_hinge_reverse_and_reset() -> Result<()> {
    let left = Block::Chest.chest_pose(2, 1);
    let right = left.chest_partner([0; 3]).unwrap().1;
    let source = format!(
        "{BASIC}place 0 0 0 {left:?}
place 1 0 0 {right:?}
at 1 lid 0 0 0 open
at 3 lid 1 0 0 close
at 6 use 1 0 0
at 9 break 0 0 0 {left:?}
"
    );
    let film = Script::parse(&source)?;
    let shot = &film.shots[0];
    let replay = || -> Result<Vec<_>> {
        let mut scene = Scene::new(shot)?;
        (0..shot.length)
            .map(|f| {
                let frame = scene.advance(&film, shot, f, &mut || Ok(()))?;
                let data = scene.lid_transforms();
                assert_eq!(data[1][0][3], 0.);
                Ok((frame.digest, data[0]))
            })
            .collect()
    };
    let frames = replay()?;
    assert_eq!(replay()?, frames);
    let sine = |n: usize| frames[n].1[1][2];
    assert_eq!(frames[2].1[0][3], 1.);
    assert!(sine(2) > 0. && sine(3) > sine(2) && sine(4) < sine(3));
    assert_eq!(sine(5), 0.);
    assert!(sine(8) > 0.);
    assert_eq!(sine(9), 0.);
    assert!(check_text(&format!("{BASIC}lid 0 0 0 open")).is_err());
    assert!(check_text(&format!("{BASIC}place 0 0 0 {left:?}\nlid 0 0 0 open")).is_err());
    assert!(Script::parse(&format!("{BASIC}lid 0 0 0 flip")).is_err());
    Ok(())
}

#[test]
fn scripted_shulker_lids_lift_on_the_placed_axis_and_reset() -> Result<()> {
    let b = Block::ShulkerBox;
    let source = format!(
        "{BASIC}place 0 0 0 {b:?}
at 1 use 0 0 0
at 3 lid 0 0 0 close
at 6 lid 0 0 0 open
at 9 break 0 0 0 {b:?}
"
    );
    let film = Script::parse(&source)?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let mut frames = Vec::new();
    for f in 0..shot.length {
        scene.advance(&film, shot, f, &mut || Ok(()))?;
        frames.push(scene.lid_transforms()[0]);
    }
    assert_eq!(frames[1][0][3], -1.);
    assert_eq!(frames[2][1], [0., 1., 0., 2. / film.fps as f32]);
    assert!(frames[3][1][3] > frames[4][1][3]);
    assert_eq!(frames[5][0][3], 0.);
    assert!(frames[8][1][3] > 0.);
    assert_eq!(frames[9][0][3], 0.);
    Ok(())
}

#[test]
fn hero_cuts_keep_the_two_sides_of_the_loop_adjacent() -> Result<()> {
    let film = Script::parse(HERO)?;
    assert_eq!(
        (film.length, film.fps, film.start, film.size),
        (720, 30, 15, [1920, 1080])
    );
    assert_eq!((film.samples, film.shutter), (3, 0.55));
    let mut output = vec![false; 720];
    for (i, (name, first, length)) in [
        ("Dawn", 705, 108),
        ("Timber", 93, 75),
        ("Rise", 168, 180),
        ("Porch", 348, 87),
        ("Crossing", 435, 114),
        ("Charge", 549, 156),
    ]
    .into_iter()
    .enumerate()
    {
        let shot = &film.shots[i];
        assert_eq!(
            (&*shot.name, film.number(shot, 0), shot.length),
            (name, first, length)
        );
        for f in 0..length {
            let n = film.number(shot, f);
            assert!(!std::mem::replace(&mut output[n as usize], true));
            assert_eq!(film.locate(n), (i, f));
        }
    }
    assert!(output.into_iter().all(|x| x));
    assert_eq!(film.locate(719), (0, 14));
    assert_eq!(film.locate(0), (0, 15));
    let gallery = Script::parse(GALLERY)?;
    assert_eq!((gallery.length, gallery.size), (219, [1280, 720]));
    assert_eq!(gallery.locate(216), (2, 0));
    Ok(())
}

#[test]
fn cottage_torches_have_support_from_the_first_lit_frame() -> Result<()> {
    use Block::*;
    // A seek also replays all edits up to the target, including on odd
    // frames where the world mesh is still showing the previous course.
    let film = Script::parse(
        "film 1
shot Rise 180
world 16427 805 69 -660 2
stage lot
remesh 2
build cottage 180
camera 6,2,8 | 5,2,5 | 42
shot Inside 1
world 16427 805 69 -660 2
stage interior
camera 0,2,0 | -3,2,-3 | 42",
    )?;
    for shot in &film.shots {
        let mut scene = Scene::new(shot)?;
        for f in 0..shot.length {
            step(&film, shot, &mut scene, f)?;
            let check = |p: IVec3, support: Block| {
                let at = scene.origin + p;
                let torch = scene.world.loaded_block(at.to_array()).unwrap();
                assert_eq!(torch.launch_id(), 50, "{p:?} at frame {f}");
                let mount = at + IVec3::from_array(torch.support().unwrap());
                assert_eq!(
                    scene.world.loaded_block(mount.to_array()),
                    Some(support),
                    "{torch:?} at {p:?} on frame {f}"
                );
            };
            if shot.name == "Inside" {
                check(IVec3::new(-3, 2, -3), Bookshelf);
            }
            for side in [-1, 1] {
                for (first, x, y, z, support) in [
                    (144, 5, 2, 1, Log),
                    (148, 5, 2, 5, Log),
                    (148, 2, 1, 2, Planks),
                    (163, 9, 1, 2, Log),
                ] {
                    if shot.name == "Inside" || f >= first {
                        check(IVec3::new(x, y, side * z), support);
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn nightfall_builders_work_both_ends_and_leave_the_porch_ready() -> Result<()> {
    let film = Script::parse(HERO)?;
    let rise = &film.shots[2];
    let mut scene = Scene::new(rise)?;
    let mut behind = [false; 2];
    let mut front = [false; 2];
    let mut above = [false; 2];
    for frame in 0..rise.length {
        step(&film, rise, &mut scene, frame)?;
        for (i, name) in ["scout", "keeper"].into_iter().enumerate() {
            let peer = scene.peers.iter().find(|p| p.name == name).unwrap();
            let [x, y, z] = peer.feet;
            let floor = [
                x.floor() as i32,
                (y - 0.01).floor() as i32,
                z.floor() as i32,
            ];
            let top = rustcraft_voxel::player::standing_on(&mut scene.world, floor);
            assert_eq!(
                top.map(|p| p[1]),
                Some(y),
                "{name} at {floor:?}, frame {frame}"
            );
            let local = IVec3::from_array(floor) - scene.origin;
            behind[i] |= local.x < -4 && peer.swing != 0;
            front[i] |= local.x > 4 && peer.swing != 0;
            above[i] |= local.y >= 3 && peer.swing != 0;
        }
    }
    assert_eq!((behind, front, above), ([true; 2], [true; 2], [true; 2]));

    // Check the whole lot through the cut, including disassembled scaffolding.
    let porch = &film.shots[3];
    let mut next = Scene::new(porch)?;
    step(&film, porch, &mut next, 0)?;
    assert_eq!(scene.origin, next.origin);
    for x in -13..=13 {
        for z in -14..=14 {
            for y in -1..=10 {
                let cell = (scene.origin + IVec3::new(x, y, z)).to_array();
                assert_eq!(
                    scene.world.loaded_block(cell),
                    next.world.loaded_block(cell),
                    "{cell:?}"
                );
            }
        }
    }
    for p in &scene.peers {
        let same = next.peers.iter().find(|q| q.name == p.name).unwrap();
        assert!((glam::Vec3::from(p.feet) - glam::Vec3::from(same.feet)).length() < 0.25);
    }
    Ok(())
}

#[test]
fn nightfall_charge_keeps_both_ranks_in_motion() -> Result<()> {
    let film = Script::parse(HERO)?;
    let charge = &film.shots[5];
    let mut scene = Scene::new(charge)?;
    step(&film, charge, &mut scene, 0)?;
    let allies: Vec<_> = scene.peers.iter().map(|p| p.feet[2]).collect();
    let foes: Vec<_> = scene.entities.iter().map(|e| e.at[2]).collect();
    for frame in 0..charge.length {
        if frame > 0 {
            step(&film, charge, &mut scene, frame)?;
        }
        // Flying projectiles and blazes have their own overhead paths.
        let ground = scene.peers.iter().map(|p| p.feet).chain(
            scene
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(_)) && e.at[1] == scene.origin.y as f32)
                .map(|e| e.at),
        );
        let mut occupied = Vec::new();
        for feet in ground {
            for cell in rustcraft_voxel::player::occupied_cells(feet) {
                assert_eq!(
                    scene.world.loaded_block(cell),
                    Some(Block::Air),
                    "obstruction at {cell:?} on frame {frame}"
                );
            }
            let at = glam::Vec3::from(feet);
            for other in &occupied {
                assert!(
                    at.distance_squared(*other) > 0.6 * 0.6,
                    "overlapping ranks at {at:?} and {other:?} on frame {frame}"
                );
            }
            occupied.push(at);
        }
    }
    let advancing = scene
        .peers
        .iter()
        .zip(allies)
        .filter(|(p, z)| p.feet[2] < *z - 2.)
        .count();
    let oncoming = scene
        .entities
        .iter()
        .zip(foes)
        .filter(|(e, z)| e.at[2] > *z + 2.)
        .count();
    assert!(
        advancing >= 100 && oncoming >= 150,
        "{advancing} vs {oncoming}"
    );
    Ok(())
}

#[test]
fn seeded_world_cameras_and_interactions_rehearse_without_an_adapter() -> Result<()> {
    check_text(STARTER)?;
    smoke_test()
}

#[test]
fn expressions_tracks_and_cues_share_a_local_clock() -> Result<()> {
    let film = Script::parse(&format!(
        "{BASIC}
let offset = 1 + 4*2 - 6/3
let s, c = sincos(pi/2)
clock 6000 + floor(t)*2
daylight 0.25
at 10 daylight linear 0.75
at 10 camera smooth offset,2,5 | s,c,0 | 60
player A coast
pose A 0,0,-1 | 0,0
at 10 pose A linear 2,0,-1 | pi,-0.25
at 2 hold A 35:9
at 3 swing A
at 4 crouch A on
at 4 place 0 0 0 #7
at 5 break 0 0 0 Log
at 5 expect 0 0 0 Air
at 6 hold A none
at 9 crouch A off"
    ))?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    for n in 0..12 {
        let frame = step(&film, shot, &mut scene, n)?;
        assert_eq!(frame.tick, u64::from(n) * 2 / 3);
        let peer = &scene.peers[0];
        assert_eq!(peer.sneak, (4..9).contains(&n));
        assert_eq!(
            peer.held.map(|s| (s.id, s.meta)),
            (2..6).contains(&n).then_some((35, 9))
        );
        assert_eq!(!frame.effects.is_empty(), n == 5);
        if n == 5 {
            let c = frame.cameras[0];
            assert_eq!(
                (c.eye, c.fov, c.clock, c.daylight),
                ([4., 2., 5.5], 54., 6010, 0.5)
            );
            assert_eq!(peer.feet, [9.5, 95., 7.5]);
            assert_eq!(peer.swing, 5);
            assert_eq!(peer.pitch, -0.125);
        }
        if n >= 10 {
            assert_eq!(frame.cameras[0].fov, 60.);
        }
    }
    Ok(())
}

#[test]
fn camera_samples_do_not_repeat_gameplay_and_frames_do_not_leak_between_shots() -> Result<()> {
    let shot = "world 73 8 95 8 1\nstage meadow 6 6\nplace 0 0 0 Log\nat 1 break 0 0 0 Log\nplayer A keeper\npose A u,0,0 | 0,0\ncamera t,2,5 | 0,1,0 | 45\n";
    let film = Script::parse(&format!(
        "film 1\nfps 24\nshutter 4 1\nshot One 4\n{shot}shot Two 4\n{shot}"
    ))?;
    let mut replay = vec![];
    for shot in &film.shots {
        let mut scene = Scene::new(shot)?;
        for f in 0..shot.length {
            let frame = step(&film, shot, &mut scene, f)?;
            assert_eq!(frame.cameras.len(), 4);
            assert_eq!(frame.cameras[3].eye[0], f as f32 + 1.375);
            assert_eq!(scene.peers[0].feet[0], 8.5 + (f as f32 + 0.125) / 4.);
            assert_eq!(frame.effects.len(), usize::from(f == 1));
            replay.push(frame.digest);
        }
    }
    assert_eq!(&replay[..4], &replay[4..]);
    Ok(())
}

#[test]
fn staged_horses_keep_their_coats_and_ids_without_creating_birth_records() -> Result<()> {
    let film = Script::parse(&format!(
        "{BASIC}
mob fern Horse coat Black marking Spots
pose fern 0,0,0
at 2 show fern off
at 5 show fern on
at 7 recast fern young Horse coat Gray
at 8 recast fern mob Sheep dye 3
at 9 recast fern mob Horse coat Black marking Spots
young foal Horse coat Creamy
pose foal 1,0,0
"
    ))?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let mut replay = Scene::new(shot)?;
    let mut coat = None;
    for frame in 0..shot.length {
        let shown = step(&film, shot, &mut scene, frame)?;
        assert_eq!(shown.digest, step(&film, shot, &mut replay, frame)?.digest);
        let cast = &scene.entities;
        let foal = cast.last().unwrap();
        assert_eq!(foal.id, 2);
        assert!(matches!(
            foal.body,
            Body::Young(rustcraft_survival::life::Creature::Horse)
        ));
        if (2..5).contains(&frame) {
            assert_eq!(cast.len(), 1);
        } else {
            let fern = &cast[0];
            assert_eq!(fern.id, 1);
            assert_eq!(fern.health, 10);
            match frame {
                7 => assert_ne!(fern.form.horse(), coat),
                8 => assert_eq!(
                    fern.form,
                    Form::Wool {
                        dye: 3,
                        shorn: false
                    }
                ),
                _ => assert_eq!(
                    fern.form.horse().unwrap(),
                    *coat.get_or_insert(fern.form.horse().unwrap())
                ),
            }
        }
        assert!(serde_json::to_value(&scene.life)?.get("horses").is_none());
    }
    Ok(())
}

#[test]
fn a_glow_squid_recasts_in_place_without_recoloring_the_ordinary_squid() -> Result<()> {
    use rustcraft_survival::life::Creature::{GlowSquid, Squid};
    let film = Script::parse(&format!(
        "{BASIC}
mob opal GlowSquid
pose opal 0,1,0
mob reef Squid
pose reef 1,1,0
at 2 recast opal mob GlowSquid dim
at 5 recast opal young GlowSquid ink
at 9 recast opal young GlowSquid
"
    ))?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let mut replay = Scene::new(shot)?;
    for frame in 0..shot.length {
        let shown = step(&film, shot, &mut scene, frame)?;
        assert_eq!(shown.digest, step(&film, shot, &mut replay, frame)?.digest);
        let [opal, reef] = scene.entities.as_slice() else {
            panic!("expected two squid")
        };
        assert_eq!((opal.id, reef.id), (1, 2));
        assert!(matches!(reef.body, Body::Creature(Squid)));
        assert_eq!((reef.form, reef.ink_age()), (Form::Natural, None));
        assert!(matches!(
            (frame, opal.body),
            (0..5, Body::Creature(GlowSquid)) | (5.., Body::Young(GlowSquid))
        ));
        let state = match frame {
            2..5 => (50, None),
            5..9 => (94, Some(6)),
            _ => (0, None),
        };
        assert_eq!((opal.dark_ticks(), opal.ink_age()), state);
        assert!(
            serde_json::to_value(&scene.life)?
                .get("glow_squids")
                .is_none()
        );
    }
    Ok(())
}

#[test]
fn scripted_cubes_keep_their_sizes_through_recasts() -> Result<()> {
    let film = Script::parse(&format!(
        "{BASIC}mob drop Slime
pose drop 0,0,0
at 1 recast drop mob Slime variant SemiLarge
at 2 recast drop mob MagmaCube variant Medium
at 3 recast drop young Slime
"
    ))?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    for n in 0..4 {
        step(&film, shot, &mut scene, n)?;
        let cube = &scene.entities[0];
        assert_eq!(cube.id, 1);
        assert_eq!(cube.cube_size(), Some(4 - n as u8));
    }
    Ok(())
}

#[test]
fn rainbow_wool_scripts_follow_the_film_clock_and_clear_on_recast() -> Result<()> {
    let film = Script::parse(&format!(
        "{BASIC}
mob fern Sheep jeb_ dye 14
pose fern 0,0,0
at 4 recast fern young Sheep shorn dye 14 jeb_
at 8 recast fern mob Sheep dye 14
"
    ))?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let mut replay = Scene::new(shot)?;
    for frame in 0..shot.length {
        let a = step(&film, shot, &mut scene, frame)?;
        let b = step(&film, shot, &mut replay, frame)?;
        assert_eq!(a.digest, b.digest);
        let e = &scene.entities[0];
        assert_eq!(
            e.form,
            Form::Wool {
                dye: 14,
                shorn: (4..8).contains(&frame)
            }
        );
        assert_eq!(
            e.rainbow_wool_tick(),
            (frame < 8).then_some(frame * 20 / film.fps)
        );
    }
    Ok(())
}

#[test]
fn staged_models_change_on_cue_without_renumbering_the_cast() -> Result<()> {
    let film = Script::parse(&format!(
        "{BASIC}
projectile pip Egg
pose pip 0,1,0
at 2 pose pip linear 0,1,1
at 3 show pip off
at 4 show pip on
at 5 recast pip young Chicken
at 6 recast pip mob Sheep shorn dye 14
at 7 recast pip mob Sheep dye 3
at 8 recast pip mob ChargedCreeper
at 9 recast pip mob SaddledPig
at 10 recast pip drop 50
at 11 recast pip projectile Eye
mob second Cow
pose second -1,0,-1
"
    ))?;
    let shot = &film.shots[0];
    let mut first = Scene::new(shot)?;
    let mut replay = Scene::new(shot)?;
    for n in 0..12 {
        let a = step(&film, shot, &mut first, n)?;
        let b = step(&film, shot, &mut replay, n)?;
        assert_eq!(a.digest, b.digest);
        let cast = &first.entities;
        assert_eq!(cast.last().unwrap().id, 2);
        assert_eq!(first.encounter.eyes.len(), usize::from(n == 11));
        if n == 3 || n == 11 {
            assert_eq!(cast.len(), 1);
            continue;
        }
        let pip = &cast[0];
        assert_eq!(pip.id, 1);
        assert_eq!(
            pip.form,
            match n {
                6 => Form::Wool {
                    dye: 14,
                    shorn: true
                },
                7 => Form::Wool {
                    dye: 3,
                    shorn: false
                },
                _ => Form::Natural,
            }
        );
        match (n, pip.body) {
            (0 | 4, Body::Thrown { velocity, .. }) => assert_eq!(velocity, [1., 0., 0.]),
            (1 | 2, Body::Thrown { velocity, .. }) => assert_eq!(velocity, [0., 0., 0.5]),
            (5, Body::Young(_)) | (6 | 7, Body::Creature(_)) | (10, Body::Drop(_)) => (),
            (8, Body::Creature(rustcraft_survival::life::Creature::Creeper)) => {
                assert!(pip.powered())
            }
            (9, Body::Creature(rustcraft_survival::life::Creature::Pig)) => assert!(pip.saddled()),
            _ => panic!("Unexpected actor at {n}: {pip:?}"),
        }
    }
    Ok(())
}

#[test]
fn dragon_and_eye_follow_the_shot_clock_without_advancing_the_encounter() -> Result<()> {
    let source = format!(
        "{BASIC}
mob d Dragon
pose d 0,6,0
at 4 pose d linear 2,6,0
at 9 show d off
projectile e Eye
pose e 0,2,0
at 10 show e off
"
    );
    let film = Script::parse(&source)?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    let mut last = String::new();
    for n in 0..12 {
        let frame = step(&film, shot, &mut scene, n)?;
        last = frame.digest;
        assert!(scene.entities.is_empty());
        assert_eq!(scene.encounter.eyes.len(), usize::from(n < 10));
        assert_eq!(scene.encounter.dragon.is_some(), n < 9);
        if let Some(d) = &scene.encounter.dragon {
            assert_eq!(d.crystals, 0);
            assert_eq!(d.wing_phase(), frame.tick as f32 * 0.24);
            assert_eq!(d.position, [8.5 + 0.5 * n.min(4) as f32, 101., 8.5]);
            if n > 0 {
                assert_eq!(d.velocity, [0.5, 0., 0.]);
            }
        }
    }
    assert_eq!(last, rehearse(&film, |_, _| Ok(()))?[0]);
    let blank = Script::parse(BASIC)?;
    assert_ne!(last, rehearse(&blank, |_, _| Ok(()))?[0]);
    for suffix in [
        "mob f Dragon\npose f 1,1,1",
        "hearts d on",
        "at 4 recast e young Dragon",
        "at 4 recast e mob Sheep dye 16",
        "at 4 recast e mob Pig shorn",
        "at 4 recast e projectile Unknown",
    ] {
        assert!(
            check_text(&format!("{source}{suffix}\n")).is_err(),
            "{suffix}"
        );
    }
    Ok(())
}

#[test]
fn reject_invalid_scripts_without_touching_a_gpu() {
    for text in [
        "film 2",
        "fps 24\nfilm 1",
        "film 1\nfps 121",
        "film 1\nshutter 0 0",
        "film 1\nsize 4096 4096",
        "film 1\nsize 4294967295 5",
        "film 1\nshot A 36001",
        "film 1\nshot B 7\nworld 42 -2147483648 70 0",
        "film 1\nshot NoStage 12\ncamera 2,2,2|1,1,1|60",
    ] {
        assert!(Script::parse(text).is_err(), "{text}");
    }
    for cue in [
        "at 0 camera 1,2,3|1,2,4|40",
        "at 13 camera 1,2,3|1,2,4|40",
        "at 12 use 1 2 3",
        "at 2 clock 9000",
        "hold nobody 7",
        "at 1 break 0 0 0 Air",
        "fill 1 0 0 0 0 0 Dirt",
        "fill -99 0 0 2 0 0 Log",
        "place 0 -2147483648 0 Air",
        "stage tree -2147483648 0 3",
        "stage meadow 1 -2147483648",
        "place 0 0 0 Unobtainium",
        "place 0 0 0 #99999",
        "build cottage 0",
        "remesh 0",
        "remesh 2\nremesh 1",
        "world 55 0 4 0",
        "let t = 9",
        "let bad = unknown",
        "let bad = max(6)",
        "let bad = random()",
        "let bad = ----------------------------1",
        "let bad = 309 + 😅",
        "exec film",
        "player Test unknown",
        "player Bob coast\npov Bob",
        "player Bob keeper\npose Bob 0,0,0|0,0\nmeal Bob 1",
        "mob A Sheep\nhold A 99",
        "mob B Sheep\npose B 0,0,0\nshow B on\nshow B off",
        "player Sara coast\nplayer Sara keeper",
        "shot Test 1",
    ] {
        let error = Script::parse(&format!("{BASIC}{cue}")).err().expect(cue);
        assert!(error.to_string().contains("line "), "{cue}: {error}");
    }
    assert!(capacity::source_size(usize::MAX).is_err());
    assert!(Script::parse(&format!("{BASIC}let x = 1{}", "+1".repeat(2048))).is_ok());
}

#[test]
fn report_faults_with_shot_frame_and_source_context() {
    check_text(&BASIC.replace("0,2,5", "0,6,0")).unwrap();
    for (cue, expected) in [
        ("at 5 break 0 0 0 Log", "line 6: expected Log"),
        ("at 5 use 0 0 0", "line 6: use needs"),
        ("at 5 place 0 2 5 Stone", "camera obstructed"),
        ("at 5 camera 3,1,2|3,1,2|40", "camera direction"),
        ("at 5 camera 3,1,2|3,1,1|0", "field of view"),
        ("at 5 camera 65,1,0|0,1,0|45", "outside loaded world"),
        (
            "clock 50 / (frame - 5) + 100",
            "line 6: non-finite expression",
        ),
        ("daylight 1\nat 5 daylight 2", "daylight must be"),
        (
            "player Tim coast\npose Tim 0,0,0 | 0,0\nat 5 sleep Tim 0 0 0 1 0 0",
            "invalid bed",
        ),
    ] {
        let err = check_text(&format!("{BASIC}{cue}"))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("Test frame 5 (output 5)") && err.contains(expected),
            "{cue}: {err}"
        );
    }
    let source = BASIC
        .replace("film 1", "film 1\nshutter 2 1")
        .replace("camera 0,2,5", "place 1 2 5 Log\ncamera t,2,5");
    assert!(
        check_text(&source)
            .unwrap_err()
            .to_string()
            .contains("frame 0 (output 0): camera obstructed")
    );
}

#[test]
fn selection_is_in_output_order_and_never_clamps_mistakes() -> Result<()> {
    let script = Script::parse(HERO)?;
    let parse =
        |s: &str| Selection::parse(&s.split_whitespace().map(OsString::from).collect::<Vec<_>>());
    for args in [
        "--webm --webm",
        "--webm --mp4",
        "--mp4 --webm",
        "--webm --range 0 9",
        "--step 1 --webm",
        "--mp4 --mp4",
        "--mp4 --range 0 9",
        "--mp4 --step 2",
        "--step 0",
        "--range 25 0",
        "--range 0 720",
        "--preview --preview",
        "--range 3",
        "--step 1 --step 2",
        "--other",
    ] {
        assert!(
            parse(args).and_then(|s| s.frames(&script)).is_err(),
            "{args}"
        );
    }
    let s = parse("--step 3 --preview --range 702 710")?;
    assert_eq!(s.size(&script), [640, 360]);
    let selected = s.frames(&script)?;
    assert_eq!(
        (0..720).filter(|&n| selected(n)).collect::<Vec<_>>(),
        [702, 705, 708]
    );
    Ok(())
}

#[test]
fn movie_selection_keeps_existing_png_and_mp4_manifests_readable() -> Result<()> {
    let mut script = Script::parse(HERO)?;
    script.size = [1023, 576];
    let legacy: Selection =
        serde_json::from_str(r#"{"preview":false,"range":null,"stride":null}"#)?;
    assert_eq!(legacy.movie(), None);
    assert!(legacy.frames(&script)?(0));
    let mut conflict = legacy;
    conflict.mp4 = true;
    conflict.webm = true;
    assert!(conflict.frames(&script).is_err());

    for (flag, format) in [
        ("--webm", movie::Format::WebM),
        ("--mp4", movie::Format::Mp4),
    ] {
        let mut selection = Selection::parse(&[flag.into()])?;
        assert_eq!(selection.movie(), Some(format));
        // Only the output size matters. A downscaled preview can be even.
        assert!(selection.frames(&script).is_err());
        selection.preview = true;
        assert_eq!(selection.size(&script), [640, 360]);
        assert!(selection.frames(&script)?(719));
        let json = serde_json::to_value(selection)?;
        assert_eq!(json.get("webm").is_some(), flag == "--webm");
        assert_eq!(
            serde_json::from_value::<Selection>(json)?.movie(),
            Some(format)
        );
    }
    Ok(())
}

#[test]
#[ignore = "exercises the optional FFmpeg process when installed"]
fn failed_or_cancelled_encoding_preserves_the_source_sequence() -> Result<()> {
    let script = Script::parse(BASIC)?;
    let folder = tempfile::tempdir()?;
    let dir = folder.path().join("test 100% %04d");
    fs::create_dir(&dir)?;
    let png = dir.join("0000.png");
    fs::write(&png, b"invalid frame")?;
    for format in [movie::Format::WebM, movie::Format::Mp4] {
        // The existing Studio GPU checks also run on systems without FFmpeg.
        let Ok(encoder) = movie::Encoder::find(format) else {
            continue;
        };
        let cancelled = encoder
            .encode(&dir, &script, |n, total| {
                assert_eq!((n, total), (script.length, script.length));
                bail!("cancelled")
            })
            .unwrap_err();
        assert_eq!(cancelled.to_string(), "cancelled");
        let failure = encoder.encode(&dir, &script, |_, _| Ok(())).unwrap_err();
        assert!(failure.to_string().contains(format.name()), "{failure:#}");
        assert_eq!(fs::read(&png)?, b"invalid frame");
        assert_eq!(dir.read_dir()?.count(), 1);
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn reshoot_after_a_texture_change_and_seek_past_debris() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let source = "film 1
size 323 185
shutter 3 0.55
shot Proof 8
world 73 8 95 8 1
stage meadow 12 12
place 0 0 0 Log
at 3 break 0 0 0 Log
at 4 expect 0 0 0 Air
player Lee coast
pose Lee 1.25, 0, 0.2 | -1,0
at 8 pose Lee linear 0.95, 0, 0.35 | -1,-0.25
at 2 swing Lee
camera -0.2, 1.6, 2.8 | 0, 0.5, 0 | 45
at 8 camera smooth 0.4, 1.4, 2.8 | 0, 0.5, 0 | 43
";
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let pixels = Art::default();
    let take = |source: &str, pixels: &Art, name: &str, range| -> Result<PathBuf> {
        let path = root.join(name);
        record(
            state.clone(),
            pixels,
            source,
            &Script::parse(source)?,
            Selection {
                range,
                ..Default::default()
            },
            &path,
            |_, _| Ok(()),
        )?;
        Ok(path)
    };
    let first = take(source, &pixels, "first", None)?;
    assert!(take(source, &pixels, "first", None).is_err());
    let again = take(source, &pixels, "again", None)?;
    manifest::compare(&first, &again, false)?;
    let seek = take(source, &pixels, "seek", Some((5, 5)))?;
    manifest::compare(&first, &seek, false)?;
    assert_eq!(
        fs::read(first.join("0005.png"))?,
        fs::read(seek.join("0005.png"))?
    );
    let drift = take(
        &source.replace("0.4, 1.4", "0.5, 1.4"),
        &pixels,
        "drift",
        Some((5, 5)),
    )?;
    assert!(manifest::compare(&first, &drift, true).is_err());

    // Modify only the three Log tiles. Preserve grain and alpha, then go
    // through exactly the same atlas loader as --pack.
    let mut wood = pixels.terrain.clone();
    for face in 0..3 {
        let tile = terrain::source_tile(Block::Log, face);
        for i in 0..256 {
            let px = &mut wood[(tile % 16 * 16 + i % 16, tile / 16 * 16 + i / 16)];
            let value = px[0];
            px.0 = [
                value / 2,
                value.saturating_add(34),
                value.saturating_add(38),
                px[3],
            ];
        }
    }
    let pack = root.join("wood.png");
    wood.save(&pack)?;
    let loaded = textures::load_png(&pack)?;
    if let Some(dir) = std::env::var_os("RUSTCRAFT_SCRIPT_SCREENSHOTS") {
        let mut file = fs::File::create_new(PathBuf::from(dir).join("wood.png"))?;
        loaded.write_to(&mut file, image::ImageFormat::Png)?;
    }
    let art = take(
        source,
        &Art::with_terrain(Look::Classic, loaded),
        "art",
        None,
    )?;
    manifest::compare(&first, &art, true)?;
    assert!(manifest::compare(&first, &art, false).is_err());
    let a = image::open(first.join("0000.png"))?.into_rgba8();
    let b = image::open(art.join("0000.png"))?.into_rgba8();
    assert_eq!(a.dimensions(), (323, 185));
    assert_eq!(a[(0, 0)], b[(0, 0)]);
    assert_ne!(a[(161, 92)], b[(161, 92)]);

    fs::copy(first.join("0001.png"), art.join("0000.png"))?;
    assert!(manifest::compare(&first, &art, true).is_err());
    let path = again.join("film.json");
    let original = fs::read(&path)?;
    let mut legacy: serde_json::Value = serde_json::from_slice(&original)?;
    assert_eq!(legacy["platform"]["os"], std::env::consts::OS);
    assert_eq!(legacy["platform"]["arch"], std::env::consts::ARCH);
    assert_eq!(
        legacy["platform"]["driver"],
        state.adapter.get_info().driver
    );
    legacy.as_object_mut().unwrap().remove("platform");
    fs::write(&path, serde_json::to_vec(&legacy)?)?;
    manifest::compare(&first, &again, false)?;
    let mut incomplete: serde_json::Value = serde_json::from_slice(&original)?;
    incomplete["frames"].as_array_mut().unwrap().pop();
    fs::write(&path, serde_json::to_vec(&incomplete)?)?;
    assert!(manifest::compare(&first, &again, false).is_err());
    fs::write(path, original)?;
    fs::write(again.join("source.shot"), "film 1")?;
    assert!(manifest::compare(&first, &again, false).is_err());
    Ok(())
}

#[test]
fn stage_cast_and_script_scale_independently_of_server_limits() -> Result<()> {
    let mut text = format!("//{}\n{BASIC}", "x".repeat(600_000));
    for n in 0..160 {
        text += &format!("let v{n} = {n}\n");
    }
    text += "clock v159\n";
    text += &"stage tree -3 0 4\n".repeat(65);
    text += &"fill -12 -2 -12 12 8 12 Air\n".repeat(300);
    for n in 0..64 {
        text += &format!("player p{n} coast\npose p{n} 0,0,-3|0,0\n");
    }
    for n in 0..1024 {
        text += &format!("mob m{n} Cow\npose m{n} 0,0,2\n");
    }
    text += "at 1 show p63 off\nat 1 show m1023 off\n";
    for n in 0..128 {
        text += &format!("shot s{n} 300\nworld 1 8 95 8 1\ncamera 0,2,5|0,1,0|48\n");
    }
    let film = Script::parse(&text)?;
    assert_eq!(film.shots.len(), 129);
    assert!(film.length > 36000);
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    for n in 0..2 {
        let frame = step(&film, shot, &mut scene, n)?;
        assert_eq!(frame.cameras[0].clock, 159);
        assert_eq!(scene.peers.len(), 64 - n as usize);
        assert_eq!(scene.entities.len(), 1024 - n as usize);
        assert_eq!(scene.skins.len(), 1);
        assert_eq!(scene.layers, vec![2; scene.peers.len()]);
    }
    assert!(Script::parse(&format!("{text}shot s127 1")).is_err());
    Ok(())
}

#[test]
fn sparse_output_numbers_match_a_scan_across_every_rotation() -> Result<()> {
    let mut film = Script::parse(&format!(
        "{BASIC}shot Two 5\nworld 1 8 95 8 1\ncamera 0,2,5|0,1,0|48"
    ))?;
    for rotation in 0..film.length {
        film.start = rotation;
        for first in 0..film.length {
            for last in first..film.length {
                for stride in [1, 3, 9, u32::MAX] {
                    let selection = Selection {
                        range: Some((first, last)),
                        stride: Some(stride),
                        ..Default::default()
                    };
                    let selected = selection.frames(&film)?;
                    let numbers = (0..film.length)
                        .filter(|&n| selected(n))
                        .collect::<Vec<_>>();
                    assert_eq!(numbers.len(), selection.count(&film) as usize);
                    for (i, &n) in numbers.iter().enumerate() {
                        let (shot, f) = film.locate(n);
                        assert_eq!(n, film.number(&film.shots[shot], f));
                        assert_eq!(i as u32, selection.ordinal(n));
                    }
                    for shot in &film.shots {
                        assert_eq!(
                            selection.last(&film, shot),
                            (0..shot.length).rfind(|&f| selected(film.number(shot, f)))
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn max_timeline_is_checked_and_cancellation_interrupts_large_edits() -> Result<()> {
    let huge = BASIC.replace("shot Test 12", "start 4294967294\nshot Test 4294967295");
    let film = Script::parse(&format!(
        "{huge}build cottage 4294967295\nat 4294967294 camera 0,3,5|0,1,0|48\n"
    ))?;
    let shot = &film.shots[0];
    assert_eq!(film.locate(0), (0, u32::MAX - 1));
    assert_eq!(film.locate(1), (0, 0));
    assert_eq!(film.number(shot, 0), 1);
    assert_eq!(Selection::default().count(&film), u32::MAX);
    assert!(Script::parse(&format!("{huge}shot Overflow 1")).is_err());
    let film = Script::parse(&format!("{BASIC}fill -12 -2 -12 12 8 12 Air"))?;
    let shot = &film.shots[0];
    let mut checks = 0;
    let cancelled = Scene::load(shot, &mut || {
        checks += 1;
        // 25 columns followed by one stage instruction and its rows.
        ensure!(checks < 30, "stopped during meadow construction");
        Ok(())
    });
    assert!(
        cancelled
            .err()
            .unwrap()
            .to_string()
            .contains("stopped during meadow construction")
    );
    let mut scene = Scene::new(shot)?;
    let mut calls = 0;
    let err = advance(&film, shot, &mut scene, 0, &mut || {
        calls += 1;
        ensure!(calls < 4, "test interruption");
        Ok(())
    })
    .err()
    .unwrap();
    assert!(err.to_string().contains("test interruption"));
    check(&film, |_, _| Ok(()))?;
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn actors_outside_live_packet_slots_reach_the_image() -> Result<()> {
    let mut source = BASIC.replace("film 1", "film 1\nsize 320 180");
    for n in 0..32 {
        source += &format!("player p{n} keeper\npose p{n} -15,0,12|0,0\n");
    }
    for n in 0..512 {
        source += &format!("mob m{n} Cow\npose m{n} 15,0,12\n");
    }
    source += "player last grove\npose last -1,0,0|pi,0\nmob final Sheep\npose final 1,0,0\nshow last off\nshow final off\nat 1 show last on\nat 2 show final on\n";
    let film = Script::parse(&source)?;
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut reader = worker::Reader::new(state, film.size, &Art::default())?;
    let mut read = |n| {
        reader
            .seek_checked(&film, n, &mut || Ok(()))
            .map(|s| s.image)
    };
    let empty = read(0)?;
    let player = read(1)?;
    let both = read(2)?;
    let changes = |a: &image::RgbaImage, b: &image::RgbaImage, start| {
        (start..start + 160)
            .flat_map(|x| (0..180).map(move |y| (x, y)))
            .filter(|p| a[*p] != b[*p])
            .count()
    };
    assert!(changes(&empty, &player, 0) > 500);
    assert!(changes(&player, &both, 160) > 500);
    assert_eq!(both, read(2)?);
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn long_exposures_match_the_same_view_at_both_accumulator_widths() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let capture = |samples| -> Result<_> {
        let source = BASIC.replace(
            "film 1",
            &format!("film 1\nsize 96 64\nshutter {samples} 0"),
        );
        let film = Script::parse(&source)?;
        let mut reader = worker::Reader::new(state.clone(), film.size, &Art::default())?;
        Ok(reader.seek_checked(&film, 0, &mut || Ok(()))?.image)
    };
    let one = capture(1)?;
    assert_eq!(one, capture(64)?);
    assert_eq!(one, capture(65)?);
    assert_eq!(one, capture(129)?);
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn staged_breaks_keep_the_first_visible_burst_and_seek_reproduces_it() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let view = |first| -> Result<_> {
        let mut source = BASIC
            .replace("film 1", "film 1\nsize 320 180")
            .replace("meadow 6 6", "meadow 12 12");
        for x in [0, 7, 8, 9, 10, 11, 12].into_iter().skip(first) {
            source += &format!("place {x} 0 0 Stone\nbreak {x} 0 0 Stone\n");
        }
        let film = Script::parse(&source)?;
        let mut reader = worker::Reader::new(state.clone(), film.size, &Art::default())?;
        let mut seek = |n| {
            reader
                .seek_checked(&film, n, &mut || Ok(()))
                .map(|s| s.image)
        };
        let sparse = seek(3)?;
        for n in 0..3 {
            seek(n)?;
        }
        assert_eq!(sparse, seek(3)?);
        Ok(sparse)
    };
    let visible = view(0)?;
    let offscreen = view(1)?;
    assert!(
        visible
            .pixels()
            .zip(offscreen.pixels())
            .filter(|(a, b)| a != b)
            .count()
            > 100
    );
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn filmed_smoke_moves_above_the_fire_and_replays_on_seek() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    // Crop out the animated flames and sky. The view sees only a
    // stationary wall, through smoke that rises across the frame.
    let film = Script::parse(
        "film 1\nfps 20\nsize 320 180\nshot Smoke 8\nworld 73 8 95 8 1\n\
         stage meadow 8 8\nfill -5 0 -3 5 6 5 Air\nfill -5 0 -3 5 6 -3 Stone\n\
         place 0 0 0 Campfire\ncamera 0.5,2.5,4 | 0.5,2.5,0.5 | 24\n",
    )?;
    let mut reader = worker::Reader::new(state, film.size, &Art::default())?;
    let mut seek = |n| {
        reader
            .seek_checked(&film, n, &mut || Ok(()))
            .map(|s| s.image)
    };
    let later = seek(4)?;
    let first = seek(0)?;
    assert!(
        first
            .pixels()
            .zip(later.pixels())
            .filter(|(a, b)| a != b)
            .count()
            > 100
    );
    for n in 1..4 {
        seek(n)?;
    }
    assert_eq!(later, seek(4)?);
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn cage_creature_paint_is_independent_of_terrain_masks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let film = Script::parse(
        "film 1\nsize 320 180\nshot Cage 1\nworld 73 8 95 8 1\n\
         stage meadow 12 12\nfill -5 0 -5 5 3 5 Air\nplace 0 0 0 PigSpawner\n\
         camera 0,0.4,5 | 0,0.4,0 | 16\n",
    )?;
    let view = |level| -> Result<_> {
        let mut art = Art::with_terrain(Look::Classic, crate::textures::repainted());
        // Joint indices 0 and 1 must never select the air or concrete masks.
        for x in 16..48 {
            for y in 0..16 {
                if x % 16 != 0 || y != 0 {
                    art.terrain[(x, y)] = image::Rgba([level, level, level, 255]);
                }
            }
        }
        let mut reader = worker::Reader::new(state.clone(), film.size, &art)?;
        Ok(reader.seek_checked(&film, 0, &mut || Ok(()))?.image)
    };
    let dark = view(0)?;
    let bright = view(255)?;
    assert_eq!(
        dark.pixels()
            .zip(bright.pixels())
            .filter(|(a, b)| a != b)
            .count(),
        0
    );
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn studio_does_not_lose_a_cage_to_nearer_models_outside_the_view() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let view = |cage| -> Result<_> {
        // 32 closer cages lie outside the narrow view of the central one.
        let source = format!(
            "film 1\nsize 320 180\nshot Hatch 1\nworld 73 8 95 8 1\n\
            stage meadow 12 12\nfill -6 0 -6 6 3 6 Air\n\
            fill -3 0 3 -2 3 4 PigSpawner\nfill 2 0 3 3 3 4 PigSpawner\n\
            place 0 0 0 {cage}\ncamera 0,1.2,6 | 0,0.5,0 | 19\n"
        );
        let film = Script::parse(&source)?;
        let mut reader = worker::Reader::new(state.clone(), film.size, &Art::default())?;
        Ok(reader.seek_checked(&film, 0, &mut || Ok(()))?.image)
    };
    let tuned = view("PigSpawner")?;
    let empty = view("EmptySpawner")?;
    assert!(
        tuned
            .pixels()
            .zip(empty.pixels())
            .filter(|(a, b)| a != b)
            .count()
            > 100
    );
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn seeking_past_a_hidden_fish_matches_playback_when_it_returns() -> Result<()> {
    let mut source = String::from(
        "film 1
size 320 180
shot Reef 4
world 73 8 95 8 1
stage meadow 6 6
camera 1.3,1,0 | 0,1,0 | 28
mob red TropicalFish pattern Blockfish base 14 accent 14
pose red 0,0.8,0
at 1 show red off
at 2 show red on
",
    );
    // IDs 1 and 21 have the same swimming phase. Their surfaces coincide,
    // so a change in draw order would change the visible color.
    for n in 2..=20 {
        source += &format!("mob gap{n} Cow\npose gap{n} 0,0,0\nshow gap{n} off\n");
    }
    source += "mob blue TropicalFish pattern Blockfish base 11 accent 11
pose blue 0,0.8,0
show blue off
at 1 show blue on
";
    let state = export::headless(&WgpuConfiguration::default())?;
    let art = Art::with_terrain(Look::Classic, textures::repainted());
    for cue in ["", "pack classic", "at 1 pack classic left 2"] {
        let film = Script::compile(&format!("{source}{cue}"), art.look, &Library::default())?;
        let mut reader = worker::Reader::new(state.clone(), film.size, &art)?;
        let mut seek = |n| reader.seek_checked(&film, n, &mut || Ok(()));
        let red = seek(0)?;
        let blue = seek(1)?;
        ensure!(red.image != blue.image, "fish colors must be visible");
        let linear = seek(2)?;
        // Seeking to an earlier output restarts the shot at frame zero.
        let direct = seek(2)?;
        assert_eq!(linear.digest, direct.digest);
        ensure!(
            linear.image == direct.image,
            "fish order changed on seek with {cue:?}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn named_terrain_keeps_cutout_depth_when_replaying_a_moving_cow() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let root = tempfile::tempdir()?;
    let skins = root.path().join("herd");
    std::fs::create_dir(&skins)?;
    let cow = textures::mob::catalog().skin("Cow").unwrap();
    image::RgbaImage::from_fn(cow.size.0, cow.size.1, |x, y| {
        if (x + y) % 2 == 0 {
            image::Rgba([18, 36, 235, 255])
        } else {
            image::Rgba([0; 4])
        }
    })
    .save(skins.join("Cow.png"))?;
    let art = Art::default()
        .with_skins(Some(skins))
        .map_err(anyhow::Error::msg)?;
    assert!(art.mob_cutouts);
    // An identical terrain PNG makes any change in the cow's color or
    // depth on either side of the wipe observable against a clean take.
    let png = root.path().join("ground.png");
    art.terrain.save(&png)?;
    let mut library = Library::default();
    library.load("ground", png)?;
    let source = "film 1
size 320 180
shot Pasture 4
world 73 8 95 8 1
stage meadow 6 6
mob Scout Cow
pose Scout -0.2,0,0
at 3 pose Scout linear 0.2,0,0
camera 2.1,1,-1.2 | 0,0.8,0 | 43
";
    let base = Script::parse(source)?;
    let take = Script::compile_with_art(
        &format!("{source}at 1 pack ground left 2\n"),
        &art,
        &library,
    )?;
    let mut plain = worker::Reader::new(state.clone(), base.size, &art)?;
    let mut wiped = worker::Reader::new(state, take.size, &art)?;
    for n in [0, 1, 2, 3, 2, 1] {
        let a = plain.seek_checked(&base, n, &mut || Ok(()))?.image;
        let b = wiped.seek_checked(&take, n, &mut || Ok(()))?.image;
        ensure!(
            a.pixels()
                .filter(|p| p[2].saturating_sub(p[0]) > 90)
                .count()
                > 500
        );
        ensure!(a == b, "terrain cue changed the cow on frame {n}");
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn pack_changes_match_two_full_renders_playback_and_backward_seeks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let base = "film 1
size 255 143
start 3
shutter 2 0.5
shot Cast 8
world 73 8 95 8 1
stage meadow 12 12
place 0 0 0 Log
at 3 break 0 0 0 Log
player Lee coast
pose Lee 1.2,0,0 | -1,0
at 8 pose Lee linear 0.7,0,0.3 | -1,-0.25
at 2 swing Lee
mob Scout Cow
pose Scout -1.4,0,0
at 8 pose Scout linear -1.1,0,0.4
camera 0,1.6,3.7 | 0,0.75,0 | 51
at 8 camera smooth 0.35,1.4,3.6 | 0,0.75,0 | 50
";
    let reset =
        "shot Reset 2\nworld 73 8 95 8 1\nstage meadow 12 12\ncamera 0,1.6,3.7 | 0,0.75,0 | 51\n";
    let current = Art::default();
    let target = Art::with_terrain(Look::Classic, crate::textures::repainted());
    let mut library = Library::default();
    let src = tempfile::tempdir()?;
    let tile = src.path().join("sunset.png");
    target.terrain.save(&tile)?;
    library.load("sunset", tile)?;
    let control = Script::parse(&format!("{base}{reset}"))?;
    let render = |art| -> Result<Vec<image::RgbaImage>> {
        let mut reader = worker::Reader::new(state.clone(), control.size, art)?;
        (0..control.length)
            .map(|n| Ok(reader.seek_checked(&control, n, &mut || Ok(()))?.image))
            .collect()
    };
    let original = render(&current)?;
    let other = render(&target)?;
    for mode in ["instant", "left 4", "right 4", "diagonal 4"] {
        let text = format!("{base}at 2 pack sunset {mode}\n{reset}");
        let film = Script::compile(&text, current.look, &library)?;
        let mut playback = worker::Reader::new(state.clone(), film.size, &current)?;
        let mut direct = worker::Reader::new(state.clone(), film.size, &current)?;
        let dir = tempfile::tempdir()?;
        record(
            state.clone(),
            &current,
            &text,
            &film,
            Selection::default(),
            dir.path(),
            |_, _| Ok(()),
        )?;
        for n in 0..film.length {
            let (shot, f) = film.locate(n);
            let png = image::open(dir.path().join(format!("{n:04}.png")))?.into_rgba8();
            let linear = playback.seek_checked(&film, n, &mut || Ok(()))?;
            let seek = direct.seek_checked(&film, film.length - 1 - n, &mut || Ok(()))?;
            ensure!(linear.image == png, "{mode} playback at {n}");
            let independent =
                image::open(dir.path().join(format!("{:04}.png", seek.number)))?.into_rgba8();
            ensure!(
                seek.image == independent,
                "{mode} direct at {}",
                seek.number
            );
            let (a, b) = (&original[n as usize], &other[n as usize]);
            ensure!(a != b, "{mode} control images identical");
            for (x, y, pixel) in png.enumerate_pixels() {
                let p = (f as f64 - 2.0) / 4.0;
                let u = (f64::from(x) + 0.5) / 255.;
                let v = (f64::from(y) + 0.5) / 143.;
                let new = shot == 0
                    && match mode {
                        "instant" => f >= 2,
                        "left 4" => 1. - u < p,
                        "right 4" => u < p,
                        _ => (u + v) / 2. < p,
                    };
                ensure!(
                    *pixel == if new { b[(x, y)] } else { a[(x, y)] },
                    "{mode}, frame {f}, pixel {x} {y}"
                );
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn moving_contact_keeps_its_depth_against_merged_terrain() -> Result<()> {
    // Lift the birds high enough to see the center of each shadow. Frame
    // zero gives us the exact unshaded colors under their full paths.
    let film = Script::parse(
        "film 1
size 640 360
fps 20
shot Crossing 62
world 16427 3805 76 -3660 3
stage meadow 10 10
fill -9 0 -9 9 5 9 Air
fill -9 -1 -9 9 -1 9 WhiteConcrete
clock 5500
daylight 1
camera 1.5,4,5 | 0,0,0 | 41
mob Wing Chicken
mob Still Chicken
show Wing off
show Still off
at 1 show Wing on
at 1 show Still on
pose Still 2,0.85,0
pose Wing -2.4,0.85,0
at 1 pose Wing -2.4,0.85,0
at 31 pose Wing linear 0.6,0.85,0
at 61 pose Wing linear -2.4,0.85,0
",
    )?;
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut reader = worker::Reader::new(state, film.size, &Art::default())?;
    let mut read = |n| {
        reader
            .seek_checked(&film, n, &mut || Ok(()))
            .map(|s| s.image)
    };
    let ground = read(0)?;
    let view = Mat4::perspective_rh(41_f32.to_radians(), 16. / 9., 0.045, 200.)
        * Mat4::look_at_rh(Vec3::new(1.5, 4., 5.), Vec3::ZERO, Vec3::Y);
    let mut sequence = Vec::new();
    for n in 1..=61_u32 {
        let image = read(n)?;
        let x = 0.6 - n.abs_diff(31) as f32 * 0.1;
        for center in [x, 2.] {
            let p = view.project_point3(Vec3::X * center);
            let u = ((1. + p.x) * 320.) as u32;
            let v = ((1. - p.y) * 180.) as u32;
            // Expected center opacity is about 20%. Allow quantization and
            // texture variation, but catch a clipped or missing contact.
            for i in u - 2..=u + 2 {
                for j in v - 2..=v + 2 {
                    let delta = ground[(i, j)][1].saturating_sub(image[(i, j)][1]);
                    assert!(delta >= 20, "frame {n} shadow at {center}: {delta}");
                }
            }
        }
        sequence.push(Sha256::digest(image.as_raw()));
    }
    for n in [35, 1, 61, 4, 32, 19] {
        assert_eq!(Sha256::digest(read(n)?.as_raw()), sequence[n as usize - 1]);
    }
    Ok(())
}

#[test]
fn passenger_examples_follow_the_hull_across_cuts_and_reverse_seeks() -> Result<()> {
    let mut film = Script::parse(include_str!(
        "../../../../../examples/shots/passengers.shot"
    ))?;
    film.shots[0].origin.z = 65536;
    assert_eq!(film.shots.len(), 3);
    for (n, shot) in film.shots.iter().enumerate() {
        let mut scene = Scene::new(shot)?;
        let mut samples = vec![];
        for f in 0..shot.length {
            scene.advance(&film, shot, f, &mut || Ok(()))?;
            let hull = &scene.entities[0];
            let Body::Vehicle(kind, yaw) = hull.body else {
                panic!("missing hull")
            };
            let view = rustcraft_voxel::vehicles::VehicleView {
                id: hull.id,
                at: hull.at,
                kind,
                yaw,
            };
            let player = scene.viewer.as_ref().unwrap_or_else(|| &scene.peers[0]);
            if n == 2 {
                assert_eq!(player.armor, [306, 307, 308, 309]);
            }
            let seated = n != 2 || (12..78).contains(&f);
            assert_eq!(shot.cast[1].ride(f).is_some(), seated);
            if seated {
                assert!(Vec3::from(view.seat(0).unwrap()).distance(player.feet.into()) < 0.0002);
            }
            if n < 2 {
                assert!(
                    Vec3::from(view.seat(1).unwrap()).distance(scene.entities[1].at.into())
                        < 0.0002
                );
                assert_eq!(player.held.map(|s| s.id), Some(280));
            }
            samples.push(shot.actor_pose(
                1,
                f,
                &[f as f32, f as f32 / shot.length as f32, 0., 0., 0.],
            )?);
        }
        for f in (0..shot.length).rev() {
            assert_eq!(
                samples[f as usize],
                shot.actor_pose(1, f, &[f as f32, f as f32 / shot.length as f32, 0., 0., 0.])?
            );
        }
    }
    Ok(())
}

#[test]
fn passenger_presets_and_vehicle_variants_build_real_scripts() -> Result<()> {
    use rustcraft_voxel::vehicles::VehicleView;
    for id in (621..=641).chain([333, 328, 342, 343, 407, 408]) {
        let kind = VehicleKind::from_item(id).unwrap();
        let mut source = seats::base(kind, false);
        for i in 0..kind.seat_count() {
            source.push_str(&seats::actor(1, i));
        }
        Script::parse(&source)?;
        for seat in 0..2 {
            for (choice, label) in seats::choices().enumerate().skip(1) {
                let mut riders = [0; 2];
                riders[seat] = choice;
                let valid = seats::valid(kind, riders);
                let script = seats::base(kind, true) + &seats::actor(choice, seat);
                let film = Script::parse(&script);
                let display = matches!(label, "Mannequin" | "Armor Stand");
                if seat >= kind.seat_count() || display || (kind.boat() && !valid) {
                    assert!(!valid && film.is_err(), "{label} in {id}, seat {seat}");
                    continue;
                }
                assert!(valid);
                let film = film.with_context(|| format!("{label} in {id}, seat {seat}"))?;
                let shot = &film.shots[0];
                for frame in [0, 99, 36, 0] {
                    assert_eq!(shot.cast[1].ride(frame), Some((0, seat)));
                }
                let mut life = crate::avatars::Cast::default();
                let mut peers = Vec::new();
                seats::stage(
                    &mut life.entities,
                    &mut peers,
                    kind,
                    super::super::Controls {
                        riders,
                        rowing: true,
                        ..Default::default()
                    },
                );
                let hull = &life.entities[0];
                let view = VehicleView {
                    id: hull.id,
                    at: hull.at,
                    kind,
                    yaw: 0.,
                };
                assert_eq!(life.entities.len() + peers.len(), 2);
                let feet = peers
                    .first()
                    .map(|p| p.feet)
                    .unwrap_or_else(|| life.entities[1].at);
                assert_eq!(Some(feet), view.seat(seat));
                assert_eq!(
                    hull.ride().seats,
                    if seat == 0 {
                        rustcraft_voxel::vehicles::Seats::FRONT
                    } else {
                        rustcraft_voxel::vehicles::Seats::REAR
                    }
                );
                assert_eq!(
                    hull.ride().paddles() == rustcraft_voxel::vehicles::Paddles::Forward,
                    kind.boat() && seat == 0
                );
            }
        }
    }
    Ok(())
}

#[test]
fn passenger_conflicts_identify_the_shot_frame_and_line() {
    for (cue, reason) in [
        ("wear A 280", "is not armor"),
        ("wear A 306 306", "same armor slot"),
        ("gaze A 0,0", "needs a seated player"),
        ("board A hull 0\nat 1 show A off", "hide seated actor"),
        ("board A hull 2", "cannot use seat"),
        ("board A hull 0\nat 1 board A hull 1", "already seated"),
        ("board A hull 0\nboard B hull 0", "occupied"),
        (
            "board A hull 1\nat 1 recast hull vehicle 621",
            "cannot use seat",
        ),
        ("board A hull 0\nat 2 pose A 0,0,0 | 0,0", "attached"),
        (
            "board A hull 0\nat 12 pose A linear 4,0,0 | 0,0",
            "attached",
        ),
        ("board A hull 0\nat 2 leave A", "pose at the exit"),
        ("board A hull 0\nat 2 show hull off", "hide occupied"),
        ("board A cargo 0", "cannot use seat"),
        ("board stone hull 0", "cannot ride"),
        ("board X hull 0", "X"),
    ] {
        let text = format!(
            "{BASIC}vehicle hull 333\npose hull 0,0,0 | 0,0\nvehicle cargo 342\npose cargo 2,0,0 | 0,0\nplayer A coast\nplayer B keeper\ndrop stone 280\n{cue}"
        );
        let error = format!(
            "{:#}",
            Script::parse(&text).err().expect("must reject conflict")
        );
        if cue == "board A hull 2" {
            assert!(
                error.contains(&format!("line {} ", text.lines().count())),
                "{error}"
            );
        }
        assert!(
            ["Test", "frame", "line", reason]
                .iter()
                .all(|s| error.contains(s)),
            "{cue}: {error}"
        );
    }
}

#[test]
fn passenger_bindings_distinguish_overlapping_hulls_and_unseated_roles() -> Result<()> {
    let film = Script::parse(&format!(
        "{BASIC}vehicle first 328
pose first 0,0,0 | 0,0
player A keeper
vehicle second 328
pose second 0,0,0 | 1,0
mob hen Chicken
player B coast
pose B 0,0.45,0 | 0,0
board A second 0
board hen first 0"
    ))?;
    let shot = &film.shots[0];
    let mut scene = Scene::new(shot)?;
    scene.advance(&film, shot, 0, &mut || Ok(()))?;
    assert_eq!(scene.peers[0].feet, scene.peers[1].feet);
    assert_eq!(scene.seats.players.get(&0), Some(&(2, 0)));
    assert!(!scene.seats.players.contains_key(&1));
    assert_eq!(scene.seats.mobs.get(&3), Some(&(1, 0)));
    let invalid = format!(
        "{BASIC}vehicle boat 333
pose boat 0,0,0 | 0,0
player A keeper
board A boat 0
at 1 crouch A on
at 1 show A on
at 1 hold A 280"
    );
    let line = invalid.lines().count() - 2;
    let error = format!(
        "{:#}",
        Script::parse(&invalid).err().expect("conflicting crouch")
    );
    assert!(error.contains(&format!("line {line} frame 1")), "{error}");
    Ok(())
}
