use super::*;

#[test]
fn a_bare_movie_name_has_a_directory_for_cross_volume_publication() -> Result<()> {
    let name = format!("Take {}.webm", uuid::Uuid::new_v4());
    let dest = Destination::new(PathBuf::from(&name), false)?;
    assert_eq!(dest.path, env::current_dir()?.join(name));
    assert!(dest.path.parent().unwrap().is_absolute());
    Ok(())
}

#[test]
fn movie_filenames_use_the_selected_format_and_guard_existing_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let name = dir.path().join("Gallery 100% %04d");
    let output = name.with_extension("webm");
    let dest = Destination::from_dialog(name.clone(), Format::WebM)?;
    assert_eq!(dest.path, output);
    assert_eq!(dest.format, Format::WebM);
    assert!(Destination::from_dialog(name.with_extension("mp4"), Format::WebM).is_err());
    assert!(Destination::new(name.with_extension("shot"), false).is_err());
    assert!(Destination::new(name.join("nonexistent.webm"), false).is_err());
    let other = Destination::from_dialog(name.with_extension("MP4"), Format::Mp4)?;
    assert_eq!(other.path, name.with_extension("MP4"));
    let script = Script::parse(GALLERY)?;
    assert_eq!(dest.validate(&script, false)?, [1280, 720]);
    assert_eq!(other.validate(&script, true)?, [640, 360]);
    let odd = Script::parse(&GALLERY.replace("size 1280", "size 1279"))?;
    assert!(dest.validate(&odd, false).is_err());
    fs::write(&output, b"original")?;
    assert!(Destination::new(output.clone(), false).is_err());
    assert!(Destination::from_dialog(name, Format::WebM).is_err());
    assert!(dest.check_version().is_err());
    assert_eq!(fs::read(output)?, b"original");
    Ok(())
}

#[test]
fn a_movie_is_published_only_on_success_and_to_the_confirmed_destination() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let folder = temp.path().join("Movies 100% %04d");
    fs::create_dir(&folder)?;
    let output = folder.join("Gallery 1440p.webm");
    let other = folder.join("0001.png");
    fs::write(&other, b"unrelated image")?;
    let stage = || -> Result<_> {
        let job = staging::Staging::in_dir(&cache)?;
        fs::write(&job.path, b"complete video")?;
        Ok(job)
    };
    let new = Destination::new(output.clone(), false)?;
    assert!(
        staging::Staging::in_dir(&cache)?
            .publish(&new, || Ok(()))
            .is_err()
    );
    assert!(stage()?.publish(&new, || bail!("Cancelled")).is_err());
    assert_eq!(folder.read_dir()?.count(), 1);
    fs::write(&output, b"first")?;
    assert!(stage()?.publish(&new, || Ok(())).is_err());
    let replace = Destination::from_dialog(output.clone(), Format::WebM)?;
    assert!(stage()?.publish(&replace, || bail!("Cancelled")).is_err());
    assert_eq!(fs::read(&output)?, b"first");
    fs::write(&output, b"someone saved another movie here")?;
    assert!(stage()?.publish(&replace, || Ok(())).is_err());
    assert_eq!(fs::read(&output)?, b"someone saved another movie here");
    let updated = Destination::from_dialog(output.clone(), Format::WebM)?;
    stage()?.publish(&updated, || Ok(()))?;
    assert_eq!(fs::read(output)?, b"complete video");
    assert_eq!(fs::read(other)?, b"unrelated image");
    assert_eq!(folder.read_dir()?.count(), 2);
    assert_eq!(cache.read_dir()?.count(), 0);
    Ok(())
}

#[test]
#[ignore = "needs WGPU and the optional local FFmpeg"]
fn streaming_cancels_and_reports_script_errors_without_touching_saved_work() -> Result<()> {
    if Encoder::find(Format::WebM).is_err() {
        return Ok(());
    }
    let temp = tempfile::tempdir()?;
    let output = temp.path().join("100% mine.webm");
    fs::write(&output, b"keep")?;
    let dest = Destination::from_dialog(output.clone(), Format::WebM)?;
    let state = export::headless(&WgpuConfiguration::default())?;
    let art = Art::with_terrain(Look::Classic, crate::textures::repainted());
    let mut counts = vec![];
    let error = dest
        .record(
            state.clone(),
            &art,
            &Script::parse(WORKSHOP)?,
            true,
            |n, total| {
                counts.push(n);
                ensure!(n == 0, "Cancel at {n} of {total}");
                Ok(())
            },
        )
        .unwrap_err();
    assert!(error.to_string().starts_with("Cancel at "), "{error:#}");
    assert_eq!(counts.first(), Some(&0));
    assert!(counts.last().is_some_and(|n| *n > 0));
    assert_eq!(fs::read(&output)?, b"keep");
    let invalid = Script::parse(&format!("{STARTER}\nat 3 expect 0 0 0 Stone"))?;
    let error = dest
        .record(state, &art, &invalid, true, |_, _| Ok(()))
        .unwrap_err();
    assert!(format!("{error:#}").contains("Bench frame 3"), "{error:#}");
    assert_eq!(fs::read(output)?, b"keep");
    assert_eq!(temp.path().read_dir()?.count(), 1);
    Ok(())
}
