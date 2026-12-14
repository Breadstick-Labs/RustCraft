//! Offline, one-generation backups. Never copy a live checkpoint or write
//! into an existing world. A stopped copy is also a valid backup source.
use super::{Checkpoint, Dimension, INDEX, Realm, lock_world, world_file};
use crate::{
    identity::{HostKey, private_join_code},
    operators::Operators,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io,
    path::Path,
};

const MANIFEST: &str = "rustcraft-backup.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    sha256: BTreeMap<String, String>,
}

/// Snapshot the committed generation, host identity, permissions and private
/// invitation. The destination must be new, in a directory the host trusts.
pub fn backup_world(source: &Path, destination: &Path) -> Result<()> {
    ensure!(
        source.join(INDEX).is_file(),
        "Missing level.rcnet. Stop the server after its first save."
    );
    let _lock = lock_world(source)?;
    transfer(source, destination, None)
}

/// Verify a previously exported snapshot and open it offline before publishing
/// the new directory. No credentials or settings are generated on restore.
pub fn restore_world(source: &Path, destination: &Path) -> Result<()> {
    let manifest: Manifest = serde_json::from_slice(
        &fs::read(source.join(MANIFEST)).context("Expected a backup made with --backup-to")?,
    )?;
    ensure!(manifest.version == 1, "Unsupported backup format");
    transfer(source, destination, Some(manifest))
}

fn transfer(source: &Path, destination: &Path, expected: Option<Manifest>) -> Result<()> {
    let parent = destination.parent().context("Choose a new folder")?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    ensure!(
        !destination.try_exists()?,
        "Destination already exists. Choose a new folder."
    );
    // Stage on the same filesystem. A crash before rename leaves only a
    // temporary sibling and never exposes half a world at the destination.
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let stage = builder.prefix(".rustcraft-").tempdir_in(parent)?;
    let mut manifest = Manifest {
        version: 1,
        sha256: BTreeMap::new(),
    };
    let mut copy = |name: &str| -> Result<()> {
        let src = source.join(name);
        ensure!(
            src.symlink_metadata()?.is_file(),
            "Expected a regular file for {name}"
        );
        let mut input = File::open(src)?;
        let path = stage.path().join(name);
        let mut options = File::options();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut output = options.create_new(true).write(true).open(&path)?;
        io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        let mut digest = Sha256::new();
        io::copy(&mut File::open(path)?, &mut digest)?;
        let sum = hex::encode(digest.finalize());
        if let Some(expected) = &expected {
            ensure!(
                expected.sha256.get(name) == Some(&sum),
                "Backup checksum mismatch for {name}"
            );
        }
        manifest.sha256.insert(name.to_owned(), sum);
        Ok(())
    };
    // Use only filenames computed by the server, never paths from a manifest.
    copy(INDEX)?;
    let state = Checkpoint::decode(&fs::read(stage.path().join(INDEX))?)?;
    for dim in [Dimension::Overworld, Dimension::Nether, Dimension::End] {
        if dim == Dimension::Overworld || state.other_life.contains_key(&dim) {
            let path = world_file(Path::new(""), state.generation, dim);
            copy(path.to_str().unwrap())?;
        }
    }
    copy("host.key")?;
    for name in ["join-code", "operators.rcnet"] {
        if source.join(name).try_exists()? {
            copy(name)?;
        }
    }
    if let Some(expected) = expected {
        ensure!(
            expected.sha256 == manifest.sha256,
            "Incomplete backup. Check the file list."
        );
    } else {
        crate::identity::atomic(
            &stage.path().join(MANIFEST),
            &serde_json::to_vec_pretty(&manifest)?,
            false,
        )?;
    }
    HostKey::load(stage.path())?;
    Operators::open(stage.path(), Default::default())?;
    if manifest.sha256.contains_key("join-code") {
        private_join_code(stage.path())?;
    }
    Realm::open_with_rules(stage.path(), "", None, Default::default(), true)?;
    ensure!(
        !destination.try_exists()?,
        "Destination already exists. Choose a new folder."
    );
    fs::rename(stage.path(), destination)?;
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    Ok(())
}
