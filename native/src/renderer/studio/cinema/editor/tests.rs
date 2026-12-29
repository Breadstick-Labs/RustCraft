use super::*;

#[test]
#[ignore = "needs a WGPU adapter"]
fn rehearse_edit_and_seek_in_the_studio_window() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let art = Art::default();
    let mut catalog = ui::Studio::new(&ctx, state.clone(), &art, None);
    let mut editor = Editor::new();
    let draw = |e: &mut Editor, size| -> Result<image::RgbaImage> {
        export::Readback::new(&state, size).paint(&ctx, &state, |ctx| {
            e.show(ctx, &state, &art, None, None);
        })
    };
    let wait = |e: &mut Editor| -> Result<()> {
        e.advance(&ctx);
        let until = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            e.poll(&ctx);
            if let Err(err) = &e.note {
                bail!("{err}");
            }
            if !e.playback.as_ref().unwrap().busy {
                break;
            }
            ensure!(std::time::Instant::now() < until, "preview timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    };
    let screen = |img: image::RgbaImage, name: &str| -> Result<()> {
        if let Some(path) = std::env::var_os("RUSTCRAFT_SCRIPT_SCREENSHOTS") {
            let mut file = fs::File::create_new(PathBuf::from(path).join(name))?;
            img.write_to(&mut file, image::ImageFormat::Png)?;
        }
        Ok(())
    };
    let size = [1280, 800];
    screen(
        export::Readback::new(&state, size).paint(&ctx, &state, |ctx| catalog.show(ctx))?,
        "items.png",
    )?;
    draw(&mut editor, size)?;
    wait(&mut editor)?;
    editor.number = 33;
    wait(&mut editor)?;
    draw(&mut editor, size)?;
    screen(draw(&mut editor, size)?, "workshop.png")?;
    ctx.style_mut(|style| style.animation_time = 0.);
    editor.open_changes()?;
    draw(&mut editor, [900, 630])?;
    screen(draw(&mut editor, [900, 630])?, "pack-changes.png")?;
    editor.changes = None;
    let mut swipe = Editor::new();
    swipe
        .doc
        .text
        .push_str("\nat 33 pack classic diagonal 30\n");
    swipe.number = 33;
    swipe.open_changes()?;
    draw(&mut swipe, [900, 630])?;
    screen(draw(&mut swipe, [900, 630])?, "pack-duration.png")?;
    // On Homecoming the expensive uncached frames made the toolbar alternate
    // between its disabled and active colors several times a second.
    let mut home = Editor::new();
    home.doc.text = DOORWAY.into();
    home.saved.clone_from(&home.doc.text);
    home.compile(&ctx, &state, &art);
    wait(&mut home)?;
    home.playing = true;
    let toolbar = |e: &mut Editor| -> Result<image::RgbaImage> {
        export::Readback::new(&state, [1280, 72]).paint(&ctx, &state, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                e.toolbar(ui, None, false);
            });
        })
    };
    toolbar(&mut home)?;
    let idle = toolbar(&mut home)?;
    home.number = 1;
    home.request(Request::Frame(1));
    assert!(home.playback.as_ref().unwrap().busy);
    assert!(
        idle == toolbar(&mut home)?,
        "toolbar changed while waiting for a frame"
    );
    home.request(Request::Check);
    assert!(!home.playing && home.working());
    assert!(home.playback.as_ref().unwrap().after_frame.is_some());
    wait(&mut home)?;
    assert_eq!(home.note.as_deref().unwrap(), "Checked 120 frames");
    assert!(!home.working());
    // Cancelling a queued job must not discard the editor or poison the
    // preview worker's cancellation flag for subsequent playback.
    home.number = 11;
    home.request(Request::Frame(11));
    home.request(Request::Prepare);
    home.playback.as_mut().unwrap().cancel_job();
    wait(&mut home)?;
    let preview = home.playback.as_ref().unwrap();
    assert!(!preview.prepared && !home.working());
    assert_eq!(preview.shown.as_ref().unwrap().0, 11);
    let temp = tempfile::tempdir()?;
    let export = Selection {
        preview: true,
        range: Some((2, 2)),
        ..Default::default()
    };
    home.number = 2;
    home.request(Request::Frame(2));
    home.request(Request::Export(export, temp.path().to_owned()));
    wait(&mut home)?;
    assert!(temp.path().join("0002.png").is_file());
    home.number = 3;
    home.request(Request::Frame(3));
    home.request(Request::Prepare);
    wait(&mut home)?;
    assert!(home.playback.as_ref().unwrap().prepared);
    let digest = editor
        .playback
        .as_ref()
        .unwrap()
        .shown
        .as_ref()
        .unwrap()
        .3
        .clone();
    editor.request(Request::Prepare);
    wait(&mut editor)?;
    assert!(editor.playback.as_ref().unwrap().prepared);
    editor.number = 18;
    wait(&mut editor)?;
    editor.number = 33;
    wait(&mut editor)?;
    assert_eq!(
        editor.playback.as_ref().unwrap().shown.as_ref().unwrap().3,
        digest
    );
    // Check the real keyboard path and the transition from the final
    // frame to frame zero in the cached player.
    editor.number = 89;
    wait(&mut editor)?;
    let press = |e: &mut Editor, key: Key| {
        let raw = egui::RawInput {
            events: [true, false]
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .to_vec(),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            e.show(ctx, &state, &art, None, None);
        });
    };
    press(&mut editor, Key::Space);
    assert!(editor.playing);
    assert_eq!(editor.number, 0);
    wait(&mut editor)?;
    press(&mut editor, Key::Space);
    assert!(!editor.playing);
    press(&mut editor, Key::ArrowRight);
    wait(&mut editor)?;
    assert_eq!(editor.number, 1);
    press(&mut editor, Key::ArrowLeft);
    wait(&mut editor)?;
    assert_eq!(editor.number, 0);
    editor.doc.text.push_str("\nat 45 broken\n");
    editor.reload();
    draw(&mut editor, size)?;
    assert!(editor.playback.is_none());
    assert!(editor.note.as_ref().unwrap_err().contains("broken"));
    editor.doc.text = editor.saved.clone();
    editor.open_example("Before Nightfall", HERO.into());
    assert!(!editor.help);
    editor.number = 124;
    draw(&mut editor, size)?;
    wait(&mut editor)?;
    screen(draw(&mut editor, size)?, "nightfall.png")?;
    let compact = draw(&mut editor, [896, 630])?;
    let settled = draw(&mut editor, [896, 630])?;
    // The second toolbar row should appear on the resize frame itself.
    assert!(
        compact
            .rows()
            .zip(settled.rows())
            .take(78)
            .all(|(a, b)| a.eq(b)),
        "the wrapped toolbar was clipped during resize"
    );
    screen(compact, "small.png")?;
    Ok(())
}

#[test]
fn save_as_and_switching_examples_protect_the_working_copy() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("my film.shot");
    let mut editor = Editor::new();
    editor.doc.text.push_str("\n// Direction notes.\n");
    editor.open_example("New", STARTER.into());
    assert!(editor.replace.is_some());
    assert_ne!(editor.doc.text, editor.saved);
    editor.replace = None;
    assert!(editor.save(&temp.path().join("my film.png")).is_err());
    editor.save(&path)?;
    assert_eq!(editor.saved, Script::read(&path)?);
    let mut reopened = Editor::new();
    reopened.open(&path);
    assert_eq!(reopened.saved, editor.saved);
    assert_eq!(reopened.doc.title, "my film.shot");
    assert!(reopened.replace.is_none());
    Ok(())
}

#[test]
fn export_suggests_the_script_title_with_a_movie_extension() {
    let mut editor = Editor::new();
    editor.open_example("Gallery", GALLERY.into());
    assert_eq!(editor.movie_name(movie::Format::WebM), "Gallery.webm");
    editor.doc.title = "Gallery 1.5 · 100%.SHOT".into();
    assert_eq!(
        editor.movie_name(movie::Format::Mp4),
        "Gallery 1.5 · 100%.mp4"
    );
}

#[test]
#[ignore = "needs WGPU and the optional local FFmpeg"]
fn movie_progress_and_cancel_leave_playback_ready_to_retry() -> Result<()> {
    if movie::Encoder::find(movie::Format::WebM).is_err() {
        return Ok(());
    }
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let art = Art::with_terrain(Look::Classic, crate::textures::repainted());
    let _studio = ui::Studio::new(&ctx, state.clone(), &art, None);
    let mut editor = Editor::new();
    editor.compile(&ctx, &state, &art);
    let temp = tempfile::tempdir()?;
    let movie = temp.path().join("My 100% movie.webm");
    let draw = |e: &mut Editor, size| -> Result<image::RgbaImage> {
        export::Readback::new(&state, size).paint(&ctx, &state, |ctx| {
            e.show(ctx, &state, &art, None, None);
        })
    };
    for cancel in [true, false] {
        editor.number += 1;
        editor.playing = true;
        editor.request(Request::Frame(editor.number));
        editor.request(Request::Movie(movie::Destination::new(
            movie.clone(),
            false,
        )?));
        assert!(!editor.playing && editor.working());
        let until = std::time::Instant::now() + Duration::from_secs(60);
        let mut observed = false;
        let mut last = 0;
        while editor.working() {
            ensure!(std::time::Instant::now() < until, "movie timed out");
            editor.poll(&ctx);
            if let Err(err) = &editor.note {
                bail!("{err}");
            }
            let p = editor.playback.as_ref().unwrap();
            if let Some((n, total)) = p.progress {
                assert!(n >= last && n <= total);
                last = n;
                assert_eq!(p.movie.as_deref(), Some("My 100% movie.webm"));
                if !observed && n > 0 && n < total {
                    observed = true;
                    assert_eq!(temp.path().read_dir()?.count(), 0);
                    if cancel {
                        editor.playback.as_mut().unwrap().cancel_job();
                    }
                }
                if !cancel
                    && n >= total / 3
                    && total != 0
                    && let Some(dir) = std::env::var_os("RUSTCRAFT_SCRIPT_SCREENSHOTS")
                {
                    for (file, size) in [
                        ("progress.png", [1280, 800]),
                        ("compact-progress.png", [896, 630]),
                    ] {
                        let path = PathBuf::from(&dir).join(file);
                        if !path.exists() {
                            let mut file = fs::File::create_new(path)?;
                            draw(&mut editor, size)?
                                .write_to(&mut file, image::ImageFormat::Png)?;
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(observed);
        if cancel {
            assert_eq!(editor.note.as_deref().unwrap(), "Cancelled");
            assert_eq!(temp.path().read_dir()?.count(), 0);
        } else {
            assert!(movie.metadata()?.len() > 0);
            assert_eq!(temp.path().read_dir()?.count(), 1);
            assert_eq!(
                editor.note.as_deref().unwrap(),
                format!("Saved {}", movie.display())
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn a_generated_script_can_be_edited_previewed_and_saved_across_pages() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let art = Art::default();
    let _studio = ui::Studio::new(&ctx, state.clone(), &art, None);
    let mut editor = Editor::new();
    let note = "// Row of generated camera notes\n";
    let rows = (64 * 1024 / note.len()) * 10 + 1;
    let text = format!("{}{STARTER}", note.repeat(rows));
    let temp = tempfile::tempdir()?;
    let dest = temp.path().join("Large.shot");
    editor.load(Document {
        generated: false,
        title: "Large.shot".into(),
        path: None,
        text: text.clone(),
    });
    editor.pages.show(rows + 3);
    let draw = |e: &mut Editor| {
        export::Readback::new(&state, [1024, 640]).paint(&ctx, &state, |ctx| {
            e.show(ctx, &state, &art, None, None);
        })
    };
    draw(&mut editor)?;
    let until = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        editor.poll(&ctx);
        if let Err(err) = &editor.note {
            bail!("{err}")
        }
        if editor.playback.as_ref().is_some_and(|p| p.shown.is_some()) {
            break;
        }
        ensure!(
            std::time::Instant::now() < until,
            "large script preview timed out"
        );
        editor.advance(&ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    let screen = draw(&mut editor)?;
    if let Some(path) = std::env::var_os("RUSTCRAFT_SCRIPT_SCREENSHOTS") {
        screen.write_to(
            &mut fs::File::create_new(PathBuf::from(path).join("paged.png"))?,
            image::ImageFormat::Png,
        )?;
    }
    editor.save(&dest)?;
    assert_eq!(fs::read_to_string(&dest)?, text);
    editor.doc.text += "\n// Revised ending\n";
    editor.save(&dest)?;
    assert_eq!(fs::read_to_string(&dest)?, text + "\n// Revised ending\n");
    Ok(())
}
