//! IndexedDB owns revisions and atomicity. Rust owns the complete logical
//! record, including all u64 payloads, historical readers and validation.
use super::transfer::Record;
use super::*;
use rustcraft_survival::migration::Source;
use sha2::{Digest, Sha256};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/web/storage.js")]
extern "C" {
    fn worlds() -> String;
    fn world_format(key: &str) -> u32;
    fn rename_world(key: &str, name: &str, data: &str);
    fn read_world(key: &str) -> Option<String>;
    fn commit_world(key: &str, name: &str, details: &str, data: &str);
    fn upgrade_world(
        key: &str,
        name: &str,
        details: &str,
        data: &str,
        checksum: &str,
        marker: bool,
    );
    fn delete_world(key: &str);
    #[wasm_bindgen(catch)]
    fn fallen(key: &str) -> Result<bool, JsValue>;
    fn recovery_list() -> String;
    fn read_recovery(id: &str);
    fn take_recovery() -> Option<String>;
    fn restore_world(name: &str, details: &str, data: &str, marker: bool, legacy: bool);
}

fn read(path: &Path) -> io::Result<String> {
    read_world(&path.to_string_lossy()).ok_or_else(|| io::Error::other("World no longer exists"))
}

fn checksum(data: &str, marker: bool) -> String {
    let mut hash = Sha256::new();
    hash.update([u8::from(marker)]);
    hash.update(data.as_bytes());
    format!("{:x}", hash.finalize())
}

fn marker(key: &str) -> io::Result<bool> {
    fallen(key).map_err(|_| io::Error::other("Allow site storage to verify the Hardcore marker."))
}

impl Record {
    fn decode(path: &Path, data: &str) -> io::Result<Self> {
        let record = Self::read(data.as_bytes())?;
        record.info.check_marker(marker(&path.to_string_lossy())?)?;
        match world_format(&path.to_string_lossy()) {
            1 if record.schema.is_none() => Ok(record),
            2 if record.schema.is_some() => Ok(record),
            _ => Err(io::Error::other(
                "Unsupported or missing browser world version. Keep the original and restore a copy.",
            )),
        }
    }

    fn details(&self) -> String {
        format!(
            "{:?}  ·  Day {}",
            self.info.explorer.mode,
            self.info.life.world_time() / 24_000 + 1
        )
    }

    fn publish(&self, path: &Path, original: &str) -> io::Result<()> {
        let key = path.to_string_lossy();
        let data = self.verified_json()?;
        let marker = marker(&key)?;
        self.info.check_marker(marker)?;
        let sum = checksum(original, marker);
        upgrade_world(&key, &self.info.name, &self.details(), &data, &sum, marker);
        Ok(())
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        self.info.validate()?;
        self.info.check_marker(marker(&path.to_string_lossy())?)?;
        commit_world(
            &path.to_string_lossy(),
            &self.info.name,
            &self.details(),
            &serde_json::to_string(self)?,
        );
        Ok(())
    }
}

pub fn list(_: &Path) -> io::Result<Vec<(PathBuf, WorldSummary)>> {
    let entries: Vec<(PathBuf, String, String)> = serde_json::from_str(&worlds())?;
    Ok(entries
        .into_iter()
        .map(|(key, name, details)| (key, WorldSummary { name, details }))
        .collect())
}

#[derive(Deserialize)]
struct Copy {
    data: String,
    marker: bool,
    checksum: String,
}

impl Slot {
    pub fn rename(path: &Path, name: &str) -> io::Result<()> {
        if name.trim().is_empty() {
            return Err(io::Error::other("Enter a world name."));
        }
        let data = read(path)?;
        let mut record = Record::decode(path, &data)?;
        record.prepare(Source::IndexedDb)?;
        // A metadata edit is not permission to publish a migration.
        let mut original: serde_json::Value = serde_json::from_str(&data)?;
        original["info"]["name"] = name.trim().into();
        rename_world(
            &path.to_string_lossy(),
            name.trim(),
            &serde_json::to_string(&original)?,
        );
        Ok(())
    }

    pub fn open(path: PathBuf) -> io::Result<(Self, World)> {
        Self::load(path, true)
    }
    pub(super) fn inspect(path: PathBuf) -> io::Result<(Self, World)> {
        Self::load(path, false)
    }

    fn load(path: PathBuf, play: bool) -> io::Result<(Self, World)> {
        let data = read(&path)?;
        let mut record = Record::decode(&path, &data)?;
        let checked = record.prepare(Source::IndexedDb)?;
        if play && checked.migrated {
            record.publish(&path, &data)?;
        }
        let mut info = record.info;
        if info.explorer.mode == rustcraft_survival::progress::Mode::Hardcore
            && marker(&path.to_string_lossy())?
        {
            info.explorer.vitals.health = 0;
        }
        Ok((
            Self {
                path,
                info,
                parked: checked.parked,
            },
            checked.world,
        ))
    }

    pub(crate) fn maintain(action: &str, path: &Path, _: Option<&Path>) -> anyhow::Result<String> {
        if matches!(action, "restore" | "download") {
            read_recovery(&path.to_string_lossy());
            return Ok("Reading the original world…".into());
        }
        let data = read(path)?;
        let mut record = Record::decode(path, &data)?;
        let checked = record.prepare(Source::IndexedDb)?;
        let mut message = format!(
            "{} dimensions. {} bytes.",
            checked.parked.len() + 1,
            data.len()
        );
        if checked.migrated {
            message
                .push_str(" Upgrade pending. Keep room for the original and the upgraded world.");
        } else {
            message.push_str(" Current format.");
        }
        match action {
            "inspect" | "verify" => {}
            "dry-run" => {
                let size = record.verified_json()?.len();
                message.push_str(&format!(
                    " Verified a {size}-byte candidate without writing."
                ));
            }
            "upgrade" => {
                if checked.migrated {
                    record.publish(path, &data)?;
                    message.push_str(" Saving the recovery copy and new checkpoint…");
                }
            }
            _ => anyhow::bail!("Unknown world action"),
        }
        Ok(message)
    }

    pub(crate) fn backups(_: &Path) -> io::Result<Vec<(PathBuf, String)>> {
        let ids: Vec<(PathBuf, String, String)> = serde_json::from_str(&recovery_list())?;
        Ok(ids
            .into_iter()
            .rev()
            .map(|(id, name, time)| (id, format!("{name}  ·  {time}")))
            .collect())
    }

    pub(crate) fn restore_ready(download: bool) -> io::Result<()> {
        let Some(json) = take_recovery() else {
            return Ok(());
        };
        let copy: Copy = serde_json::from_str(&json)?;
        if checksum(&copy.data, copy.marker) != copy.checksum {
            return Err(io::Error::other(
                "Damaged recovery copy. No world was replaced.",
            ));
        }
        if download {
            let bytes = transfer::recovery_archive(&copy.data, copy.marker)?;
            return transfer::download(&bytes);
        }
        let mut record = Record::read(copy.data.as_bytes())?;
        record.info.check_marker(copy.marker)?;
        let legacy = record.schema.is_none();
        record.prepare(Source::IndexedDb)?;
        let name = format!("{} (recovered)", record.info.name);
        restore_world(&name, &record.details(), &copy.data, copy.marker, legacy);
        Ok(())
    }

    pub fn mark_fallen(&self) -> io::Result<()> {
        crate::web::set(&self.path.to_string_lossy(), "fallen")
    }

    pub fn delete_fallen(&self, _: &Path) -> io::Result<()> {
        if self.info.explorer.mode != rustcraft_survival::progress::Mode::Hardcore
            || self.info.explorer.vitals.health != 0
        {
            return Err(io::Error::other(
                "Only a fallen Hardcore world can be deleted",
            ));
        }
        delete_world(&self.path.to_string_lossy());
        Ok(())
    }
}

impl Save {
    pub fn write(&self) -> io::Result<()> {
        Record::capture(self)?.write(&self.path)
    }
}
