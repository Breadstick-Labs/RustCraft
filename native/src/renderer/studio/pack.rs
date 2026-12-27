//! Choose a terrain atlas for both the catalog and the script editor.
//! Studio only writes a new template. It never overwrites the loaded pack.
use super::*;
use anyhow::{Result, bail, ensure};

pub(super) fn parse<'a>(
    mut args: &'a [OsString],
    library: &mut cinema::Library,
) -> Result<(Art, Option<PathBuf>, &'a [OsString])> {
    let mut look = None;
    let mut path = None;
    let mut skins = None;
    while let [flag, rest @ ..] = args {
        if flag == "--look" {
            ensure!(look.is_none(), "Choose one built-in look");
            look = Some(match rest.first().and_then(|s| s.to_str()) {
                Some("classic") => Look::Classic,
                Some("storybook") => Look::Storybook,
                _ => bail!("Choose --look classic or --look storybook"),
            });
        } else if flag == "--texture" {
            let [key, file, tail @ ..] = rest else {
                bail!("Use --texture NAME FILE.png")
            };
            let name = key
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("Use an ASCII texture name"))?;
            ensure!(
                !library.files.contains_key(name),
                "Duplicate texture pack '{name}'"
            );
            library.load(name, PathBuf::from(file))?;
            args = tail;
            continue;
        } else if flag == "--skins" {
            ensure!(skins.is_none(), "Choose one mob skin directory");
            let Some(dir) = rest.first() else {
                bail!("Use --skins DIRECTORY")
            };
            skins = Some(PathBuf::from(dir));
        } else if flag == "--pack" {
            ensure!(path.is_none(), "Choose one terrain PNG");
            let Some(file) = rest.first() else {
                bail!("Choose a terrain PNG");
            };
            path = Some(PathBuf::from(file));
        } else {
            break;
        }
        args = &rest[1..];
    }
    let look = look.unwrap_or_default();
    let art = match &path {
        Some(file) => Art::with_terrain(look, textures::load_png(file)?),
        None => Art::builtin(look),
    };
    let art = art.with_skins(skins).map_err(anyhow::Error::msg)?;
    Ok((art, path, args))
}

pub(super) enum Action {
    Look(Look),
    Open(PathBuf),
    Original,
    Template(PathBuf),
    Reload,
    Skins(Option<PathBuf>),
}

pub(super) fn menu(ui: &mut egui::Ui, custom: bool, skins: bool, look: Look) -> Option<Action> {
    let mut action = None;
    ui.menu_button(format!("Look  ·  {}", look.name()), |ui| {
        ui.strong("Built-in look");
        for choice in Look::ALL {
            if ui.selectable_label(choice == look, choice.name()).clicked() {
                ui.close_menu();
                // Reselecting the active look can cancel a pending load.
                action = Some(Action::Look(choice));
            }
        }
        if custom {
            ui.weak("The open PNG overrides terrain only.");
        }
    });
    ui.menu_button("Mob skins", |ui| {
        if ui.button("Open folder…").clicked() {
            ui.close_menu();
            action = rfd::FileDialog::new()
                .pick_folder()
                .map(|p| Action::Skins(Some(p)));
        }
        ui.add_enabled_ui(skins, |ui| {
            if ui.button("Reload  ·  F5").clicked() {
                ui.close_menu();
                action = Some(Action::Reload);
            }
            if ui.button("Use built-in skins").clicked() {
                ui.close_menu();
                action = Some(Action::Skins(None));
            }
        });
    });
    ui.menu_button("Terrain", |ui| {
        if ui.button("Open PNG…").clicked() {
            ui.close_menu();
            action = dialog().pick_file().map(Action::Open);
        }
        if ui
            .button(if look == Look::Classic {
                "Save original PNG…"
            } else {
                "Save Storybook PNG…"
            })
            .on_hover_text("Save a fresh terrain PNG for this built-in look")
            .clicked()
        {
            ui.close_menu();
            action = dialog()
                .set_file_name(if look == Look::Classic {
                    "terrain.png"
                } else {
                    "storybook.png"
                })
                .save_file()
                .map(Action::Template);
        }
        ui.add_enabled_ui(custom, |ui| {
            if ui.button("Reload  ·  F5").clicked() {
                ui.close_menu();
                action = Some(Action::Reload);
            }
            if ui
                .button(if look == Look::Classic {
                    "Use original"
                } else {
                    "Use Storybook terrain"
                })
                .clicked()
            {
                ui.close_menu();
                action = Some(Action::Original);
            }
        });
    });
    action
}

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Terrain • 256 × 384 PNG", &["png"])
}

pub(super) fn template(path: &Path, look: Look) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("png")),
        "Choose a .png file"
    );
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    look.terrain()
        .write_to(&mut file, image::ImageFormat::Png)?;
    file.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

#[test]
fn a_texture_template_is_editable_and_never_replaces_an_existing_file() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("wood.png");
    template(&path, Look::Classic)?;
    assert_eq!(textures::load_png(&path)?, textures::original());
    std::fs::write(&path, b"work in progress")?;
    assert!(template(&path, Look::Classic).is_err());
    assert_eq!(std::fs::read(&path)?, b"work in progress");
    assert!(template(&temp.path().join("textures.jpg"), Look::Classic).is_err());
    Ok(())
}

#[test]
fn a_custom_png_only_changes_the_terrain_layer() -> Result<()> {
    let args = |options: &[&str]| options.iter().map(OsString::from).collect::<Vec<_>>();
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("warm timber.png");
    template(&path, Look::Storybook)?;
    let path = path.to_str().unwrap();
    assert_eq!(parse(&[], &mut Default::default())?.0, Art::default());
    for flags in [
        ["--pack", path, "--look", "classic", "actors"],
        ["--look", "classic", "--pack", path, "actors"],
    ] {
        let options = args(&flags);
        let (art, file, rest) = parse(&options, &mut Default::default())?;
        assert_eq!(rest, args(&["actors"]));
        assert_eq!(art.look, Look::Classic);
        assert_eq!(art.terrain, Look::Storybook.terrain());
        assert_ne!(art.terrain, textures::original());
        assert_eq!(file.as_deref(), Some(Path::new(path)));
    }
    for flags in [
        &["--look"][..],
        &["--pack"],
        &["--look", "random"],
        &["--look", "classic", "--look", "storybook"],
        &["--pack", path, "--pack", path],
    ] {
        assert!(parse(&args(flags), &mut Default::default()).is_err());
    }
    Ok(())
}
