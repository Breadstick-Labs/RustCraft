use crate::{
    identity::atomic,
    wire::{Edit, Frame, Input, Peer},
};
use anyhow::{Context, Result, ensure};
use faultglass::{
    crew::Member,
    expedition::{Expedition, Movement},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

type Id = [u8; 32];
struct Active {
    member: Member,
    name: String,
    input: Input,
    last_edit: u32,
    input_tick: u32,
}
#[derive(Serialize, Deserialize)]
struct Checkpoint {
    version: u8,
    world: Vec<u8>,
    members: BTreeMap<Id, Vec<u8>>,
    import_owner: Option<Id>,
}

pub(crate) struct Island {
    world: Expedition,
    members: BTreeMap<Id, Active>,
    away: BTreeMap<Id, Vec<u8>>,
    import_owner: Option<Id>,
    path: PathBuf,
    _lock: fs::File,
}
pub(crate) struct Baseline {
    cells: Vec<u8>,
    heat: Vec<u8>,
}
impl Island {
    pub fn open(
        dir: &Path,
        seed: &str,
        import: Option<&Path>,
        reserved_owner: Option<Id>,
    ) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("world.lock"))?;
        lock.try_lock()
            .context("Another server is using this world folder")?;
        let path = dir.join("world.fgmp");
        let (world, away, import_owner) = if path.try_exists()? {
            let mut data = Vec::new();
            fs::File::open(&path)?
                .take(32 * 1024 * 1024 + 1)
                .read_to_end(&mut data)?;
            ensure!(data.len() <= 32 * 1024 * 1024, "Checkpoint too large");
            let cp: Checkpoint = postcard::from_bytes(&data)?;
            ensure!(
                cp.version == 1
                    && cp
                        .members
                        .values()
                        .all(|bytes| Member::restore(bytes).is_some()),
                "Invalid multiplayer checkpoint"
            );
            (
                Expedition::restore(&cp.world).map_err(anyhow::Error::msg)?,
                cp.members,
                cp.import_owner,
            )
        } else {
            let world = if let Some(file) = import {
                let mut bytes = Vec::new();
                fs::File::open(file)?
                    .take((faultglass::expedition::MAX_SAVE_BYTES + 1) as u64)
                    .read_to_end(&mut bytes)?;
                Expedition::restore(&bytes).map_err(anyhow::Error::msg)?
            } else {
                Expedition::seeded(seed).map_err(anyhow::Error::msg)?
            };
            let mut away = BTreeMap::new();
            if let Some(id) = reserved_owner {
                away.insert(id, Member::from_world(&world).record());
            }
            (world, away, reserved_owner)
        };
        Ok(Self {
            world,
            members: BTreeMap::new(),
            away,
            import_owner,
            path,
            _lock: lock,
        })
    }
    pub fn save(&self) -> Result<()> {
        let mut members = self.away.clone();
        members.extend(self.members.iter().map(|(id, p)| (*id, p.member.record())));
        let checkpoint = Checkpoint {
            version: 1,
            world: self.world.snapshot(),
            members,
            import_owner: self.import_owner,
        };
        atomic(&self.path, &postcard::to_allocvec(&checkpoint)?, true)
    }
    pub fn count(&self) -> u32 {
        self.members.len() as u32
    }
    pub fn join(&mut self, key: Id, name: String, cap: u32) -> Result<(Vec<u8>, Baseline)> {
        ensure!(self.count() < cap, "Host is full");
        ensure!(
            !self.members.contains_key(&key),
            "This player is already connected"
        );
        ensure!(
            self.away.contains_key(&key) || self.away.len() + self.members.len() < 65536,
            "Saved player limit reached"
        );
        let member = match self.away.remove(&key) {
            Some(bytes) => Member::restore(&bytes).context("Invalid saved player")?,
            None if self.import_owner.is_none() => {
                self.import_owner = Some(key);
                Member::from_world(&self.world)
            }
            None => Member::spawn(&self.world),
        };
        let snap = member.snapshot(&self.world);
        let baseline = Baseline {
            cells: self.world.materials().to_vec(),
            heat: self.world.heat().to_vec(),
        };
        self.members.insert(
            key,
            Active {
                member,
                name,
                input: Input::default(),
                last_edit: 0,
                input_tick: self.world.tick(),
            },
        );
        Ok((snap, baseline))
    }
    pub fn leave(&mut self, key: &Id) {
        if let Some(p) = self.members.remove(key) {
            self.away.insert(*key, p.member.record());
        }
    }
    pub fn input(&mut self, key: &Id, input: Input) -> Result<()> {
        ensure!(
            input.walk.abs_diff(0) <= 1
                && input.swim.abs_diff(0) <= 1
                && input.select.is_none_or(|s| s < 7),
            "Invalid player input"
        );
        let p = self.members.get_mut(key).context("Player left")?;
        p.input = input;
        p.input_tick = self.world.tick();
        Ok(())
    }
    pub fn step(&mut self) {
        self.world.step_terrain();
        // Stable key order resolves simultaneous edits against the already-depleted terrain.
        let occupied: std::collections::HashSet<_> = self
            .members
            .values()
            .filter_map(|p| match p.input.edit {
                Some(Edit::Place(x, y))
                    if self
                        .members
                        .values()
                        .any(|other| other.member.occupies(x, y)) =>
                {
                    Some((x, y))
                }
                _ => None,
            })
            .collect();
        for p in self.members.values_mut() {
            let input = if self.world.tick().saturating_sub(p.input_tick) > 20 {
                Input::default()
            } else {
                std::mem::take(&mut p.input)
            };
            if let Some(slot) = input.select {
                p.member.select(slot);
            }
            if let Some(edit) = input.edit
                && (p.last_edit == 0 || self.world.tick().saturating_sub(p.last_edit) >= 4)
            {
                match edit {
                    Edit::Mine(x, y) => {
                        p.member.mine(&mut self.world, x, y);
                    }
                    Edit::Place(x, y) => {
                        if !occupied.contains(&(x, y)) {
                            p.member.place(&mut self.world, x, y);
                        }
                    }
                }
                p.last_edit = self.world.tick();
            }
            p.member.step(
                &self.world,
                Movement {
                    walk: input.walk.into(),
                    swim: input.swim.into(),
                    jump: input.jump,
                },
            );
            // Keep a recently received movement sample for clients on slower links.
            p.input.walk = input.walk;
            p.input.swim = input.swim;
            p.input.jump = input.jump;
        }
    }
    pub fn frame(&self, key: &Id, base: &mut Baseline) -> Result<Frame> {
        let member = self.members.get(key).context("Player left")?;
        let mut changes = vec![];
        for (i, (&cell, &heat)) in self
            .world
            .materials()
            .iter()
            .zip(self.world.heat())
            .enumerate()
        {
            if base.cells[i] != cell || base.heat[i] != heat {
                changes.push((i as u32, cell, heat));
                base.cells[i] = cell;
                base.heat[i] = heat;
            }
        }
        let peers = self
            .members
            .iter()
            .filter(|(id, _)| *id != key)
            .map(|(_, p)| {
                let (x, y) = p.member.position();
                Peer {
                    name: p.name.clone(),
                    x,
                    y,
                }
            })
            .collect();
        Ok(Frame {
            tick: self.world.tick(),
            record: member.member.record(),
            changes,
            peers,
        })
    }
}
