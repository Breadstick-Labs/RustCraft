//! Use the same stable journal keys and checklist order as the agent view.
use super::{Parsed, Role, split};
use anyhow::{Context, Result, bail, ensure};
use rustcraft_survival::{
    life::{AchievementEdit, AchievementSelection as Selection},
    progress::{GOALS, Goal, Progress},
};

fn goal(key: &str) -> Option<Goal> {
    let key = key.strip_prefix("rustcraft:").unwrap_or(key);
    GOALS
        .iter()
        .copied()
        .find(|g| g.key().eq_ignore_ascii_case(key))
}

fn steps(goal: Goal) -> Vec<String> {
    if goal.required() == 1 {
        return vec![goal.key().to_owned()];
    }
    Progress::default()
        .remaining(goal)
        .map(|s| s.to_ascii_lowercase().replace(' ', "_"))
        .collect()
}

pub(super) fn parse<'a>(args: &'a str, role: Role, token: &mut &'a str) -> Result<Parsed<'a>> {
    let (action, targets) = split(args);
    *token = action;
    let grant = match action {
        "grant" => true,
        "revoke" => false,
        _ => bail!("Use /advancement grant or /advancement revoke"),
    };
    let (who, rest) = split(targets);
    *token = who;
    match role {
        Role::SoloCheats | Role::CreativeOwner => {
            ensure!(matches!(who, "@s" | "@a"), "Use @s in solo play")
        }
        Role::Console if who == "@s" => bail!("The console needs a player name or @a"),
        _ => ensure!(!who.is_empty(), "Choose a player"),
    }
    let (mode, rest) = split(rest);
    *token = mode;
    let selection = match mode {
        "everything" => {
            *token = rest;
            ensure!(rest.is_empty(), "Everything takes no goal or step");
            Selection::Everything
        }
        "only" | "from" | "until" | "through" => {
            let (key, part) = split(rest);
            *token = key;
            let g = goal(key).context("Unknown achievement. Choose a journal key")?;
            *token = part;
            ensure!(part.is_empty() || mode == "only", "A step requires only");
            match mode {
                "from" => Selection::From(g),
                "through" => Selection::Through(g),
                "until" => Selection::Until(g),
                _ if part.is_empty() => Selection::Only(g, None),
                _ => {
                    let index = part
                        .parse::<u8>()
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                        .filter(|&n| n < g.required())
                        .or_else(|| {
                            steps(g)
                                .iter()
                                .position(|s| s.eq_ignore_ascii_case(part))
                                .map(|i| i as u8)
                        })
                        .context(
                            "Unknown step. Choose a checklist name or its number starting at 1",
                        )?;
                    Selection::Only(g, Some(index))
                }
            }
        }
        _ => bail!("Choose only, from, until, through or everything"),
    };
    Ok(Parsed::Advancement(
        targets,
        AchievementEdit { grant, selection },
    ))
}

/// Return whether this argument also accepts an online player name.
pub(super) fn suggest(args: &[&str], role: Role, out: &mut Vec<String>) -> bool {
    match args {
        [] => out.extend(["grant".into(), "revoke".into()]),
        ["grant" | "revoke"] => {
            if role != Role::Console {
                out.push("@s".into());
            }
            if matches!(role, Role::Console | Role::Operator) {
                out.push("@a".into());
                return true;
            }
        }
        [_, _] => out.extend(["only", "from", "until", "through", "everything"].map(String::from)),
        [_, _, "only" | "from" | "until" | "through"] => {
            out.extend(GOALS.iter().map(|g| g.key().to_owned()))
        }
        [_, _, "only", key] => {
            if let Some(g) = goal(key) {
                out.extend(steps(g));
            }
        }
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{OwnerEdit, solo};

    #[test]
    fn only_cheat_roles_can_discover_and_change_achievement_chat() {
        use crate::commands::{parse, suggest};

        let case = "gamerule show_advancement_messages false";
        for role in [
            Role::Solo,
            Role::SharedOwner,
            Role::AdminOnly,
            Role::Agent,
            Role::Guest,
        ] {
            assert!(parse(case, role).is_err());
            assert!(suggest("/game", 5, role, &[]).choices.is_empty());
        }
        for role in [
            Role::SoloCheats,
            Role::CreativeOwner,
            Role::Operator,
            Role::Console,
        ] {
            assert!(matches!(
                parse(case, role),
                Ok(Parsed::AdvancementMessages(Some(false)))
            ));
            let query = "/gamerule show_advancement_messages ";
            assert_eq!(
                suggest(query, query.len(), role, &[]).choices,
                ["true", "false"]
            );
            let ns = "gamerule minecraft:show_advancement_messages";
            assert!(matches!(
                parse(ns, role),
                Ok(Parsed::AdvancementMessages(None))
            ));
            assert!(parse(&format!("{ns} false false"), role).is_err());
            assert!(parse(&format!("{ns} off"), role).is_err());
            assert!(parse("gamerule wrong true", role).is_err());
        }
    }

    #[test]
    fn every_key_and_every_checklist_step_can_be_selected_without_ambiguity() {
        for &g in GOALS {
            let names = steps(g);
            assert_eq!(names.len(), usize::from(g.required()), "{g:?}");
            for (i, name) in names.iter().enumerate() {
                let line = format!("grant @s only {} {name}", g.key());
                let Ok(Parsed::Advancement(_, edit)) = parse(&line, Role::Operator, &mut "") else {
                    panic!("{line}")
                };
                assert_eq!(edit.selection, Selection::Only(g, Some(i as u8)), "{line}");
            }
        }
    }

    #[test]
    fn edits_use_the_live_cheat_role_and_reject_invalid_steps_and_targets() {
        let line = "/advancement grant @s only balancedDiet 40";
        for role in [
            Role::Solo,
            Role::Agent,
            Role::Guest,
            Role::AdminOnly,
            Role::SharedOwner,
        ] {
            assert!(crate::commands::parse(&line[1..], role).is_err());
            assert!(
                crate::commands::suggest("/adv", 4, role, &[])
                    .choices
                    .is_empty()
            );
        }
        for role in [Role::SoloCheats, Role::CreativeOwner] {
            let result = solo(line, role, |edit| {
                let OwnerEdit::Advancement(change) = edit else {
                    panic!()
                };
                assert!(change.grant);
                assert_eq!(change.selection, Selection::Only(Goal::Diet, Some(39)));
                Ok(String::new())
            });
            assert!(result.is_ok());
            assert!(
                solo(
                    "/advancement revoke Scout everything",
                    role,
                    |_| unreachable!()
                )
                .is_err()
            );
        }
        let start = "/advancement revoke Scout only balancedDiet ";
        let suggestions = crate::commands::suggest(start, start.len(), Role::Operator, &[]);
        assert_eq!(suggestions.choices, steps(Goal::Diet));
        for args in [
            "grant Scout only missing",
            "grant Scout only balancedDiet 0",
            "grant Scout only balancedDiet 41",
            "grant Scout from diamonds 1",
            "grant Scout everything diamonds",
            "revoke @s everything",
            "revoke Scout only",
            "grant Scout through",
            "grant Scout only diamonds 1 extra",
        ] {
            assert!(parse(args, Role::Console, &mut "").is_err(), "{args}");
        }
    }
}
