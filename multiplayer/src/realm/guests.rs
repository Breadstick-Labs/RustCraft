//! Durable membership of an embedded world. Keys authenticate people.
//! Numeric references belong to the world and are never derived from a key.
use super::{embedded::Embedded, session::OWNER, *};
use rustcraft_survival::progress::Mode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Serialize, Deserialize)]
pub struct Guest {
    pub key: Id,
    pub player: Player,
    pub explorer: Explorer,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Guests {
    pub tick: u64,
    pub records: Vec<Guest>,
    pub banned: BTreeSet<Id>,
}

impl Guests {
    pub fn validate(&self, owner: &Explorer) -> Result<()> {
        ensure!(
            owner.mode != Mode::Hardcore,
            "Hardcore worlds cannot be shared"
        );
        ensure!(
            self.records.len() < 65536 && !self.banned.contains(&OWNER),
            "Invalid guest list"
        );
        let mut keys = BTreeSet::from([OWNER]);
        let mut ids = BTreeSet::from([0, owner.owner]);
        for guest in &self.records {
            ensure!(
                keys.insert(guest.key) && ids.insert(guest.explorer.owner),
                "Duplicate guest identity"
            );
            ensure!(
                guest.player.valid() && guest.explorer.mode == owner.mode,
                "Invalid saved guest"
            );
        }
        Ok(())
    }
}

impl Embedded {
    pub fn start_sharing(
        &mut self,
        folder: &std::path::Path,
        bind: std::net::SocketAddr,
        capacity: u32,
        skin: Vec<u8>,
    ) -> Result<()> {
        self.start_lan_sharing(folder, bind, capacity, skin, true)
    }

    /// A code-free invitation is opt-in for this listener only.
    pub fn start_lan_sharing(
        &mut self,
        folder: &std::path::Path,
        bind: std::net::SocketAddr,
        capacity: u32,
        skin: Vec<u8>,
        require_code: bool,
    ) -> Result<()> {
        ensure!(self.sharing.is_none(), "Already sharing");
        ensure!(
            self.local.simulation.mode != Mode::Hardcore,
            "Hardcore worlds cannot be shared"
        );
        self.sharing = Some(crate::host::sharing::Sharing::start(
            folder,
            bind,
            capacity,
            OWNER,
            require_code,
        )?);
        self.local.simulation.set_skin(OWNER, skin);
        Ok(())
    }

    pub fn sharing(&self) -> Option<&crate::host::sharing::Sharing> {
        self.sharing.as_ref()
    }
    pub fn chat(&mut self, text: &str) -> bool {
        let tick = self.tick();
        if let Some(s) = &mut self.sharing {
            s.message(OWNER, text, tick);
            true
        } else {
            false
        }
    }
    pub fn messages(&mut self) -> Vec<String> {
        self.sharing
            .as_mut()
            .map(|s| s.messages(&OWNER))
            .unwrap_or_default()
    }
    pub fn rotate_invite(&mut self) {
        if let Some(s) = &mut self.sharing {
            s.rotate();
        }
    }
    pub fn remove_guest(&mut self, key: Id, ban: bool) {
        if let Some(s) = &mut self.sharing
            && s.disconnect(&key)
            && ban
        {
            self.banned.insert(key);
        }
    }
    pub fn take_peers(&mut self) -> Vec<Peer> {
        self.sharing
            .as_mut()
            .map(|s| std::mem::take(&mut s.peers))
            .unwrap_or_default()
    }

    pub fn tick(&self) -> u64 {
        self.local.simulation.tick
    }

    pub fn restore_guests(&mut self, owner: &Explorer, saved: &Guests) -> Result<()> {
        saved.validate(owner)?;
        let sim = &mut self.local.simulation;
        ensure!(
            sim.online.len() == 1 && sim.explorers.len() == 1,
            "Session already populated"
        );
        sim.tick = saved.tick;
        self.banned.clone_from(&saved.banned);
        for guest in &saved.records {
            sim.explorers.insert(guest.key, guest.explorer.clone());
            sim.offline.insert(guest.key, guest.player);
        }
        Ok(())
    }

    // Snapshot on the same thread as the tick. The writer owns this copy.
    pub fn checkpoint_guests(&self, saved: &mut Guests) {
        let sim = &self.local.simulation;
        saved.tick = sim.tick;
        saved.banned.clone_from(&self.banned);
        saved.records = sim
            .explorers
            .iter()
            .filter(|(id, _)| **id != OWNER)
            .map(|(&key, explorer)| {
                let player = sim
                    .online
                    .get(&key)
                    .map(|p| p.player)
                    .unwrap_or_else(|| sim.offline[&key]);
                Guest {
                    key,
                    player,
                    explorer: explorer.clone(),
                }
            })
            .collect();
    }
}

impl Simulation {
    pub(crate) fn tick_number(&self) -> u64 {
        self.tick
    }

    pub(crate) fn admit_guest(
        &mut self,
        key: Id,
        name: String,
        capacity: u32,
    ) -> Result<(Arrival, Baseline)> {
        ensure!(
            self.mode != Mode::Hardcore,
            "Hardcore worlds cannot be shared"
        );
        ensure!(
            key != OWNER && self.online.contains_key(&OWNER),
            "Invalid guest key or missing owner"
        );
        ensure!(self.count() < capacity, "World full");
        self.join_with_owner(key, name, capacity, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        client::{Client, Target},
        identity,
    };
    use rustcraft_survival::Stack;
    use rustcraft_voxel::Generator;
    use std::time::Duration;

    fn prepare_first_tame(sim: &mut Simulation) -> Result<()> {
        use rustcraft_survival::life::{Body, Creature};
        use rustcraft_voxel::Block;
        let layer = sim.layers.get_mut(&Dimension::Overworld).unwrap();
        let life = &mut layer.life;
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let feet = [0.5, 116., 0.5];
        sim.online.get_mut(&OWNER).unwrap().player.relocate(feet);
        for z in -3..=1 {
            layer.world.set(0, 115, z, Block::Stone);
            for y in 116..=119 {
                layer.world.set(0, y, z, Block::Air);
            }
        }
        life.entity([0.5, 116., -1.5], Body::Creature(Creature::Wolf), 8);
        // At this moment the tame succeeds and the private world's
        // time-based ID would be 1, already used by the guest.
        life.time = (49311 ^ life.entities.last().unwrap().id) - 1;
        sim.explorers.get_mut(&OWNER).unwrap().pack.items.belt[0] = Some(Stack::one(352));
        sim.input(
            &OWNER,
            Input {
                pitch: -0.4,
                command: Some(Command::Use),
                ..Default::default()
            },
        )
    }

    #[test]
    fn first_tame_cannot_claim_an_online_or_saved_guests_credit() -> Result<()> {
        use rustcraft_survival::progress::Goal;
        for (at_hit, at_delivery) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut sim = Simulation::new(91, Generator::CURRENT, Mode::Survival)?;
            let player =
                Player::at_spawn(&mut sim.layers.get_mut(&Dimension::Overworld).unwrap().world);
            let mut local =
                super::super::session::LocalSession::new(sim, player, Explorer::default())?;
            let sim = &mut local.simulation;
            let guest = [1; 32];
            sim.admit_guest(guest, "Visitor".into(), 2)?;
            assert_eq!(sim.explorers[&guest].owner, 1);
            if !at_hit {
                sim.leave(&guest);
            }
            sim.step();
            // Admission cannot revoke the host's active riding, fishing or
            // lead tickets. A later guest must skip the reserved number.
            assert_eq!(sim.explorers[&OWNER].owner, 0);
            let reserved = sim.explorers[&OWNER].reserved_owner.unwrap();
            let later = [2; 32];
            sim.admit_guest(later, "Later".into(), 3)?;
            assert_ne!(sim.explorers[&later].owner, reserved);
            sim.leave(&later);

            prepare_first_tame(sim)?;
            let feet = sim.online[&OWNER].player.feet;
            let life = &mut sim.layers.get_mut(&Dimension::Overworld).unwrap().life;
            let mut victim = Explorer::default();
            victim.owner = 9;
            assert!(life.hit_player_from(&mut victim, feet, 50, false, Some(1)));
            // A saved owner ID alone cannot identify a live attacker.
            // Credit queued for a real attacker cannot pass to the host.
            assert_eq!(victim.journal.has(Goal::Adventure), at_hit);
            assert_eq!(life.has_pending_progress(), at_hit);
            if !at_hit && at_delivery {
                sim.admit_guest(guest, "Visitor".into(), 2)?;
            } else if at_hit && !at_delivery {
                sim.leave(&guest);
            }
            sim.step();
            let host = &sim.explorers[&OWNER];
            assert!(host.journal.has(Goal::Tame));
            assert_eq!(host.owner, reserved);
            assert!(host.reserved_owner.is_none());
            assert_ne!(host.owner, 0);
            assert_ne!(host.owner, sim.explorers[&guest].owner);
            assert!(!host.journal.has(Goal::Adventure));
            let visitor = &sim.explorers[&guest];
            assert_eq!(visitor.journal.has(Goal::Adventure), at_hit && at_delivery);
            assert!(!visitor.journal.has(Goal::Tame));
            assert!(
                !sim.layers[&Dimension::Overworld]
                    .life
                    .has_pending_progress()
            );
        }
        Ok(())
    }

    #[test]
    fn a_first_tame_keeps_live_credit_for_a_fuse_on_a_later_layers_turn() -> Result<()> {
        use rustcraft_survival::{
            life::{Body, Creature},
            progress::Goal,
        };
        use rustcraft_voxel::Block;
        let mut sim = Simulation::new(91, Generator::CURRENT, Mode::Survival)?;
        let player =
            Player::at_spawn(&mut sim.layers.get_mut(&Dimension::Overworld).unwrap().world);
        let mut local = super::super::session::LocalSession::new(sim, player, Explorer::default())?;
        let sim = &mut local.simulation;
        let guest = [1; 32];
        sim.admit_guest(guest, "Visitor".into(), 2)?;
        sim.explorers.get_mut(&guest).unwrap().journey.dimension = Dimension::Nether;
        sim.online
            .get_mut(&guest)
            .unwrap()
            .player
            .relocate([12.5, 116., 0.5]);
        let under = sim.layers.get_mut(&Dimension::Nether).unwrap();
        let at = [0, 116, 0];
        under.world.set(0, 116, 0, Block::Tnt);
        under.world.set(0, 117, 0, Block::Air);
        under.world.set(1, 116, 0, Block::Air);
        under.world.set(1, 117, 0, Block::Air);
        assert!(
            under
                .life
                .machines
                .prime_from(&mut under.world, at, under.life.time, Some(0))
        );
        under.life.time += 79;
        under
            .life
            .entity([1.5, 116., 0.5], Body::Creature(Creature::Zombie), 1);
        prepare_first_tame(sim)?;
        sim.step();
        let host = &sim.explorers[&OWNER];
        assert_ne!(host.owner, 0);
        assert!(host.journal.has(Goal::Tame));
        assert!(host.journal.has(Goal::Enemy));
        assert!(!sim.explorers[&guest].journal.has(Goal::Enemy));
        Ok(())
    }

    #[test]
    fn duplicate_names_and_prefixes_cannot_claim_a_saved_owner() -> Result<()> {
        let mut sim = Simulation::new(91, Generator::CURRENT, Mode::Survival)?;
        let mut owner = Explorer::default();
        owner.owner = 1;
        let player =
            Player::at_spawn(&mut sim.layers.get_mut(&Dimension::Overworld).unwrap().world);
        let mut local = super::super::session::LocalSession::new(sim, player, owner)?;
        let sim = &mut local.simulation;
        let a = [1; 32];
        let mut b = a;
        b[31] = 2;
        for key in [a, b] {
            sim.admit_guest(key, "Twin".into(), 3)?;
        }
        assert_eq!(sim.explorers[&OWNER].owner, 1);
        assert_eq!(sim.explorers[&a].owner, 2);
        assert_eq!(sim.explorers[&b].owner, 3);
        sim.explorers.get_mut(&a).unwrap().pack.items.belt[1] = Some(Stack::one(264));
        sim.leave(&a);
        assert!(sim.admit_guest(b, "Other".into(), 4).is_err());
        assert!(sim.admit_guest(OWNER, "Twin".into(), 4).is_err());
        sim.admit_guest(a, "New name".into(), 3)?;
        assert_eq!(sim.explorers[&a].pack.items.belt[1], Some(Stack::one(264)));
        assert_ne!(sim.explorers[&b].pack.items.belt[1], Some(Stack::one(264)));
        Ok(())
    }

    async fn drive<T>(
        slot: &mut embedded::SlotState<'_>,
        driver: &mut Embedded,
        f: impl Future<Output = T>,
    ) -> T {
        tokio::pin!(f);
        let mut timer = tokio::time::interval(Duration::from_millis(15));
        loop {
            tokio::select! {
                result=&mut f=>return result,
                _=timer.tick()=>{slot.advance(driver);}
            }
        }
    }

    #[tokio::test]
    async fn real_guests_share_a_running_slot_and_cannot_reuse_credentials() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let mut world = World::new(91);
        let mut player = Player::at_spawn(&mut world);
        let mut slot = embedded::SlotState {
            world: &mut world,
            player: &mut player,
            explorer: &mut Explorer::default(),
            life: &mut Life::default(),
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        slot.explorer.owner = 716;
        slot.explorer.pack.items.belt[5] = Some(Stack::one(264));
        let mut driver = slot.open()?;
        use rustcraft_survival::progress::Goal;
        assert!(slot.explorer.journal.has(Goal::Diamonds));
        slot.advance(&mut driver);
        let host = dir.join("host");
        let busy = std::net::UdpSocket::bind("127.0.0.1:0")?;
        assert!(
            driver
                .start_sharing(&host, busy.local_addr()?, 3, vec![])
                .is_err()
        );
        assert!(
            driver
                .start_sharing(&host, "0.0.0.0:0".parse()?, 3, vec![])
                .is_err()
        );
        assert!(driver.sharing().is_none());
        let bind = "127.0.0.1:0".parse()?;
        let before = (driver.tick(), slot.player.feet);
        driver.start_sharing(&host, bind, 3, vec![])?;
        assert_eq!(before, (driver.tick(), slot.player.feet));
        let invite = driver.sharing().unwrap().invitation();
        let pin = invite.fingerprint;
        let target = Target::direct(invite.address, invite.code.clone());
        let a = dir.join("a");
        let b = dir.join("b");
        let key = identity::player_key(&a)?.verifying_key().to_bytes();
        // An incompatible peer must fail on the network task itself, before
        // the owner ticks the world or allocates a guest.
        for version in [
            crate::PROTOCOL - 1,
            crate::wire::COMPACT_PROTOCOL ^ (1 << 8),
            crate::wire::AGENT_PROTOCOL,
        ] {
            let (_, rejection) = Client::connect_version(target.clone(), &a, version).await?;
            assert!(
                matches!(rejection, crate::Welcome::Rejected(reason) if reason.contains("version mismatch"))
            );
        }
        assert_eq!(driver.sharing().unwrap().guests().count(), 0);
        assert_eq!(before, (driver.tick(), slot.player.feet));
        assert!(!target.code.is_empty());
        for code in ["", "wrong"] {
            let bad = Target::direct(target.address, code.into());
            assert!(
                drive(&mut slot, &mut driver, Client::connect(bad, "Twin", &a))
                    .await
                    .is_err()
            );
        }
        let (mut first, _) = drive(
            &mut slot,
            &mut driver,
            Client::connect(target.clone(), "Twin", &a),
        )
        .await?;
        assert!(
            drive(
                &mut slot,
                &mut driver,
                Client::connect(target.clone(), "Duplicate", &a)
            )
            .await
            .is_err()
        );
        let (mut second, _) = drive(
            &mut slot,
            &mut driver,
            Client::connect(target.clone(), "Twin", &b),
        )
        .await?;
        let (one, two) = drive(&mut slot, &mut driver, async {
            tokio::join!(
                first.exchange(Input::default()),
                second.exchange(Input::default())
            )
        })
        .await;
        let one = one?;
        assert_eq!(one.peers.len(), 2);
        assert_eq!(two?.peers.len(), 2);
        assert_eq!(driver.take_peers().len(), 2);
        assert!(
            drive(
                &mut slot,
                &mut driver,
                Client::connect(target.clone(), "Full", &dir.join("third"))
            )
            .await
            .is_err()
        );
        assert_eq!(
            driver.messages(),
            ["Owner joined", "Twin joined", "Twin joined"]
        );
        assert!(driver.chat("hello"));
        assert_eq!(driver.messages(), ["<Owner> hello"]);
        assert!(driver.messages().is_empty());
        slot.explorer.journal.award(Goal::CureVillager);
        slot.advance(&mut driver);
        let message = format!("Goal reached · Owner · {}", Goal::CureVillager.title());
        assert_eq!(driver.messages(), [message.as_str()]);
        assert!(driver.chat("/give @s 4390:8"));
        assert!(
            driver
                .messages()
                .iter()
                .any(|line| line.contains("Operator permission required"))
        );
        assert!(driver.chat("/help"));
        let help = driver.messages();
        assert!(
            help.iter()
                .any(|line| line.contains("/tell") && !line.contains("/give"))
        );
        assert!(driver.chat("/w Twin ambiguous"));
        assert!(
            driver
                .messages()
                .iter()
                .any(|line| line.contains("Multiple players"))
        );
        let reply = drive(
            &mut slot,
            &mut driver,
            first.exchange_chat(Input::default(), Some("/stop".into())),
        )
        .await?;
        assert_eq!(
            reply.chat.iter().filter(|s| *s == "<Owner> hello").count(),
            1
        );
        assert_eq!(reply.chat.iter().filter(|s| **s == message).count(), 1);
        assert!(!reply.explorer.journal.has(Goal::CureVillager));
        assert!(
            !reply
                .chat
                .iter()
                .any(|s| s.contains("ambiguous") || s.contains("@s"))
        );
        assert!(
            reply
                .chat
                .iter()
                .any(|line| line.contains("Operator permission required"))
        );
        let private = drive(
            &mut slot,
            &mut driver,
            first.exchange_chat(Input::default(), Some("/msg Owner found ore".into())),
        )
        .await?;
        assert_eq!(private.chat, ["To Owner: found ore"]);
        assert_eq!(driver.messages(), ["From Twin: found ore"]);
        let witness = drive(&mut slot, &mut driver, second.exchange(Input::default())).await?;
        assert_eq!(witness.chat.iter().filter(|s| **s == message).count(), 1);
        assert_eq!(
            witness
                .chat
                .iter()
                .filter(|s| *s == "<Owner> hello")
                .count(),
            1
        );
        assert!(
            !witness
                .chat
                .iter()
                .any(|s| s.contains("ambiguous") || s.contains("ore"))
        );
        driver.rotate_invite();
        let later = drive(&mut slot, &mut driver, first.exchange(Input::default())).await?;
        assert!(later.tick > one.tick);
        driver.remove_guest(key, false);
        drive(
            &mut slot,
            &mut driver,
            tokio::time::sleep(Duration::from_millis(60)),
        )
        .await;
        assert!(
            drive(&mut slot, &mut driver, Client::connect(target, "Twin", &a))
                .await
                .is_err()
        );
        let invite = driver.sharing().unwrap().invitation();
        let fresh = Target::direct(invite.address, invite.code.clone());
        let (mut replacement, _) = drive(
            &mut slot,
            &mut driver,
            Client::connect(fresh.clone(), "Twin", &a),
        )
        .await?;
        let joined = drive(
            &mut slot,
            &mut driver,
            replacement.exchange(Input::default()),
        )
        .await?;
        assert_eq!(joined.chat, ["Twin joined"]);
        driver.remove_guest(key, true);
        slot.advance(&mut driver);
        let mut saved = Guests::default();
        driver.checkpoint_guests(&mut saved);
        let frozen = saved.tick;
        assert_eq!(saved.records.len(), 2);
        assert!(saved.banned.contains(&key));
        slot.stop_sharing(&mut driver);
        slot.stop_sharing(&mut driver);
        assert!(second.exchange(Input::default()).await.is_err());
        assert!(driver.sharing().is_none());
        assert_eq!(driver.tick(), frozen);
        assert_eq!(slot.explorer.owner, 716);
        assert_eq!(slot.explorer.pack.items.belt[5], Some(Stack::one(264)));
        driver.checkpoint_guests(&mut saved);
        let mut driver = slot.open()?;
        driver.restore_guests(slot.explorer, &saved)?;
        driver.start_sharing(&host, bind, 3, vec![])?;
        let invite = driver.sharing().unwrap().invitation();
        assert_eq!(pin, invite.fingerprint);
        assert_ne!(fresh.code, invite.code);
        let next = Target::direct(invite.address, invite.code.clone());
        assert_eq!(driver.messages(), ["Owner joined"]);
        assert!(
            drive(
                &mut slot,
                &mut driver,
                Client::connect(next.clone(), "Other", &a)
            )
            .await
            .is_err()
        );
        let (_third, arrival) =
            drive(&mut slot, &mut driver, Client::connect(next, "Twin", &b)).await?;
        assert!(arrival.tick >= frozen);
        assert_eq!(driver.sharing().unwrap().guests().count(), 1);
        slot.stop_sharing(&mut driver);
        // A code-free listener has the same host identity, guest bans and
        // capacity limits. Stopping it must not change the default policy.
        driver.start_lan_sharing(&host, bind, 2, vec![], false)?;
        let invite = driver.sharing().unwrap().invitation();
        assert!(invite.code.is_empty());
        assert_eq!(pin, invite.fingerprint);
        let open = Target::direct(invite.address, String::new());
        assert!(
            drive(
                &mut slot,
                &mut driver,
                Client::connect(open.clone(), "Banned", &a)
            )
            .await
            .is_err()
        );
        let (_guest, _) = drive(
            &mut slot,
            &mut driver,
            Client::connect(open.clone(), "Twin", &b),
        )
        .await?;
        assert!(
            drive(
                &mut slot,
                &mut driver,
                Client::connect(open, "Full", &dir.join("third"))
            )
            .await
            .is_err()
        );
        assert_eq!(driver.sharing().unwrap().guests().count(), 1);
        slot.stop_sharing(&mut driver);
        driver.start_sharing(&host, bind, 2, vec![])?;
        assert!(!driver.sharing().unwrap().invitation().code.is_empty());
        slot.stop_sharing(&mut driver);
        slot.explorer.mode = Mode::Hardcore;
        assert!(slot.open()?.start_sharing(&host, bind, 3, vec![]).is_err());
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn large_world_admission_is_independent_of_the_visible_roster() -> Result<()> {
    let mut sim = Simulation::new(91, rustcraft_voxel::Generator::CURRENT, Mode::Creative)?;
    let (_, mut baseline) = sim.join(OWNER, "Owner".into(), crate::MAX_PLAYERS)?;
    let spawn = sim.online[&OWNER].player.feet;
    for i in 1..crate::MAX_PLAYERS {
        let mut key = [1; 32];
        key[..4].copy_from_slice(&i.to_be_bytes());
        sim.admit_guest(key, format!("Guest{i}"), crate::MAX_PLAYERS)?;
        let player = &mut sim.online.get_mut(&key).unwrap().player;
        player.feet = spawn;
        player.feet[0] += if i == crate::MAX_PLAYERS - 1 { 1. } else { 10. };
    }
    assert_eq!(sim.count(), crate::MAX_PLAYERS);
    assert!(
        sim.admit_guest([2; 32], "Overflow".into(), crate::MAX_PLAYERS)
            .is_err()
    );
    let mut key = [1; 32];
    key[..4].copy_from_slice(&(crate::MAX_PLAYERS - 1).to_be_bytes());
    sim.explorers.get_mut(&key).unwrap().swing = 4;
    let skin = vec![7; crate::SKIN_BYTES];
    sim.set_skin(key, skin.clone());
    let remote = sim.frame(&OWNER, &mut baseline)?;
    let local = sim.local_peers(&OWNER, &mut baseline);
    assert_eq!(remote.peers.len(), crate::MAX_PEERS);
    assert_eq!(remote.peers[0].name, "Guest1");
    assert_eq!(
        remote.peers.last().unwrap().name,
        format!("Guest{}", crate::MAX_PLAYERS - 1)
    );
    assert!(
        remote
            .peers
            .iter()
            .map(|p| &p.name)
            .eq(local.iter().map(|p| &p.name))
    );
    let nearest = remote.peers.last().unwrap();
    assert_eq!(nearest.swing, 4);
    assert_eq!(nearest.skin.as_deref(), Some(skin.as_slice()));
    let repeated = local.last().unwrap();
    assert_eq!(repeated.swing, 4);
    assert_eq!(repeated.skin.as_deref(), Some([].as_slice()));
    // The position cache also has to notice changes between ticks.
    sim.leave(&key);
    assert_eq!(
        sim.frame(&OWNER, &mut baseline)?.peers.last().unwrap().name,
        "Guest32"
    );
    sim.admit_guest(key, "Returned".into(), crate::MAX_PLAYERS)?;
    sim.teleport_to(key, OWNER)?;
    assert_eq!(
        sim.frame(&OWNER, &mut baseline)?.peers.last().unwrap().name,
        "Returned"
    );
    sim.online.get_mut(&key).unwrap().player.feet[0] += 512.;
    sim.step();
    assert_eq!(
        sim.frame(&OWNER, &mut baseline)?.peers.last().unwrap().name,
        "Guest32"
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn peer_skin_delivery_recovers_from_departure_rejoin_and_lost_baseline() -> Result<()> {
    let mut sim = Simulation::new(91, rustcraft_voxel::Generator::CURRENT, Mode::Creative)?;
    let (_, mut view) = sim.join(OWNER, "Owner".into(), 2)?;
    let key = [7; 32];
    sim.admit_guest(key, "Guest".into(), 2)?;
    let skin = vec![7; crate::SKIN_BYTES];
    sim.set_skin(key, skin.clone());
    let first = sim.frame(&OWNER, &mut view)?.peers.pop().unwrap();
    assert_eq!(first.skin.as_deref(), Some(skin.as_slice()));
    assert!(
        sim.frame(&OWNER, &mut view)?.peers[0]
            .skin
            .as_ref()
            .unwrap()
            .is_empty()
    );

    // The renderer has already retired this slot. A later occupant needs
    // a complete first sample, even if the visible skin did not change.
    sim.online.get_mut(&key).unwrap().player.feet[0] += 512.;
    assert!(sim.frame(&OWNER, &mut view)?.peers.is_empty());
    sim.teleport_to(key, OWNER)?;
    let returned = sim.frame(&OWNER, &mut view)?.peers.pop().unwrap();
    assert_eq!(returned.session, first.session);
    assert_ne!(returned.epoch, first.epoch);
    assert_eq!(returned.skin.map(|s| s.len()), Some(crate::SKIN_BYTES));

    // No observer frame occurs between disconnect and reconnect.
    sim.leave(&key);
    sim.admit_guest(key, "Guest".into(), 2)?;
    sim.set_skin(key, skin);
    let rejoined = sim.frame(&OWNER, &mut view)?.peers.pop().unwrap();
    assert_ne!(rejoined.session, first.session);
    assert_eq!(rejoined.skin.map(|s| s.len()), Some(crate::SKIN_BYTES));
    view = Baseline::default();
    let restored = sim.frame(&OWNER, &mut view)?.peers.pop().unwrap();
    assert_eq!(restored.session, rejoined.session);
    assert_eq!(restored.skin.map(|s| s.len()), Some(crate::SKIN_BYTES));
    Ok(())
}
