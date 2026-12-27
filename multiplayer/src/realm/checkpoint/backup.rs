//! An offline copy contains only the committed generation, host identity,
//! invitation, permissions and rules. Verification never starts a realm.
use super::{Checkpoint, Dimension, INDEX, Opened, lock_world, world_file};
use crate::{
    identity::{HostKey, private_join_code},
    operators::Operators,
    recovery::{Format, Recovery},
};
use anyhow::{Result, ensure};
use std::path::Path;

pub(super) struct Server;
impl Server {
    pub(super) fn verify_identity(folder: &Path) -> Result<()> {
        HostKey::load(folder)?;
        Operators::open(folder, Default::default())?;
        if folder.join("join-code").try_exists()? {
            private_join_code(folder)?;
        }
        Ok(())
    }
}

impl Format for Server {
    const ROOT: &'static str = INDEX;
    fn members(folder: &Path, root: &[u8]) -> Result<Vec<String>> {
        let state = Checkpoint::decode(root)?;
        state.check_layers(folder)?;
        let mut names = vec!["host.key".to_owned()];
        for dim in std::iter::once(Dimension::Overworld).chain(state.other_life.keys().copied()) {
            let path = world_file(Path::new(""), state.generation, dim);
            names.push(path.to_str().unwrap().to_owned());
        }
        for name in ["join-code", "operators.rcnet", "cheats.rcnet"] {
            if folder.join(name).try_exists()? {
                names.push(name.into());
            }
        }
        Ok(names)
    }
    fn verify(folder: &Path, root: &[u8]) -> Result<()> {
        Self::verify_identity(folder)?;
        Opened::read(folder, root)?;
        Ok(())
    }
}

pub fn backup_world(source: &Path, destination: &Path) -> Result<()> {
    ensure!(
        source.join(INDEX).is_file(),
        "Missing level.rcnet. Stop the server after its first save."
    );
    if source.join("rustcraft-backup.json").try_exists()? {
        Recovery::verify_backup::<Server>(source)?;
        return Recovery::backup::<Server>(source, destination);
    }
    let _lock = lock_world(source)?;
    Recovery::backup::<Server>(source, destination)
}

pub fn restore_world(source: &Path, destination: &Path) -> Result<()> {
    Recovery::restore::<Server>(source, destination)
}
