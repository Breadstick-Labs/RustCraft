//! A common disk transaction for stopped servers and locked desktop slots.
//! Terrain stays in place during conversion. Only the root changes. Recovery
//! copies are independent files, never links to a rotating generation.
use anyhow::{Context, Result, ensure};
use rustcraft_survival::{life::Life, migration::Schema, travel::Dimension};
use rustcraft_voxel::World;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

const MANIFEST: &str = "rustcraft-backup.json";

/// Before the layer manifest, a missing Life entry could turn edited
/// terrain into a fresh world. Check only the selected generation. Travel
/// can leave an old parked copy of the active world and replacing a slot
/// can leave files from a different seed. Neither belongs to this root.
pub fn check_legacy_layers(
    schema: Option<&Schema>,
    active: Dimension,
    parked: &BTreeMap<Dimension, Life>,
    file: impl Fn(Dimension) -> PathBuf,
) -> io::Result<()> {
    if schema.is_some_and(Schema::binds_layers) {
        return Ok(());
    }
    for dim in [Dimension::Overworld, Dimension::Nether, Dimension::End] {
        if dim == active || parked.contains_key(&dim) {
            continue;
        }
        let candidate = file(dim);
        match candidate.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
            Ok(meta) if meta.is_file() && dim != Dimension::Overworld => {
                let layer = World::load(&candidate)?;
                let home = World::load(&file(Dimension::Overworld))?;
                if layer.seed() != home.seed()
                    || layer.generator() != dim.generator_for(home.generator())
                {
                    continue;
                }
            }
            Ok(_) => {}
        }
        return Err(io::Error::other(format!(
            "Found {dim:?} terrain without its checkpoint record. Keep the original folder and restore a complete backup."
        )));
    }
    Ok(())
}

/// Snapshots retain the exclusive lock through shutdown. Reserving a save
/// on the tick thread never waits for disk. Only writers serialize, in
/// capture order, and a displaced older save can never roll back newer play.
pub struct Session<S> {
    _lock: File,
    next: AtomicU64,
    writing: Mutex<(u64, S)>,
}

pub struct Pending<S> {
    session: Arc<Session<S>>,
    order: u64,
}

impl<S> Session<S> {
    pub fn new(lock: File, state: S) -> Arc<Self> {
        Arc::new(Self {
            _lock: lock,
            next: AtomicU64::new(1),
            writing: Mutex::new((0, state)),
        })
    }

    pub fn reserve(self: &Arc<Self>) -> Pending<S> {
        Pending {
            session: self.clone(),
            order: self.next.fetch_add(1, Ordering::Relaxed),
        }
    }
}

impl<S> Pending<S> {
    pub fn write<E: From<io::Error>>(
        &self,
        publish: impl FnOnce(&mut S) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut writing = self.session.writing.lock().map_err(|_| {
            io::Error::other("Checkpoint writer interrupted. Verify the world before resuming.")
        })?;
        if self.order <= writing.0 {
            return Err(io::Error::other("Superseded by a newer checkpoint.").into());
        }
        // Even an error may follow a successful rename. Never admit an older
        // snapshot after this point. Retries capture a fresh checkpoint.
        writing.0 = self.order;
        publish(&mut writing.1)
    }
}

/// Maintenance probes must also work on read-only copies. A restored
/// directory has no lock file until the first writer opens it. In that
/// case reject the probe if a writer appeared during inspection.
pub struct Inspection {
    path: PathBuf,
    lock: Option<File>,
}

impl Inspection {
    pub fn begin(path: PathBuf) -> Result<Self> {
        let lock = match File::open(&path) {
            Ok(file) => {
                fs2::FileExt::try_lock_shared(&file)
                    .context("World in use. Close all writers before inspection.")?;
                Some(file)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        Ok(Self { path, lock })
    }

    pub fn finish(self) -> Result<()> {
        ensure!(
            self.lock.is_some() || !self.path.try_exists()?,
            "World opened during inspection. Close all writers and retry."
        );
        Ok(())
    }
}

/// Each adapter derives a closed set of filenames from its own root. Neither
/// the backup manifest nor metadata provided by a player can name a path.
pub trait Format {
    const ROOT: &'static str;
    fn members(folder: &Path, root: &[u8]) -> Result<Vec<String>>;
    /// Decode without taking a second lock, simulating a tick, or writing.
    fn verify(folder: &Path, root: &[u8]) -> Result<()>;
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    sha256: BTreeMap<String, String>,
}

/// Includes the source revision. Only capture under the exclusive world lock
/// or inside a private staging directory.
pub struct Recovery {
    manifest: Manifest,
    bytes: u64,
}

fn regular(path: &Path) -> Result<File> {
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Expected a regular save file"
    );
    Ok(File::open(path)?)
}

fn parent_of(path: &Path) -> Result<&Path> {
    let parent = path.parent().context("Choose a new folder")?;
    Ok(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })
}

fn sync_directory(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn read_root<F: Format>(path: &Path) -> Result<Vec<u8>> {
    let mut file = regular(&path.join(F::ROOT))?;
    let mut bytes = Vec::new();
    io::Read::read_to_end(&mut file, &mut bytes)?;
    Ok(bytes)
}

impl Recovery {
    pub fn capture<F: Format>(folder: &Path, original: &[u8]) -> Result<Self> {
        let mut sha256 = BTreeMap::new();
        let mut bytes = 0u64;
        let files = F::members(folder, original)?;
        for name in std::iter::once(F::ROOT.to_owned()).chain(files) {
            ensure!(
                Path::new(&name).file_name() == Some(name.as_ref()) && name != MANIFEST,
                "Invalid checkpoint member"
            );
            let mut file =
                regular(&folder.join(&name)).with_context(|| format!("Opening {name}"))?;
            let mut hash = Sha256::new();
            let len = io::copy(&mut file, &mut hash)?;
            bytes = bytes.checked_add(len).context("World size overflow")?;
            let sum = hex::encode(hash.finalize());
            ensure!(
                sha256.insert(name, sum).is_none(),
                "Duplicate checkpoint member"
            );
        }
        ensure!(
            sha256[F::ROOT] == hex::encode(Sha256::digest(original)),
            "World changed during inspection. Close all writers and retry."
        );
        Ok(Self {
            bytes,
            manifest: Manifest { version: 1, sha256 },
        })
    }

    /// Stable across restarts after a failed publication. A different
    /// original (including a changed invitation) always gets a new copy.
    pub fn destination(&self, parent: &Path) -> PathBuf {
        let hash = Sha256::digest(serde_json::to_vec(&self.manifest).expect("string manifest"));
        parent.join(format!("before-upgrade-{}", hex::encode(hash)))
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    fn check<F: Format>(&self, folder: &Path) -> Result<()> {
        let root = read_root::<F>(folder)?;
        let actual = Self::capture::<F>(folder, &root)?;
        ensure!(
            actual.manifest == self.manifest,
            "Checkpoint membership or checksum changed. Keep the original and retry from a complete backup."
        );
        F::verify(folder, &root)
    }

    fn read(folder: &Path) -> Result<Manifest> {
        let file = regular(&folder.join(MANIFEST)).context("Expected a RustCraft backup folder")?;
        let manifest: Manifest = serde_json::from_reader(file)?;
        ensure!(manifest.version == 1, "Unsupported backup format");
        Ok(manifest)
    }

    pub fn verify_backup<F: Format>(source: &Path) -> Result<()> {
        let manifest = Self::read(source)?;
        let root = read_root::<F>(source)?;
        let actual = Self::capture::<F>(source, &root)?;
        ensure!(
            actual.manifest == manifest,
            "Incomplete backup or checksum mismatch"
        );
        F::verify(source, &root)
    }

    pub fn restore<F: Format>(source: &Path, destination: &Path) -> Result<()> {
        let manifest = Self::read(source)?;
        let root = read_root::<F>(source)?;
        let actual = Self::capture::<F>(source, &root)?;
        ensure!(
            actual.manifest == manifest,
            "Incomplete backup or checksum mismatch"
        );
        actual.copy::<F>(source, destination, false)
    }

    pub fn backup<F: Format>(source: &Path, destination: &Path) -> Result<()> {
        let root = read_root::<F>(source)?;
        Self::capture::<F>(source, &root)?.copy::<F>(source, destination, true)
    }

    fn copy<F: Format>(&self, source: &Path, destination: &Path, backup: bool) -> Result<()> {
        let parent = parent_of(destination)?;
        ensure!(
            !destination.try_exists()?,
            "Destination already exists. Choose a new folder."
        );
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let stage = builder.prefix(".rustcraft-").tempdir_in(parent)?;
        for name in self.manifest.sha256.keys() {
            let mut input = regular(&source.join(name))?;
            let mut options = File::options();
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut output = options
                .create_new(true)
                .write(true)
                .open(stage.path().join(name))?;
            io::copy(&mut input, &mut output)?;
            output.sync_all()?;
        }
        self.check::<F>(stage.path())
            .context("Reopening the recovery copy")?;
        if backup {
            crate::identity::atomic(
                &stage.path().join(MANIFEST),
                &serde_json::to_vec_pretty(&self.manifest)?,
                false,
            )?;
            ensure!(
                self.manifest == Self::read(stage.path())?,
                "Could not verify backup manifest"
            );
        }
        sync_directory(stage.path())?;
        ensure!(
            !destination.try_exists()?,
            "Destination already exists. Choose a new folder."
        );
        fs::rename(stage.path(), destination)?;
        sync_directory(parent)
    }

    /// A failed sync after rename is ambiguous. Re-read the actual root under
    /// the same lock before deciding whether another conversion is needed.
    pub fn publish<F: Format>(&self, folder: &Path, backup: &Path, candidate: &[u8]) -> Result<()> {
        self.publish_with::<F>(folder, backup, candidate, |_| Ok(()))
    }

    pub fn publish_with<F: Format>(
        &self,
        folder: &Path,
        backup: &Path,
        candidate: &[u8],
        mut progress: impl FnMut(Phase) -> Result<()>,
    ) -> Result<()> {
        let exists = backup.try_exists()?;
        let need = if exists { 0 } else { self.bytes };
        let need = need.saturating_add(candidate.len() as u64);
        ensure!(
            fs2::available_space(folder)? >= need,
            "Need at least {need} free bytes for recovery and the new checkpoint. Free space and reopen."
        );
        progress(Phase::Copy)?;
        if !exists {
            self.copy::<F>(folder, backup, true)
                .context("Creating the recovery copy")?;
        }
        ensure!(
            backup.symlink_metadata()?.is_dir() && self.manifest == Self::read(backup)?,
            "Recovery destination is occupied. Keep both worlds and check the backup."
        );
        self.check::<F>(backup)
            .context("Verifying the recovery copy")?;
        progress(Phase::Recovered)?;
        let mut stage = tempfile::NamedTempFile::new_in(folder)?;
        stage.write_all(candidate)?;
        stage.as_file().sync_all()?;
        let staged = fs::read(stage.path())?;
        ensure!(
            staged == candidate,
            "Staged checkpoint differs from candidate"
        );
        F::verify(folder, &staged).context("Reopening the staged checkpoint")?;
        progress(Phase::Staged)?;
        self.check::<F>(folder)
            .context("Rechecking the source revision")?;
        progress(Phase::Ready)?;
        let path = folder.join(F::ROOT);
        stage.persist(&path)?;
        if let Err(error) = progress(Phase::Published).and_then(|_| sync_directory(folder)) {
            let committed = read_root::<F>(folder)?;
            ensure!(
                committed == candidate,
                "Publication uncertain. Stop and verify the world before retrying."
            );
            F::verify(folder, &committed)?;
            sync_directory(folder).with_context(|| {
                format!("Checkpoint visible but sync failed ({error}). Verify before resuming.")
            })?;
        }
        Ok(())
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Phase {
    Copy,
    Recovered,
    Staged,
    Ready,
    Published,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pair;
    impl Format for Pair {
        const ROOT: &'static str = "root";
        fn members(_: &Path, _: &[u8]) -> Result<Vec<String>> {
            Ok(vec!["home".into(), "parked".into()])
        }
        fn verify(folder: &Path, bytes: &[u8]) -> Result<()> {
            ensure!(matches!(bytes, b"old" | b"new"));
            ensure!(
                fs::read(folder.join("home"))? == b"1" && fs::read(folder.join("parked"))? == b"2"
            );
            Ok(())
        }
    }

    #[test]
    fn inspection_never_creates_a_lock_and_notices_a_first_writer() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("world.lock");
        let check = Inspection::begin(path.clone())?;
        assert!(!path.exists());
        let writer = File::create(&path)?;
        fs2::FileExt::try_lock_exclusive(&writer)?;
        assert!(check.finish().is_err());
        assert!(Inspection::begin(path.clone()).is_err());
        drop(writer);
        Inspection::begin(path)?.finish()
    }

    #[test]
    fn fail_before_each_boundary_then_reopen_without_replacing_a_recovery_point() -> Result<()> {
        for fault in [
            Phase::Copy,
            Phase::Recovered,
            Phase::Staged,
            Phase::Ready,
            Phase::Published,
        ] {
            let tmp = tempfile::tempdir()?;
            let source = tmp.path();
            let root = source.join("root");
            fs::write(&root, b"old")?;
            fs::write(source.join("home"), b"1")?;
            fs::write(source.join("parked"), b"2")?;
            fs::write(source.join("unrelated"), b"private")?;
            let recovery = Recovery::capture::<Pair>(source, b"old")?;
            let backup = recovery.destination(source);
            let result = recovery.publish_with::<Pair>(source, &backup, b"new", |phase| {
                ensure!(phase != fault, "Injected interruption");
                Ok(())
            });
            if fault == Phase::Published {
                result?;
            } else {
                assert!(result.is_err());
                assert_eq!(fs::read(&root)?, b"old");
                recovery.publish::<Pair>(source, &backup, b"new")?;
            }
            assert_eq!(fs::read(&root)?, b"new");
            assert_eq!(fs::read(backup.join("root"))?, b"old");
            assert!(!backup.join("unrelated").exists());
            Recovery::verify_backup::<Pair>(&backup)?;
            let fresh = source.join("fresh");
            Recovery::restore::<Pair>(&backup, &fresh)?;
            assert_eq!(fs::read(fresh.join("root"))?, b"old");
            assert!(Recovery::restore::<Pair>(&backup, &fresh).is_err());
        }
        Ok(())
    }

    #[test]
    fn stale_source_and_bad_stage_or_recovery_never_publish() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path();
        let root = source.join("root");
        fs::write(&root, b"old")?;
        fs::write(source.join("home"), b"1")?;
        fs::write(source.join("parked"), b"2")?;
        let recovery = Recovery::capture::<Pair>(source, b"old")?;
        let backup = recovery.destination(source);
        assert!(recovery.publish::<Pair>(source, &backup, b"junk").is_err());
        assert_eq!(fs::read(&root)?, b"old");
        let stale = recovery.publish_with::<Pair>(source, &backup, b"new", |phase| {
            if phase == Phase::Staged {
                fs::write(source.join("home"), b"later")?
            }
            Ok(())
        });
        assert!(stale.is_err());
        fs::write(source.join("home"), b"1")?;
        fs::write(backup.join("parked"), b"later")?;
        assert!(recovery.publish::<Pair>(source, &backup, b"new").is_err());
        assert_eq!(fs::read(&root)?, b"old");
        Ok(())
    }
}
