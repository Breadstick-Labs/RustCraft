//! The same grammar is compiled for the host and both clients. Completion
//! never executes a command. The authority parses again with the live role.
use anyhow::{Context, Result, bail, ensure};
use rustcraft_survival::{Stack, eggs, life::logic::Edit};
use std::ops::Range;

mod advancement;

// Only exact, private server notices affect discovery. Ordinary speech,
// emotes, announcements and whispers are always prefixed by the authority.
pub const GRANTED: &str = "Operator commands enabled.";
pub const LIMITED: &str = "Operator commands enabled. Cheats disabled.";
pub const REVOKED: &str = "Operator commands disabled.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Solo,
    SoloCheats,
    AdminOnly,
    CreativeOwner,
    SharedOwner,
    Guest,
    Operator,
    Console,
    Agent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Access {
    Public,
    Multiplayer,
    Cheat,
    OperatorCheat,
    CreativeOrOperator,
    Operator,
}

#[derive(Debug)]
struct Spec {
    name: &'static str,
    aliases: &'static [&'static str],
    access: Access,
    args: &'static str,
    example: &'static str,
}

macro_rules! commands {
    ($( $name:literal $(| $alias:literal)* => $access:ident, $args:literal, $example:literal; )*) => {
        const COMMANDS: &[Spec] = &[$(Spec {
            name: $name, aliases: &[$($alias),*], access: Access::$access, args: $args, example: $example,
        }),*];
    };
}

commands! {
    "help" | "?" => Public, "[command]", "help me";
    "list" => Public, "", "list";
    "me" => Public, "<action>", "me waves";
    "tell" | "msg" | "w" => Multiplayer, "<player> <message>", "tell Scout hello";
    "say" => Operator, "<message>", "say Welcome";
    "cheats" => Operator, "<on|off>", "cheats off";
    "time" => Cheat, "[set] <day|night|ticks>", "time set night";
    "gamerule" => Cheat, "show_advancement_messages [true|false]", "gamerule show_advancement_messages false";
    "advancement" => Cheat, "<grant|revoke> <player> <only|until|from|through|everything> [goal] [step]", "advancement grant Scout only diamonds";
    "give" => CreativeOrOperator, "<player> <item-id> [count]", "give Scout 264 3";
    "logic" => CreativeOrOperator, "[edit|help]", "logic help items";
    "test" => CreativeOrOperator, "[action|help]", "test help";
    "tp" => OperatorCheat, "<player> <destination>", "tp Miner Scout";
    "op" => Operator, "<player>", "op Scout";
    "deop" => Operator, "<player>", "deop Scout";
    "ban" => Operator, "<player>", "ban Scout";
    "pardon" => Operator, "<player>", "pardon Scout";
    "kick" => Operator, "<player>", "kick Scout";
    "whitelist" | "allowlist" => Operator, "<on|off|list|add|remove> [player]", "whitelist add Scout";
    "save-all" => Operator, "", "save-all";
    "stop" => Operator, "", "stop";
}

impl Spec {
    fn available(&self, role: Role) -> bool {
        match self.access {
            Access::Public => true,
            Access::Multiplayer => {
                !matches!(role, Role::Solo | Role::SoloCheats | Role::CreativeOwner)
            }
            Access::Cheat => matches!(
                role,
                Role::SoloCheats | Role::CreativeOwner | Role::Operator | Role::Console
            ),
            Access::OperatorCheat => matches!(role, Role::Operator | Role::Console),
            Access::CreativeOrOperator => {
                matches!(role, Role::CreativeOwner | Role::Operator | Role::Console)
            }
            Access::Operator => matches!(role, Role::Operator | Role::Console | Role::AdminOnly),
        }
    }

    fn syntax(&self, role: Role) -> (&'static str, &'static str) {
        match (self.name, role) {
            ("advancement", Role::SoloCheats | Role::CreativeOwner) => (
                "<grant|revoke> @s <only|until|from|through|everything> [goal] [step]",
                "advancement grant @s only diamonds",
            ),
            ("give", Role::CreativeOwner) => ("@s <operator-item-id>", "give @s 4390:8"),
            ("logic" | "test", Role::Console) => ("[help]", self.example),
            _ => (self.args, self.example),
        }
    }

    fn usage(&self, role: Role) -> String {
        format!("/{} {}", self.name, self.syntax(role).0)
            .trim_end()
            .into()
    }

    fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.name).chain(self.aliases.iter().copied())
    }
}

fn definition(name: &str) -> Option<&'static Spec> {
    COMMANDS
        .iter()
        .find(|c| c.names().any(|n| n.eq_ignore_ascii_case(name)))
}

fn lookup(name: &str, role: Role) -> Result<&'static Spec> {
    let spec = definition(name).context("Unknown command. Use /help")?;
    if !spec.available(role) {
        if role == Role::AdminOnly
            || role == Role::Solo
                && matches!(spec.access, Access::Cheat | Access::CreativeOrOperator)
        {
            bail!("Cheats are disabled. Try /help")
        }
        match spec.access {
            Access::Multiplayer => {
                bail!("Whispers require multiplayer. Use /list to see who's here")
            }
            Access::CreativeOrOperator => bail!(
                "Operator permission required, or play privately as a Creative owner. Try /help"
            ),
            _ => bail!("Operator permission required on a dedicated server. Try /help"),
        }
    }
    Ok(spec)
}

fn help(role: Role, query: &str) -> Result<String> {
    if query.is_empty() {
        let list = COMMANDS
            .iter()
            .filter(|c| c.available(role))
            .map(|c| c.name)
            .collect::<Vec<_>>();
        return Ok(format!("/{} · Try /help <command>", list.join("  /")));
    }
    let spec = lookup(query.trim_start_matches('/'), role)?;
    let aliases = if spec.aliases.is_empty() {
        String::new()
    } else {
        format!(" · Also /{}", spec.aliases.join(", /"))
    };
    Ok(format!(
        "{}{} · Example /{}",
        spec.usage(role),
        aliases,
        spec.syntax(role).1
    ))
}

// The browser validates drafts but never applies a dedicated server action.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) enum Parsed<'a> {
    Help(String),
    Advancement(&'a str, rustcraft_survival::life::AchievementEdit),
    AdvancementMessages(Option<bool>),
    Give(&'a str, Stack),
    Time(u64),
    Logic(&'static str, Edit),
    Words(&'static str, &'a str),
}

const ADVANCEMENT_MESSAGES: &str = "show_advancement_messages";

pub(crate) fn advancement_messages(enabled: bool) -> String {
    format!("{ADVANCEMENT_MESSAGES} = {enabled}")
}

pub(crate) fn gift(token: &str) -> Result<rustcraft_survival::Stack> {
    use rustcraft_survival::{Stack, eggs, item};
    if matches!(token, "4257:ominous" | "white_banner@ominous") {
        return Ok(Stack::ominous_banner());
    }
    if let Some(keys) = token.strip_prefix("846:") {
        return Stack::knowledge_book(keys)
            .context("Use one or two recipe keys, like 846:SPYGLASS");
    }
    if let Some(number) = token.strip_prefix("4390:") {
        ensure!(
            number.bytes().all(|b| b.is_ascii_digit()),
            "Use a light level from 0 to 15"
        );
        let level = number
            .parse::<u8>()
            .context("Use a light level from 0 to 15")?;
        ensure!(level <= 15, "Use a light level from 0 to 15");
        Ok(Stack {
            meta: u64::from(level) + 1,
            ..Stack::one(4390)
        })
    } else if let Some(number) = token.strip_prefix("383:") {
        ensure!(
            number.bytes().all(|b| b.is_ascii_digit()),
            "Use 383 followed by a valid spawn egg number"
        );
        let meta = number
            .parse::<u16>()
            .context("Use 383 followed by a valid spawn egg number")?;
        ensure!(eggs::valid(meta.into()), "Unknown spawn egg");
        Ok(Stack {
            meta: meta.into(),
            ..Stack::one(383)
        })
    } else if token == "enchanted_book" || token.starts_with("enchanted_book_") {
        // Accept catalog ranks only. Prior work and arbitrary mixed spell
        // data are never command inputs.
        rustcraft_survival::creative::selection(token)
            .map(|(_, book)| book)
            .filter(|book| book.id == 403)
            .context("Unknown enchanted book rank")
    } else {
        let id = token.parse::<u16>().context("Use a numeric item ID")?;
        ensure!(item(id).is_some(), "Unknown item ID");
        Ok(Stack::one(id))
    }
}

fn split(text: &str) -> (&str, &str) {
    text.split_once(' ')
        .map_or((text, ""), |(head, tail)| (head, tail.trim_start()))
}

fn time(rest: &str) -> Result<u64> {
    match rest.strip_prefix("set ").unwrap_or(rest).trim_start() {
        "day" => Ok(1000),
        "night" => Ok(13000),
        ticks => ticks
            .parse::<u64>()
            .context("Use /time set <day|night|ticks>"),
    }
}

/// Input excludes the initial slash. The transport validates the entire
/// untrimmed line, including this slash, before calling the parser.
pub(crate) fn parse(command: &str, role: Role) -> Result<Parsed<'_>> {
    parse_at(command, role, &mut "")
}

// Keep the argument that failed beside the parser rule that checked it.
// An empty slice means a required argument is missing.
fn parse_at<'a>(command: &'a str, role: Role, token: &mut &'a str) -> Result<Parsed<'a>> {
    let (verb, rest) = split(command);
    *token = verb;
    let spec = lookup(verb, role)?;
    let (first, tail) = split(rest);
    *token = rest;
    let valid = match spec.name {
        "advancement" => return advancement::parse(rest, role, token),
        "gamerule" => {
            *token = first;
            ensure!(
                first.strip_prefix("minecraft:").unwrap_or(first) == ADVANCEMENT_MESSAGES,
                "Use /gamerule {ADVANCEMENT_MESSAGES} [true|false]"
            );
            *token = tail;
            let value = match tail {
                "" => None,
                "true" => Some(true),
                "false" => Some(false),
                _ => bail!("Expected true or false"),
            };
            return Ok(Parsed::AdvancementMessages(value));
        }
        "help" => {
            *token = tail;
            ensure!(
                tail.is_empty(),
                "Use /help <command> with a single command name"
            );
            *token = first;
            return Ok(Parsed::Help(help(role, first)?));
        }
        "tell" | "tp" => {
            *token = tail;
            !first.is_empty() && !tail.is_empty()
        }
        "cheats" => matches!(rest, "on" | "off"),
        "time" => {
            *token = if first == "set" { tail } else { rest };
            return Ok(Parsed::Time(time(rest)?));
        }
        "give" => {
            if role == Role::CreativeOwner {
                *token = first;
                ensure!(first == "@s", "Use /give @s <operator-item-id>");
            }
            let (item, count) = split(tail);
            *token = item;
            let mut stack = gift(item)?;
            if role == Role::CreativeOwner {
                ensure!(
                    (rustcraft_voxel::Block::is_operator_item(stack.id)
                        && (item.starts_with("4390:") || item == stack.id.to_string()))
                        || (stack.id == 846 && stack.meta != 0)
                        || (stack.id == 383
                            && eggs::command_only(stack.meta)
                            && item == format!("383:{}", stack.meta)),
                    "Use ID 836, 837, 846:SPYGLASS, 4389–4391 or 4394–4400, a light level like 4390:8, or a special egg like 383:192"
                );
                *token = count;
                ensure!(
                    count.is_empty(),
                    "Use /give @s <operator-item-id> without a count"
                );
            } else if !count.is_empty() {
                *token = count;
                stack.count = count
                    .parse::<u8>()
                    .ok()
                    .filter(|n| (1..=64).contains(n))
                    .context("Use a count from 1 to 64")?;
            }
            return Ok(Parsed::Give(rest, stack));
        }
        "logic" | "test" => {
            if spec.name == "logic" {
                if let Some(text) = Edit::help(rest) {
                    return Ok(Parsed::Help(text.into()));
                }
            } else if rest.is_empty() || rest == "help" {
                return Ok(Parsed::Help(Edit::TEST_HELP.into()));
            }
            ensure!(
                role != Role::Console,
                "Aim at a block in game. Console can only show help"
            );
            let edit = if spec.name == "logic" {
                Edit::parse(rest).context("Invalid edit. Use /logic help")?
            } else {
                Edit::parse_test(rest).context("Invalid test action. Use /test help")?
            };
            return Ok(Parsed::Logic(spec.name, edit));
        }
        "whitelist" => {
            *token = tail;
            match first {
                "on" | "off" | "list" => tail.is_empty(),
                "add" | "remove" => !tail.is_empty(),
                _ => {
                    *token = first;
                    false
                }
            }
        }
        _ if spec.args.is_empty() => rest.is_empty(),
        _ => !rest.is_empty(),
    };
    ensure!(
        valid,
        "Use {} · Example /{}",
        spec.usage(role),
        spec.syntax(role).1
    );
    Ok(Parsed::Words(spec.name, rest))
}

/// Return a syntax correction for an invalid draft. A possible role change
/// still goes to the authority, which checks current permissions on receipt.
pub fn correction(text: &str, role: Role) -> Option<String> {
    let command = text.trim().strip_prefix('/')?;
    let (verb, rest) = split(command);
    if let Some(spec) = definition(verb)
        && (!spec.available(role)
            || spec.name == "help"
                && definition(rest.trim_start_matches('/'))
                    .is_some_and(|query| !query.available(role)))
    {
        return None;
    }
    let mut token = "";
    let error = parse_at(command, role, &mut token).err()?;
    let token = if token.is_empty() {
        "Missing argument"
    } else {
        token
    };
    Some(format!("{token} · {error}"))
}

pub enum OwnerEdit<'a> {
    Time(u64),
    Advancement(rustcraft_survival::life::AchievementEdit),
    AdvancementMessages(Option<bool>),
    Creative(&'a str),
}

/// No networking, persistence, or role changes. The callback stays behind
/// both the registry's owner check and Life's own world-state checks.
pub fn solo(
    text: &str,
    role: Role,
    edit: impl FnOnce(OwnerEdit<'_>) -> Result<String>,
) -> Result<String> {
    ensure!(
        crate::valid_chat_line(text),
        "Chat must fit in 256 bytes on one line"
    );
    let text = text.trim();
    ensure!(!text.is_empty(), "Enter a message");
    let Some(command) = text.strip_prefix('/') else {
        return Ok(format!("<Owner> {text}"));
    };
    ensure!(
        matches!(role, Role::Solo | Role::SoloCheats | Role::CreativeOwner),
        "Expected private owner"
    );
    match parse(command, role)? {
        Parsed::Help(text) => Ok(text),
        Parsed::Words("list", _) => Ok("Owner · Playing offline".into()),
        Parsed::Words("me", action) => Ok(format!("* Owner {action}")),
        Parsed::Time(time) => edit(OwnerEdit::Time(time)),
        Parsed::Advancement(_, change) => edit(OwnerEdit::Advancement(change)),
        Parsed::AdvancementMessages(value) => edit(OwnerEdit::AdvancementMessages(value)),
        Parsed::Give(rest, _) => {
            let item = split(rest).1;
            edit(OwnerEdit::Creative(&format!("/give @s {item}")))
        }
        Parsed::Logic(verb, _) => edit(OwnerEdit::Creative(&format!(
            "/{verb} {}",
            split(command).1
        ))),
        _ => bail!("Not available in solo play. Use /help"),
    }
}

#[derive(Default, Debug)]
pub struct Suggestions {
    /// UTF-8 byte offsets of the word containing the caret.
    pub replace: Range<usize>,
    pub choices: Vec<String>,
    pub usage: String,
    pub error: Option<String>,
}

/// Caret is an egui character index. Replace the entire active token,
/// preserving both leading whitespace and any trailing arguments.
pub fn suggest(line: &str, caret: usize, role: Role, players: &[String]) -> Suggestions {
    let mut out = Suggestions::default();
    let Some(command) = line.trim_start().strip_prefix('/') else {
        return out;
    };
    if !crate::valid_chat_line(line) {
        return out;
    }
    let offset = line.len() - command.len();
    let cursor = line
        .char_indices()
        .nth(caret)
        .map_or(line.len(), |(i, _)| i);
    if cursor < offset {
        return out;
    }
    let before = &line[offset..cursor];
    let start = before.rfind(' ').map_or(offset, |i| offset + i + 1);
    let end = line[cursor..].find(' ').map_or(line.len(), |i| cursor + i);
    out.replace = start..end;
    let prefix = &line[start..cursor].to_ascii_lowercase();
    let words: Vec<_> = line[offset..start].split_ascii_whitespace().collect();
    let mut choices = Vec::new();
    let add_names = |choices: &mut Vec<String>| {
        for spec in COMMANDS.iter().filter(|spec| spec.available(role)) {
            choices.extend(spec.names().map(String::from));
        }
    };
    if words.is_empty() {
        add_names(&mut choices);
    } else if let Ok(spec) = lookup(words[0], role) {
        out.usage = spec.usage(role);
        let args = &words[1..];
        let mut player = false;
        let literals: &[&str] = match (spec.name, args) {
            ("help", []) => {
                add_names(&mut choices);
                &[]
            }
            ("give", []) if role == Role::CreativeOwner => &["@s"],
            ("advancement", _) => {
                player = advancement::suggest(args, role, &mut choices);
                &[]
            }
            ("cheats", []) => &["on", "off"],
            ("time", []) => &["set", "day", "night"],
            ("time", ["set"]) => &["day", "night"],
            ("gamerule", []) => &[ADVANCEMENT_MESSAGES],
            ("gamerule", [ADVANCEMENT_MESSAGES | "minecraft:show_advancement_messages"]) => {
                &["true", "false"]
            }
            ("whitelist", []) => &["on", "off", "list", "add", "remove"],
            ("logic" | "test", []) if role == Role::Console => &["help"],
            ("logic", []) => &[
                "help", "inspect", "command", "cart", "mode", "save", "detect", "load", "connect",
                "summon",
            ],
            ("logic", ["cart"]) if role != Role::Console => &["day", "night", "clear", "inspect"],
            ("logic", ["summon"]) if role != Role::Console => &[
                "rabbit",
                "giant",
                "illusioner",
                "mannequin",
                "spawner_minecart",
            ],
            ("logic", ["summon", "mannequin"]) if role != Role::Console => {
                &rustcraft_survival::life::form::DisplayPose::NAMES
            }
            ("logic", ["summon", "spawner_minecart"]) if role != Role::Console => {
                choices.extend(
                    rustcraft_survival::life::Creature::ALL
                        .iter()
                        .filter(|kind| kind.egg().is_some())
                        .map(|kind| kind.species().key.to_owned()),
                );
                &["tadpole", "zombie_villager", "ender_dragon"]
            }
            ("logic", ["summon", "rabbit"]) if role != Role::Console => &["killer"],
            ("logic", ["help"]) => &["items", "command", "summon"],
            ("test", []) => &["help", "mode", "log", "run", "reset", "inspect"],
            ("tell" | "tp" | "give" | "op" | "deop" | "kick" | "ban" | "pardon", [])
            | ("tp", [_])
            | ("whitelist", ["add" | "remove"]) => {
                player = true;
                &[]
            }
            _ => &[],
        };
        choices.extend(literals.iter().map(|s| s.to_string()));
        if player {
            for name in players {
                if !name.contains(char::is_whitespace)
                    && players
                        .iter()
                        .filter(|p| p.eq_ignore_ascii_case(name))
                        .count()
                        == 1
                {
                    choices.push(name.clone());
                }
            }
        }
    }
    out.choices = choices
        .into_iter()
        .filter(|s| s.to_ascii_lowercase().starts_with(prefix) && s != &line[start..end])
        .collect();
    if let Ok(spec) = lookup(split(command).0, role) {
        out.usage = spec.usage(role);
    }
    if out.choices.is_empty() {
        out.error = correction(line, role);
    }
    out
}

#[cfg(test)]
mod tests;

#[test]
fn only_authorized_givers_can_issue_valid_knowledge_books() {
    for role in [Role::CreativeOwner, Role::Operator, Role::Console] {
        let Parsed::Give(_, s) = parse("give @s 846:C043+SPYGLASS", role).unwrap() else {
            panic!()
        };
        assert_eq!(s, Stack::knowledge_book("C043+SPYGLASS").unwrap());
        assert!(parse("give @s 846:C043+NOPE", role).is_err());
    }
    assert!(parse("give @s 846:C043", Role::Guest).is_err());
    assert!(parse("give @s 846", Role::CreativeOwner).is_err());
}
