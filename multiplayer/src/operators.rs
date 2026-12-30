use crate::{
    commands::{self, Parsed, Role},
    identity::atomic,
};
use anyhow::{Context, Result, bail, ensure};
use rustcraft_survival::progress::{Completed, Goal};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::{Path, PathBuf},
};

pub(crate) type Id = [u8; 32];
const HISTORY: usize = 64;

#[derive(Clone, Default, Serialize, Deserialize)]
struct Permissions {
    operators: BTreeSet<Id>,
    banned: BTreeSet<Id>,
    allowed: BTreeSet<Id>,
    invite_only: bool,
}

/// Extra startup roles are never written into a world's saved permissions.
/// A ban from either source takes precedence over every other role.
#[derive(Default)]
pub struct StartupPermissions {
    pub operators: BTreeSet<Id>,
    pub banned: BTreeSet<Id>,
    pub allowed: BTreeSet<Id>,
    pub whitelist: Option<bool>,
}

pub(crate) enum Action {
    None,
    Save,
    Stop,
    Kick(Id),
    Advancement(Vec<Id>, rustcraft_survival::life::AchievementEdit),
    Give(Id, rustcraft_survival::Stack),
    Logic(Id, rustcraft_survival::life::logic::Edit),
    Teleport(Id, Id),
    Time(u64),
}

struct Session {
    name: String,
    completed: Option<Completed>,
    messages: VecDeque<String>,
    last_sent: VecDeque<u64>,
    role: Role,
    role_notice: Option<&'static str>,
}

pub(crate) struct Operators {
    path: Option<PathBuf>,
    permissions: Permissions,
    cheats: bool,
    startup: StartupPermissions,
    sessions: BTreeMap<Id, Session>,
}

impl Operators {
    pub(crate) fn private(owner: Id) -> Self {
        // No console or operator grants on a slot. Reuse bounded chat and
        // non-privileged commands. Bans are part of the slot checkpoint.
        let mut chat = Self {
            path: None,
            permissions: Default::default(),
            cheats: false,
            startup: Default::default(),
            sessions: BTreeMap::new(),
        };
        chat.join_as(owner, "Owner".into(), Role::SharedOwner);
        chat
    }
    pub fn open(folder: &Path, startup: StartupPermissions) -> Result<Self> {
        let path = folder.join("operators.rcnet");
        let permissions = if path.try_exists()? {
            postcard::from_bytes(&fs::read(&path)?).context("Invalid server permissions file")?
        } else {
            Permissions::default()
        };
        // Keep older postcard permission files byte-compatible. The absence
        // of a switch preserves the previous server operator capabilities.
        let cheats = match fs::read(folder.join("cheats.rcnet")) {
            Ok(bytes) => match bytes.as_slice() {
                b"on" => true,
                b"off" => false,
                _ => bail!("Invalid server cheats setting"),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            cheats,
            path: Some(path),
            permissions,
            startup,
            sessions: BTreeMap::new(),
        })
    }
    pub(crate) fn is_operator(&self, id: &Id) -> bool {
        self.permissions.operators.contains(id) || self.startup.operators.contains(id)
    }
    pub fn admit(&self, id: &Id) -> Result<()> {
        ensure!(
            !self.permissions.banned.contains(id) && !self.startup.banned.contains(id),
            "This identity is banned"
        );
        ensure!(
            !self
                .startup
                .whitelist
                .unwrap_or(self.permissions.invite_only)
                || self.permissions.allowed.contains(id)
                || self.startup.allowed.contains(id)
                || self.is_operator(id),
            "This server requires an invitation"
        );
        Ok(())
    }
    pub fn player_names(&self) -> Vec<String> {
        self.sessions.values().map(|s| s.name.clone()).collect()
    }
    fn operator_notice(&self) -> &'static str {
        if self.cheats {
            commands::GRANTED
        } else {
            commands::LIMITED
        }
    }

    pub fn joined(&mut self, id: Id, name: String) {
        self.join_as(id, name, Role::Guest);
    }
    fn join_as(&mut self, id: Id, name: String, role: Role) {
        self.sessions.insert(
            id,
            Session {
                name: name.clone(),
                completed: None,
                messages: VecDeque::new(),
                last_sent: VecDeque::new(),
                role,
                role_notice: self.is_operator(&id).then_some(self.operator_notice()),
            },
        );
        self.broadcast(&format!("{name} joined"));
    }
    pub fn restrict_agent(&mut self, id: &Id) {
        if let Some(s) = self.sessions.get_mut(id) {
            s.role = Role::Agent;
            s.role_notice = None;
        }
    }
    pub fn left(&mut self, id: &Id) {
        if let Some(s) = self.sessions.remove(id) {
            self.broadcast(&format!("{} left", s.name));
        }
    }
    fn update(&mut self, change: impl FnOnce(&mut Permissions)) -> Result<()> {
        let mut next = self.permissions.clone();
        change(&mut next);
        atomic(
            self.path.as_deref().context("No server permissions file")?,
            &postcard::to_allocvec(&next)?,
            true,
        )?;
        self.permissions = next;
        Ok(())
    }
    pub fn pending(&self, id: &Id) -> bool {
        self.sessions
            .get(id)
            .is_some_and(|s| s.role_notice.is_some() || !s.messages.is_empty())
    }
    pub fn drained(&mut self, id: &Id) -> Vec<String> {
        self.sessions
            .get_mut(id)
            .map(|s| {
                s.messages
                    .drain(..)
                    .chain(s.role_notice.take().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }
    fn enqueue(session: &mut Session, message: &str) {
        if session.messages.len() == HISTORY {
            session.messages.pop_front();
        }
        session.messages.push_back(message.to_owned());
    }
    pub fn reply(&mut self, id: &Id, message: &str) {
        if let Some(s) = self.sessions.get_mut(id) {
            Self::enqueue(s, message);
        }
    }
    fn broadcast(&mut self, text: &str) {
        for session in self.sessions.values_mut() {
            Self::enqueue(session, text);
        }
    }
    /// Start from the welcome snapshot so nobody hears about a returning
    /// player's history. Only the title of a new public award goes to chat.
    pub(crate) fn observe_achievements(&mut self, id: &Id, now: Completed) {
        let Some(session) = self.sessions.get_mut(id) else {
            return;
        };
        let Some(old) = session.completed.replace(now) else {
            return;
        };
        if old == now || session.role == Role::Agent {
            return;
        }
        let name = session.name.clone();
        for goal in now.since(old) {
            // Keep the three introductory milestones and the original
            // RustCraft-only goals personal, including opening the pack.
            use Goal::*;
            if matches!(
                goal,
                Adventure
                    | Bench
                    | Eat
                    | Pack
                    | Wood
                    | Pick
                    | Furnace
                    | Hoe
                    | Bread
                    | Cake
                    | Fish
                    | Rail
                    | Sword
                    | Leather
                    | Pig
                    | Potion
                    | Dragon
                    | Table
                    | HeavyHit
                    | Library
            ) {
                continue;
            }
            self.broadcast(&format!(
                "{} · {name} · {}",
                goal.kind().notice(),
                goal.title()
            ));
        }
    }
    fn target(&self, query: &str) -> Result<Id> {
        if let Ok(bytes) = hex::decode(query)
            && let Ok(key) = <Id>::try_from(bytes.as_slice())
        {
            return Ok(key);
        }
        let mut found = self
            .sessions
            .iter()
            .filter(|(_, s)| s.name.trim().eq_ignore_ascii_case(query));
        let (id, _) = found
            .next()
            .context("Unknown player. Use an online name or full identity key")?;
        ensure!(
            found.next().is_none(),
            "Multiple players share that name. Use the full identity key from /list"
        );
        Ok(*id)
    }
    // A profile may contain spaces. Never route a private message or an
    // action to the first word of another online player's name.
    fn leading_target<'a>(&self, args: &'a str) -> Result<(Id, &'a str)> {
        let (query, rest) = args.split_once(' ').context("Missing argument")?;
        for session in self.sessions.values() {
            let mut name = session.name.split_whitespace();
            if name
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(query))
            {
                let mut words = rest.split_whitespace();
                let mut suffix = name.peekable();
                ensure!(
                    suffix.peek().is_none()
                        || !suffix.all(|word| words
                            .next()
                            .is_some_and(|arg| arg.eq_ignore_ascii_case(word))),
                    "Ambiguous player name. Use the full identity key from /list"
                );
            }
        }
        Ok((self.target(query)?, rest.trim_start()))
    }
    pub fn run(&mut self, source: Option<Id>, text: &str, tick: u64) -> Result<(Action, String)> {
        ensure!(
            crate::valid_chat_line(text),
            "Chat must fit in 256 bytes on one line"
        );
        let text = text.trim();
        ensure!(!text.is_empty(), "Enter a message");
        let name = if let Some(id) = source {
            let session = self.sessions.get_mut(&id).context("Player is offline")?;
            session
                .last_sent
                .retain(|sent| tick.saturating_sub(*sent) < 40);
            ensure!(session.last_sent.len() < 6, "Chat is moving too quickly");
            session.last_sent.push_back(tick);
            session.name.clone()
        } else {
            "Server".to_owned()
        };
        let command = if source.is_none() {
            text.trim_start_matches('/')
        } else if let Some(cmd) = text.strip_prefix('/') {
            cmd
        } else {
            self.broadcast(&format!("<{name}> {text}"));
            return Ok((Action::None, String::new()));
        };
        let role = match source {
            None => Role::Console,
            Some(id) if self.sessions[&id].role == Role::Guest && self.is_operator(&id) => {
                Role::Operator
            }
            Some(id) => self.sessions[&id].role,
        };
        let role = if !self.cheats && matches!(role, Role::Console | Role::Operator) {
            Role::AdminOnly
        } else {
            role
        };
        let line = |s: String| Ok((Action::None, s));
        let (verb, rest) = match commands::parse(command, role)? {
            Parsed::Time(time) => {
                return Ok((Action::Time(time), format!("Set world time to {time}")));
            }
            Parsed::Advancement(args, change) => {
                let targets = match args.split_ascii_whitespace().next() {
                    Some("@s") => vec![source.context("Select an online player")?],
                    Some("@a") => self.sessions.keys().copied().collect(),
                    _ => vec![self.leading_target(args)?.0],
                };
                return Ok((Action::Advancement(targets, change), String::new()));
            }
            Parsed::Give(args, item) => {
                let (target, _) = self.leading_target(args)?;
                ensure!(
                    !rustcraft_voxel::Block::requires_operator(item.id)
                        || self.is_operator(&target),
                    "Operator tools and logic blocks require an operator recipient"
                );
                return Ok((Action::Give(target, item), String::new()));
            }
            Parsed::Logic(_, edit) => {
                return Ok((
                    Action::Logic(source.context("Aim at a block in game")?, edit),
                    String::new(),
                ));
            }
            Parsed::Help(text) => return line(text),
            Parsed::Words(verb, rest) => (verb, rest),
        };
        match verb {
            "list" => line(format!(
                "Players · {}",
                self.sessions
                    .iter()
                    .map(|(id, s)| format!("{} [{}]", s.name, hex::encode(id)))
                    .collect::<Vec<_>>()
                    .join(" · "),
            )),
            "tell" => {
                let (id, message) = self.leading_target(rest)?;
                let to = &self.sessions.get(&id).context("Player is offline")?.name;
                let echo = format!("To {to}: {message}");
                if source == Some(id) {
                    return line(echo);
                }
                self.reply(&id, &format!("From {name}: {message}"));
                line(echo)
            }
            "me" if !rest.is_empty() => {
                self.broadcast(&format!("* {name} {rest}"));
                line(String::new())
            }
            "say" if !rest.is_empty() => {
                self.broadcast(&format!("[{name}] {rest}"));
                line(String::new())
            }
            "stop" => Ok((Action::Stop, "Stopping and saving world".into())),
            "save-all" => Ok((Action::Save, "World save requested".into())),
            "tp" => {
                let (from, to) = self.leading_target(rest)?;
                Ok((
                    Action::Teleport(from, self.target(to)?),
                    "Teleported player".into(),
                ))
            }
            "op" | "deop" | "ban" | "pardon" | "kick" => {
                let id = self.target(rest)?;
                match verb {
                    "op" | "deop" if self.startup.operators.contains(&id) => {
                        bail!("This operator is set by RUSTCRAFT_OPERATOR_KEYS")
                    }
                    "ban" | "pardon" if self.startup.banned.contains(&id) => {
                        bail!("This ban is set by RUSTCRAFT_BANNED_KEYS")
                    }
                    _ => {}
                }
                if verb != "kick" {
                    self.update(|p| {
                        match verb {
                            "op" => p.operators.insert(id),
                            "deop" => p.operators.remove(&id),
                            "ban" => p.banned.insert(id),
                            _ => p.banned.remove(&id),
                        };
                    })?;
                }
                let notice = self.operator_notice();
                if matches!(verb, "op" | "deop")
                    && let Some(target) = self.sessions.get_mut(&id)
                    && target.role == Role::Guest
                {
                    target.role_notice = Some(if verb == "op" {
                        notice
                    } else {
                        commands::REVOKED
                    });
                }
                if verb == "kick" {
                    ensure!(self.sessions.contains_key(&id), "Player is offline");
                }
                Ok((
                    if verb == "ban" || verb == "kick" {
                        Action::Kick(id)
                    } else {
                        Action::None
                    },
                    format!("{verb} {}", hex::encode(id)),
                ))
            }
            "cheats" => {
                let path = self
                    .path
                    .as_ref()
                    .context("No server settings")?
                    .with_file_name("cheats.rcnet");
                atomic(&path, rest.as_bytes(), true)?;
                self.cheats = rest == "on";
                let notice = self.operator_notice();
                for (id, session) in &mut self.sessions {
                    if session.role == Role::Guest
                        && (self.permissions.operators.contains(id)
                            || self.startup.operators.contains(id))
                    {
                        session.role_notice = Some(notice);
                    }
                }
                line(format!("Allow Cheats is {rest}"))
            }
            "whitelist" => {
                let (op, query) = rest.split_once(' ').unwrap_or((rest, ""));
                match op {
                    "on" | "off" => {
                        ensure!(
                            self.startup.whitelist.is_none(),
                            "Whitelist mode is set by RUSTCRAFT_WHITELIST"
                        );
                        self.update(|p| p.invite_only = op == "on")?;
                    }
                    "add" | "remove" => {
                        let id = self.target(query.trim_start())?;
                        ensure!(
                            !self.startup.allowed.contains(&id),
                            "This player is set by RUSTCRAFT_ALLOWED_KEYS"
                        );
                        self.update(|p| {
                            if op == "add" {
                                p.allowed.insert(id);
                            } else {
                                p.allowed.remove(&id);
                            }
                        })?;
                    }
                    "list" => {
                        return line(format!(
                            "Allowed players · {}",
                            self.permissions
                                .allowed
                                .union(&self.startup.allowed)
                                .map(hex::encode)
                                .collect::<Vec<_>>()
                                .join(" ")
                        ));
                    }
                    _ => bail!("Use /whitelist on, off, list, add or remove"),
                }
                line("Updated server allowlist".into())
            }
            _ => bail!("Unknown command. Use /help"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::gift;

    #[test]
    fn shared_milestones_ignore_history_roots_and_agent_actions() {
        let host = [0; 32];
        let guest = [2; 32];
        let mut ops = Operators::private(host);
        ops.joined(guest, "Scout".into());
        ops.drained(&host);
        ops.drained(&guest);
        let mut journal = rustcraft_survival::progress::Progress::default();
        journal.award(Goal::Iron);
        ops.observe_achievements(&guest, journal.completed());
        for g in [Goal::Pack, Goal::Adventure, Goal::Bench, Goal::Eat] {
            journal.award(g);
        }
        ops.observe_achievements(&guest, journal.completed());
        for g in [Goal::Froglights, Goal::TrimSet] {
            journal.award(g);
        }
        ops.observe_achievements(&guest, journal.completed());
        ops.observe_achievements(&guest, journal.completed());
        let expected = [Goal::Froglights, Goal::TrimSet]
            .map(|g| format!("Challenge complete · Scout · {}", g.title()));
        for id in [host, guest] {
            assert_eq!(ops.drained(&id), expected);
        }
        ops.restrict_agent(&guest);
        journal.award(Goal::Nether);
        ops.observe_achievements(&guest, journal.completed());
        assert!(ops.drained(&host).is_empty());
    }

    #[test]
    fn cheats_persist_restrict_direct_requests_and_refresh_operator_help() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut ops = Operators::open(root.path(), Default::default())?;
        let admin = [1; 32];
        let guest = [2; 32];
        ops.joined(admin, "Admin".into());
        ops.joined(guest, "Guest".into());
        ops.run(None, "op Admin", 0)?;
        assert!(matches!(
            ops.run(Some(admin), "/time day", 0)?.0,
            Action::Time(1000)
        ));
        assert!(ops.run(Some(guest), "/cheats off", 0).is_err());
        ops.run(None, "cheats off", 0)?;
        assert!(ops.drained(&admin).contains(&commands::LIMITED.to_string()));
        assert!(!ops.run(Some(admin), "/help", 0)?.1.contains("/time"));
        for (tick, cmd) in [
            "/give Guest 264",
            "/time night",
            "/tp Admin Guest",
            "/logic help",
            "/test help",
        ]
        .into_iter()
        .enumerate()
        {
            assert!(ops.run(Some(admin), cmd, 100 + tick as u64).is_err());
            assert!(ops.run(None, cmd, 0).is_err());
        }
        let mut ops = Operators::open(root.path(), Default::default())?;
        ops.joined(admin, "Admin".into());
        ops.joined(guest, "Guest".into());
        assert!(ops.drained(&admin).contains(&commands::LIMITED.to_string()));
        assert!(ops.run(Some(admin), "/time night", 0).is_err());
        ops.run(Some(admin), "/cheats on", 0)?;
        assert!(ops.drained(&admin).contains(&commands::GRANTED.to_string()));
        assert!(matches!(
            ops.run(Some(admin), "/time night", 0)?.0,
            Action::Time(13000)
        ));
        assert!(ops.run(Some(guest), "/time night", 0).is_err());
        Ok(())
    }

    #[test]
    fn startup_grants_are_temporary_and_never_bypass_bans() -> Result<()> {
        let root = tempfile::tempdir()?;
        let saved_ban = [1; 32];
        let saved_op = [2; 32];
        let startup_op = [3; 32];
        let startup_allowed = [4; 32];
        let unrelated = [5; 32];
        let command = |verb: &str, id: Id| format!("{verb} {}", hex::encode(id));
        let mut ops = Operators::open(root.path(), Default::default())?;
        ops.run(None, &command("ban", saved_ban), 0)?;
        ops.run(None, &command("op", saved_op), 0)?;

        let startup = StartupPermissions {
            operators: [saved_ban, startup_op].into(),
            banned: [saved_op].into(),
            allowed: [saved_ban, startup_allowed].into(),
            whitelist: Some(true),
        };
        let mut ops = Operators::open(root.path(), startup)?;
        for id in [saved_ban, saved_op, unrelated] {
            assert!(ops.admit(&id).is_err());
        }
        ops.admit(&startup_op)?;
        ops.admit(&startup_allowed)?;
        ops.joined(startup_op, "Scout".into());
        ops.joined(startup_allowed, "Guest".into());
        assert!(ops.run(Some(startup_allowed), "/save-all", 0).is_err());
        ops.run(Some(startup_op), "/save-all", 0)?;
        for action in [
            command("deop", startup_op),
            command("pardon", saved_op),
            command("whitelist remove", startup_allowed),
            "whitelist off".into(),
        ] {
            assert!(ops.run(None, &action, 0).is_err());
        }
        // A console edit to a different key must not serialize the overrides.
        ops.run(None, &command("whitelist add", unrelated), 0)?;
        let ops = Operators::open(root.path(), Default::default())?;
        assert!(!ops.permissions.invite_only);
        assert_eq!(ops.permissions.operators, [saved_op].into());
        assert_eq!(ops.permissions.allowed, [unrelated].into());
        assert_eq!(ops.permissions.banned, [saved_ban].into());
        assert!(!ops.is_operator(&startup_op));
        ops.admit(&saved_op)?;
        assert!(ops.admit(&saved_ban).is_err());
        Ok(())
    }

    #[test]
    fn signed_roles_persist_and_private_chat_stays_private() {
        let root = tempfile::tempdir().unwrap();
        let mut ops = Operators::open(root.path(), Default::default()).unwrap();
        let (a, b, c) = ([1; 32], [2; 32], [3; 32]);
        for (id, name) in [(a, "Miner"), (b, "Scout"), (c, "Guide")] {
            ops.joined(id, name.into());
        }
        for id in [a, b, c] {
            ops.drained(&id);
        }
        assert!(ops.run(Some(a), "/stop", 0).is_err());
        ops.run(Some(a), "/tell Scout hello", 1).unwrap();
        assert_eq!(ops.drained(&b), ["From Miner: hello"]);
        assert!(ops.drained(&c).is_empty());
        ops.run(None, "op Miner", 2).unwrap();
        ops.run(Some(a), "/ban Scout", 3).unwrap();
        ops.run(None, "whitelist on", 4).unwrap();
        ops = Operators::open(root.path(), Default::default()).unwrap();
        assert!(ops.admit(&a).is_ok());
        assert!(ops.admit(&b).is_err());
        assert!(ops.admit(&c).is_err());
        ops.run(None, &format!("whitelist add {}", hex::encode(c)), 5)
            .unwrap();
        assert!(ops.admit(&c).is_ok());
    }

    #[test]
    fn chat_client_and_host_accept_the_same_utf8_boundary() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut ops = Operators::open(root.path(), Default::default())?;
        let id = [9; 32];
        ops.joined(id, "Visitor".into());
        for (message, valid) in [
            ("水".repeat(86), false),
            ("a\tb".into(), false),
            ("a".repeat(257), false),
            ("🗺".repeat(64), true),
            ("水".repeat(85) + "!", true),
        ] {
            assert_eq!(crate::valid_chat_line(&message), valid);
            assert_eq!(ops.run(Some(id), &message, 0).is_ok(), valid);
        }
        Ok(())
    }

    #[test]
    fn horse_armor_grants_are_separate_pieces_and_do_not_accept_forged_tints() -> Result<()> {
        use rustcraft_survival::{Inventory, Stack};
        for id in [512, 513, 417, 418, 419, 514] {
            let piece = gift(&id.to_string())?;
            assert_eq!(piece, Stack::one(id));
            assert!(gift(&format!("{id}:64")).is_err());
            let mut bag = Inventory::default();
            let grant = Stack { count: 3, ..piece };
            assert_eq!(bag.insert(grant), Some(grant));
            assert!(bag.insert_bulk(grant).is_none());
            assert_eq!(bag.belt.iter().filter(|v| **v == Some(piece)).count(), 3);
        }
        Ok(())
    }

    #[test]
    fn only_operators_can_grant_the_ominous_banner_variant() -> Result<()> {
        use rustcraft_survival::Stack;
        let dir = tempfile::tempdir()?;
        let mut ops = Operators::open(dir.path(), Default::default())?;
        let id = [3; 32];
        ops.joined(id, "Pat".to_owned());
        assert!(ops.run(Some(id), "/give Pat 4257:ominous", 0).is_err());
        for token in ["4257:ominous", "white_banner@ominous"] {
            let (action, _) = ops.run(None, &format!("/give Pat {token} 16"), 0)?;
            let Action::Give(who, item) = action else {
                panic!("not a gift")
            };
            assert_eq!(who, id);
            assert_eq!(
                item,
                Stack {
                    count: 16,
                    ..Stack::ominous_banner()
                }
            );
        }
        assert_eq!(gift("4257")?, Stack::one(4257));
        for token in ["4258:ominous", "4257:1", "white_wall_banner@ominous"] {
            assert!(gift(token).is_err());
        }
        Ok(())
    }

    #[test]
    fn operator_blocks_require_an_authorized_give_and_valid_level() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut ops = Operators::open(dir.path(), Default::default())?;
        let id = [3; 32];
        ops.joined(id, "Pat".to_owned());
        for (token, item, meta) in [
            ("4389", 4389, 0),
            ("4390", 4390, 0),
            ("4390:0", 4390, 1),
            ("4390:15", 4390, 16),
            ("4391", 4391, 0),
        ] {
            let cmd = format!("/give Pat {token} 64");
            assert!(ops.run(Some(id), &cmd, 0).is_err());
            let (Action::Give(recipient, stack), _) = ops.run(None, &cmd, 0)? else {
                panic!()
            };
            assert_eq!(recipient, id);
            assert_eq!(
                stack,
                rustcraft_survival::Stack {
                    id: item,
                    count: 64,
                    meta
                }
            );
            assert!(stack.valid());
        }
        for token in [
            "4389:1", "4390:", "4390:16", "4390:255", "4390:256", "4390:-1", "4390:+1", "4390:1:0",
            "4391:0", "4392", "4393", "4389 65", "4390:5 0",
        ] {
            assert!(
                ops.run(None, &format!("give Pat {token}"), 0).is_err(),
                "{token}"
            );
        }
        Ok(())
    }

    #[test]
    fn give_validates_egg_metadata_before_creating_or_splitting_items() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut ops = Operators::open(dir.path(), Default::default())?;
        let id = [3; 32];
        ops.joined(id, "Pat".to_owned());
        assert!(ops.run(Some(id), "/give Pat 383:27", 0).is_err());
        assert!(ops.run(Some(id), "/give Pat 383:190", 0).is_err());
        for token in [
            "383:0",
            "383:44",
            "383:65536",
            "383:-1",
            "383:+27",
            "383:",
            "383:27:2",
            "322:27",
            "383:27 0",
            "383:27 65",
            "383:27 1 random",
        ] {
            assert!(
                ops.run(None, &format!("give Pat {token}"), 0).is_err(),
                "{token}"
            );
        }
        for (token, meta) in [
            ("383", 90),
            ("383:27", 27),
            ("383:54", 54),
            ("383:100", 100),
            ("383:190", 190),
            ("383:191", 191),
            ("383:192", 192),
        ] {
            let (Action::Give(recipient, stack), _) =
                ops.run(None, &format!("give Pat {token} 64"), 0)?
            else {
                panic!()
            };
            assert_eq!(id, recipient);
            assert_eq!(
                stack,
                rustcraft_survival::Stack {
                    id: 383,
                    meta,
                    count: 64
                }
            );
        }
        ops.left(&id);
        assert!(ops.run(None, "give Pat 383:27", 0).is_err());
        Ok(())
    }

    #[test]
    fn overlapping_names_never_redirect_private_messages_or_actions() -> Result<()> {
        let (owner, guest, short, long) = ([1; 32], [2; 32], [3; 32], [4; 32]);
        let root = tempfile::tempdir()?;
        for mut ops in [
            Operators::private(owner),
            Operators::open(root.path(), Default::default())?,
        ] {
            if ops.path.is_some() {
                ops.joined(owner, "Owner".into());
            }
            ops.joined(guest, "Guest".into());
            ops.joined(short, "Alex".into());
            ops.joined(long, "Alex Smith".into());
            ops.drained(&short);
            ops.drained(&long);
            for sender in [owner, guest] {
                for alias in ["tell", "msg", "w"] {
                    let cmd = format!("/{alias} alex  SMITH secret");
                    let err = ops.run(Some(sender), &cmd, 1).err().unwrap().to_string();
                    assert!(err.contains("/list") && !err.contains("secret"));
                    assert!(ops.drained(&short).is_empty());
                    assert!(ops.drained(&long).is_empty());
                }
                let cmd = format!("/w {} secret", hex::encode(long));
                assert_eq!(ops.run(Some(sender), &cmd, 1)?.1, "To Alex Smith: secret");
                assert!(ops.drained(&short).is_empty());
                let sender_name = &ops.sessions[&sender].name;
                let expected = format!("From {sender_name}: secret");
                assert_eq!(ops.drained(&long), [expected]);
            }
            if ops.path.is_some() {
                ops.joined([5; 32], "Smith".into());
                ops.joined([6; 32], "Alex 1".into());
                for command in ["tp Alex Smith", "give Alex 1 2"] {
                    let err = ops.run(None, command, 2).err().unwrap();
                    assert!(err.to_string().contains("/list"));
                }
                ops.run(None, "op Alex Smith", 3)?;
                assert!(ops.is_operator(&long) && !ops.is_operator(&short));
            }
        }
        Ok(())
    }

    #[test]
    fn burst_limits_private_delivery_and_role_changes_are_authoritative() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut ops = Operators::open(root.path(), Default::default())?;
        let (a, b, c) = ([1; 32], [2; 32], [3; 32]);
        ops.joined(a, "A".into());
        ops.joined(b, "B".into());
        ops.joined(c, "C".into());
        assert_eq!(ops.drained(&a), ["A joined", "B joined", "C joined"]);
        ops.drained(&b);
        ops.drained(&c);
        for alias in ["tell", "w", "msg"] {
            let (_, echo) = ops.run(Some(a), &format!("/{alias} B secret"), 0)?;
            assert_eq!(echo, "To B: secret");
            assert_eq!(ops.drained(&b), ["From A: secret"]);
            assert!(ops.drained(&c).is_empty());
        }
        let (_, echo) = ops.run(Some(a), "/w A myself", 0)?;
        assert_eq!(echo, "To A: myself");
        assert!(ops.drained(&a).is_empty());
        ops.run(Some(a), commands::GRANTED, 0)?;
        ops.run(Some(a), "/me waves", 0)?;
        assert!(ops.run(Some(a), "overflow", 0).is_err());
        assert_eq!(
            ops.drained(&c),
            ["<A> Operator commands enabled.", "* A waves"]
        );
        ops.run(None, "op A", 40)?;
        ops.run(Some(a), "/time 13000", 40)?;
        ops.run(None, "deop A", 40)?;
        assert!(ops.run(Some(a), "/time set night", 41).is_err());
        for n in 0..=HISTORY {
            ops.run(None, &format!("say {n}"), 41)?;
        }
        let lines = ops.drained(&a);
        assert_eq!(lines.len(), HISTORY + 1);
        assert_eq!(lines[0], "[Server] 1");
        assert_eq!(lines[HISTORY], commands::REVOKED);
        ops.left(&b);
        ops.joined(b, "B".into());
        assert_eq!(ops.drained(&b), ["B joined"]);
        assert_eq!(ops.drained(&a), ["B left", "B joined"]);
        Ok(())
    }
}
