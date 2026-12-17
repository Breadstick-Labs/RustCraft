use super::*;
use std::ffi::OsString;

const BASIC: &str =
    "film 1\nshot Test 12\nworld 73 8 95 8 1\nstage meadow 6 6\ncamera 0,2,5 | 0,1,0 | 48\n";

fn check_text(source: &str) -> Result<()> {
    check(&Script::parse(source)?, |_, _| Ok(()))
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
        let cast = &first.life.entities;
        assert_eq!(cast.last().unwrap().id, 2);
        assert_eq!(first.encounter.eyes.len(), usize::from(n == 11));
        if n == 3 || n == 11 {
            assert_eq!(cast.len(), 1);
            continue;
        }
        let pip = &cast[0];
        assert_eq!(pip.id, 1);
        assert_eq!(
            pip.fleece,
            match n {
                6 => 30,
                7 => 3,
                _ => 0,
            }
        );
        match (n, pip.body) {
            (0 | 4, Body::Thrown { velocity, .. }) => assert_eq!(velocity, [1., 0., 0.]),
            (1 | 2, Body::Thrown { velocity, .. }) => assert_eq!(velocity, [0., 0., 0.5]),
            (5, Body::Young(_))
            | (6 | 7, Body::Creature(_))
            | (8, Body::ChargedCreeper)
            | (9, Body::SaddledPig)
            | (10, Body::Drop(_)) => (),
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
        assert!(scene.life.entities.is_empty());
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
    assert!(Script::parse(&"z".repeat(script::MAX_SOURCE + 1)).is_err());
    assert!(Script::parse(&format!("{BASIC}let x = 1{}", "+1".repeat(65))).is_err());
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
        &Art {
            look: Look::Classic,
            terrain: loaded,
        },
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
    let mut incomplete: Manifest = serde_json::from_slice(&original)?;
    incomplete.frames.pop();
    fs::write(&path, serde_json::to_vec(&incomplete)?)?;
    assert!(manifest::compare(&first, &again, false).is_err());
    fs::write(path, original)?;
    fs::write(again.join("source.shot"), "film 1")?;
    assert!(manifest::compare(&first, &again, false).is_err());
    Ok(())
}
