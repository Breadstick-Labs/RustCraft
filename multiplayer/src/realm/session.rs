//! In-process adapter. Only this handle can issue owner commands. The
//! transport accepts Input, never an owner bit, player state or a position.
use super::simulation::Tick;
use super::*;
use std::collections::VecDeque;

const HISTORY: usize = 64;
pub(super) const OWNER: Id = [0; 32];

pub struct LocalSession {
    pub(super) simulation: Simulation,
    history: VecDeque<Tick>,
}

/// Keep a cursor per consumer. A new consumer starts from a complete view.
#[derive(Default)]
pub struct Cursor(Option<(u64, u64)>);

pub struct Updates<'a> {
    pub tick: u64,
    pub baseline: bool,
    pub world: &'a World,
    pub life: &'a Life,
    pub player: &'a Player,
    pub explorer: &'a Explorer,
    pub events: std::iter::Skip<std::collections::vec_deque::Iter<'a, Tick>>,
}

impl LocalSession {
    /// Adopt a loaded avatar without running the guest spawn or login path.
    pub fn new(mut simulation: Simulation, player: Player, explorer: Explorer) -> Result<Self> {
        ensure!(
            simulation.online.is_empty() && simulation.explorers.is_empty(),
            "Expected a private simulation"
        );
        ensure!(
            explorer.mode == simulation.mode && player.slot < 9,
            "Invalid saved owner"
        );
        simulation.online.insert(
            OWNER,
            Connected::new("Owner".into(), player, simulation.tick),
        );
        simulation.online.get_mut(&OWNER).unwrap().logic_access = true;
        simulation.explorers.insert(OWNER, explorer);
        Ok(Self {
            simulation,
            history: VecDeque::new(),
        })
    }

    pub fn submit(&mut self, input: Input) -> Result<u64> {
        self.simulation
            .submit(&OWNER, input)
            .map(|(sequence, _)| sequence)
    }

    /// Drop stale actions on focus loss without relocating the owner or
    /// resetting the acknowledged sequence.
    pub fn suspend(&mut self) {
        let p = self.simulation.online.get_mut(&OWNER).unwrap();
        let inbox = p.inbox.get_mut().expect("player inbox");
        // A draw can change aim or selection after the last committed tick.
        p.input = inbox.pending.suspend();
        inbox.wake_requested = false;
    }

    pub fn advance(&mut self) -> &Tick {
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(self.simulation.advance());
        self.history.back().unwrap()
    }

    pub fn read(&self, cursor: &mut Cursor) -> Updates<'_> {
        let s = &self.simulation;
        let explorer = &s.explorers[&OWNER];
        let layer = &s.layers[&explorer.journey.dimension];
        // Even a round trip between reads invalidates old-world cues.
        let epoch = s.online[&OWNER].resolved.epoch;
        let lag = cursor
            .0
            .replace((epoch, s.tick))
            .filter(|&(e, _)| e == epoch)
            .map(|(_, t)| s.tick.wrapping_sub(t));
        let baseline = lag.is_none_or(|n| n > self.history.len() as u64);
        let count = if baseline { 0 } else { lag.unwrap() as usize };
        Updates {
            tick: s.tick,
            baseline,
            world: &layer.world,
            life: &layer.life,
            player: &s.online[&OWNER].player,
            explorer,
            events: self.history.iter().skip(self.history.len() - count),
        }
    }

    /// Administrative commands are capabilities of the local handle. Remote
    /// operators enter the same methods after the host's permission check.
    pub fn configure(&mut self, options: RuleOptions) -> Result<()> {
        ensure!(
            options.sleep_percentage.is_none_or(|n| n <= 100),
            "Invalid sleep percentage"
        );
        self.simulation.configure(options);
        Ok(())
    }

    pub fn teleport_to(&mut self, target: Id) -> Result<()> {
        self.simulation.teleport_to(OWNER, target)
    }

    pub fn give(&mut self, item: rustcraft_survival::Stack) -> Result<String> {
        self.simulation.give(OWNER, item)
    }
}

#[derive(Clone, Copy, Default)]
pub struct RuleOptions {
    pub difficulty: Option<rustcraft_survival::Difficulty>,
    pub spawn_animals: Option<bool>,
    pub spawn_monsters: Option<bool>,
    pub water_source_conversion: Option<bool>,
    pub lava_source_conversion: Option<bool>,
    pub pvp: Option<bool>,
    pub natural_regeneration: Option<bool>,
    pub show_advancement_messages: Option<bool>,
    pub advance_time: Option<bool>,
    pub sleep_percentage: Option<u8>,
}
impl RuleOptions {
    pub(crate) fn apply(self, rules: &mut rustcraft_survival::rules::ServerRules) {
        if let Some(v) = self.difficulty {
            rules.difficulty = v;
        }
        if let Some(v) = self.spawn_animals {
            rules.spawn_animals = v;
        }
        if let Some(v) = self.spawn_monsters {
            rules.spawn_monsters = v;
        }
        if let Some(v) = self.natural_regeneration {
            rules.natural_regeneration = v;
        }
        if let Some(v) = self.show_advancement_messages {
            rules.show_advancement_messages = v;
        }
        if let Some(v) = self.advance_time {
            rules.advance_time = v;
        }
        if let Some(v) = self.sleep_percentage {
            rules.sleep_percentage = v;
        }
        if let Some(v) = self.water_source_conversion {
            rules.water_source_conversion = v;
        }
        if let Some(v) = self.lava_source_conversion {
            rules.lava_source_conversion = v;
        }
        if let Some(v) = self.pvp {
            rules.pvp = v;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{Stack, progress::Mode};
    use rustcraft_voxel::Generator;

    fn local(mode: Mode) -> Result<LocalSession> {
        let mut s = Simulation::new(12, Generator::CURRENT, mode)?;
        let player = Player::at_spawn(&mut s.layers.get_mut(&Dimension::Overworld).unwrap().world);
        let mut actor = Explorer::default();
        actor.mode = mode;
        LocalSession::new(s, player, actor)
    }

    #[test]
    fn respawn_discards_queued_input_and_rebases_slow_readers() -> Result<()> {
        let mut session = local(Mode::Survival)?;
        let mut cursor = Cursor::default();
        session.read(&mut cursor);
        session
            .simulation
            .explorers
            .get_mut(&OWNER)
            .unwrap()
            .vitals
            .health = 0;
        session.advance();
        for command in [Command::Respawn, Command::Inventory] {
            session.submit(Input {
                command: Some(command),
                ..Default::default()
            })?;
        }
        session.advance();
        let update = session.read(&mut cursor);
        assert!(update.explorer.vitals.health > 0);
        assert!(update.baseline && update.events.count() == 0);
        assert!(
            session
                .advance()
                .actions
                .iter()
                .all(|a| !matches!(a.command, Some(Command::Inventory)))
        );
        assert!(!session.read(&mut cursor).baseline);
        Ok(())
    }

    #[test]
    fn operator_blocks_host_and_owner_validate_grants_before_insertion() -> Result<()> {
        for mode in [Mode::Survival, Mode::Creative] {
            let mut owner = local(mode)?;
            let mut host = Simulation::new(12, Generator::CURRENT, mode)?;
            let id = [7; 32];
            host.join(id, "test".into(), 1)?;
            for gift in [
                Stack::one(4389),
                Stack {
                    meta: 1,
                    ..Stack::one(4390)
                },
                Stack::one(4391),
            ] {
                owner.give(gift)?;
                host.give(id, gift)?;
                for invalid in [
                    Stack { count: 0, ..gift },
                    Stack { count: 65, ..gift },
                    Stack { meta: 17, ..gift },
                    Stack {
                        meta: u64::MAX,
                        ..gift
                    },
                ] {
                    assert!(owner.give(invalid).is_err());
                    assert!(host.give(id, invalid).is_err());
                }
            }
            assert_eq!(
                postcard::to_allocvec(&owner.simulation.explorers[&OWNER].pack)?,
                postcard::to_allocvec(&host.explorers[&id].pack)?
            );
        }
        Ok(())
    }

    #[test]
    fn host_and_owner_validate_the_same_requests() -> Result<()> {
        for mode in [Mode::Creative, Mode::Survival] {
            let mut owner = local(mode)?;
            let mut host = Simulation::new(12, Generator::CURRENT, mode)?;
            let id = [7; 32];
            host.join(id, "test".into(), 1)?;
            let mut cursor = Cursor::default();
            let initial = owner.read(&mut cursor);
            assert!(initial.baseline && initial.tick == 0);
            let pack = postcard::to_allocvec(&initial.explorer.pack)?;
            let feet = initial.player.feet;
            for invalid in [
                Input {
                    slot: 9,
                    ..Default::default()
                },
                Input {
                    movement: [0, 2],
                    ..Default::default()
                },
                Input {
                    yaw: f32::NAN,
                    ..Default::default()
                },
            ] {
                assert!(owner.submit(invalid).is_err() && host.input(&id, invalid).is_err());
            }
            assert!(owner.teleport_to(id).is_err());
            assert!(owner.give(Stack::one(u16::MAX)).is_err());
            assert!(
                owner
                    .configure(RuleOptions {
                        sleep_percentage: Some(101),
                        pvp: Some(true),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(owner.read(&mut cursor).player.feet, feet);
            for (i, input) in [
                Input {
                    command: Some(Command::Inventory),
                    ..Default::default()
                },
                Input {
                    edit: Some(Edit::Place([1000, 120, 1000])),
                    ..Default::default()
                },
                Input {
                    command: Some(Command::CreativeSlot(0)),
                    ..Default::default()
                },
                Input {
                    command: Some(Command::Close),
                    ..Default::default()
                },
            ]
            .into_iter()
            .enumerate()
            {
                let seq = owner.submit(input)?;
                assert_eq!(seq, i as u64 + 1);
                host.input(&id, input)?;
                host.step();
                owner.advance();
                let mut update = owner.read(&mut cursor);
                let tick = update.events.next().unwrap();
                assert_eq!(tick.players[0].sequence, seq);
                assert_eq!(tick.actions[0].sequence, seq);
                assert!(tick.actions[0].changed.is_none());
                let actual = postcard::to_allocvec(&update.explorer.pack)?;
                assert_eq!(actual, postcard::to_allocvec(&host.explorers[&id].pack)?);
                if mode == Mode::Survival {
                    assert_eq!(actual, pack);
                }
                if mode == Mode::Creative && i == 2 {
                    assert_ne!(actual, pack);
                }
                assert_eq!(host.online[&id].player.feet, update.player.feet);
                assert_eq!(update.world.edited_positions().count(), 0);
                assert_eq!(owner.read(&mut cursor).events.count(), 0);
            }
        }
        Ok(())
    }

    #[test]
    fn suspend_discards_actions_and_slow_readers_restart_without_stale_effects() -> Result<()> {
        let mut owner = local(Mode::Survival)?;
        let mut cursor = Cursor::default();
        assert!(owner.read(&mut cursor).baseline);
        owner.submit(Input {
            command: Some(Command::Inventory),
            ..Default::default()
        })?;
        owner.submit(Input {
            yaw: 1.25,
            pitch: -0.25,
            slot: 4,
            jump: true,
            ..Default::default()
        })?;
        owner.suspend();
        for _ in 0..=HISTORY {
            owner.advance();
        }
        let snapshot = owner.read(&mut cursor);
        assert!(snapshot.baseline && snapshot.events.count() == 0);
        assert_eq!(snapshot.player.yaw, 1.25);
        assert_eq!(snapshot.player.pitch, -0.25);
        assert_eq!(snapshot.player.slot, 4);
        assert!(matches!(snapshot.explorer.station, Station::Closed));
        assert_eq!(
            owner.submit(Input {
                command: Some(Command::Inventory),
                ..Default::default()
            })?,
            3
        );
        owner.advance();
        let update = owner.read(&mut cursor);
        assert!(!update.baseline);
        assert_eq!(update.events.count(), 1);
        Ok(())
    }
}
