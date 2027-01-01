use super::*;

#[test]
fn command_examples_and_aliases_round_trip_through_each_visible_registry() {
    let mut names = std::collections::BTreeSet::new();
    for spec in COMMANDS {
        for name in spec.names() {
            assert!(names.insert(name));
        }
    }
    for role in [
        Role::Solo,
        Role::SoloCheats,
        Role::AdminOnly,
        Role::CreativeOwner,
        Role::Guest,
        Role::SharedOwner,
        Role::Operator,
        Role::Console,
        Role::Agent,
    ] {
        let choices = suggest("/", 1, role, &[]).choices;
        for spec in COMMANDS {
            for name in spec.names() {
                assert_eq!(choices.iter().any(|n| n == name), spec.available(role));
                assert_eq!(help(role, name).is_ok(), spec.available(role));
                let example = spec.syntax(role).1.replacen(spec.name, name, 1);
                assert_eq!(
                    parse(&example, role).is_ok(),
                    spec.available(role),
                    "{example} {role:?}"
                );
            }
        }
    }
}

#[test]
fn solo_chat_never_needs_an_authority_edit_or_a_server() {
    for creative in [true, false] {
        let send = |s| {
            solo(
                s,
                if creative {
                    Role::CreativeOwner
                } else {
                    Role::Solo
                },
                |_| panic!("unexpected world edit"),
            )
        };
        assert_eq!(send("Found a cave").unwrap(), "<Owner> Found a cave");
        assert_eq!(send("/me waves").unwrap(), "* Owner waves");
        assert_eq!(send("  /list ").unwrap(), "Owner · Playing offline");
        assert_eq!(send("/help").unwrap().contains("/give"), creative);
        assert!(send("/? me").unwrap().contains("/me waves"));
        for s in [
            "/tell Guest private",
            "/help me extra",
            "/me",
            "/list extra",
            "/stop",
            "/unknown",
            "/",
        ] {
            assert!(send(s).is_err(), "{s}");
        }
        assert_eq!(send("/logic help items").is_ok(), creative);
    }
    assert!(solo("/give @s 4390:8", Role::Solo, |_| unreachable!()).is_err());
    assert_eq!(
        solo("/give @s 4390:8", Role::CreativeOwner, |edit| {
            let OwnerEdit::Creative(s) = edit else {
                panic!()
            };
            Ok(s.into())
        })
        .unwrap(),
        "/give @s 4390:8"
    );
}

#[test]
fn boss_egg_gift_needs_private_creative_ownership_and_an_exact_id() {
    let line = "/give @s 383:190";
    let forwarded = solo(line, Role::CreativeOwner, |edit| {
        let OwnerEdit::Creative(command) = edit else {
            panic!()
        };
        Ok(command.into())
    });
    assert_eq!(forwarded.unwrap(), line);
    for role in [Role::Solo, Role::SoloCheats] {
        assert!(solo(line, role, |_| unreachable!()).is_err());
    }
    for other in ["/give @s 383:0190", "/give @s 383:190 2", "/give @s 383:1"] {
        assert!(solo(other, Role::CreativeOwner, |_| unreachable!()).is_err());
    }
}

#[test]
fn completion_replaces_a_whole_word_at_a_unicode_caret_and_filters_duplicates() {
    let names = ["水辺", "TwIn", "Twin", "Another player"].map(String::from);
    for (line, caret, choice, completed) in [
        ("/he", 3, "help", "/help"),
        ("/heXX list", 3, "help", "/help list"),
        ("/help m", 7, "me", "/help me"),
        ("/w 水 hi", 4, "水辺", "/w 水辺 hi"),
        ("/time set n", 11, "night", "/time set night"),
    ] {
        let mut line = line.to_string();
        let hints = suggest(&line, caret, Role::Operator, &names);
        assert!(hints.choices.iter().any(|s| s == choice));
        line.replace_range(hints.replace, choice);
        assert_eq!(line, completed);
    }
    assert_eq!(suggest("/msg ", 5, Role::Guest, &names).choices, ["水辺"]);
    assert!(suggest("/help ti", 8, Role::Guest, &[]).choices.is_empty());
    assert!(
        suggest("/time set x", 11, Role::Operator, &[])
            .error
            .is_some()
    );
}

#[test]
fn solo_owner_help_and_edits_respect_the_live_world() -> Result<()> {
    use rustcraft_survival::{
        life::{Explorer, Life, Ride, Station},
        progress::Mode,
    };
    use rustcraft_voxel::{World, player::Player};
    let mut world = World::new(12);
    let player = Player::new(12);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut execute = |actor: &mut Explorer| {
        solo("/give @s 4390:8", Role::CreativeOwner, |edit| {
            let OwnerEdit::Creative(line) = edit else {
                panic!()
            };
            life.owner_logic(&mut world, actor, &player, line)
                .map_err(anyhow::Error::msg)
        })
    };
    for mode in [Mode::Survival, Mode::Hardcore] {
        actor.mode = mode;
        assert!(execute(&mut actor).is_err());
    }
    actor.mode = Mode::Creative;
    actor.station = Station::Pack;
    assert!(execute(&mut actor).is_err());
    actor.station = Station::Closed;
    actor.mount = Some(Ride::Horse(1));
    assert!(execute(&mut actor).is_err());
    actor.mount = None;
    assert!(actor.pack.items.belt.iter().all(Option::is_none));
    assert!(execute(&mut actor)?.contains("4390:8"));
    assert!(
        actor
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|s| s.id == 4390 && s.count == 1 && s.meta == 9)
    );
    for (query, needle) in [
        ("/help test", "/test help"),
        ("/logic help items", "4390"),
        ("/help give", "/give @s 4390:8"),
        ("/test help", "4400"),
    ] {
        assert!(solo(query, Role::CreativeOwner, |_| unreachable!())?.contains(needle));
    }
    Ok(())
}

#[test]
fn validation_identifies_argument_instead_of_the_word_under_the_caret() {
    for (line, token) in [
        ("/give Scout junk 2", "junk"),
        ("/give Scout 264 65", "65"),
        ("/time set dusk", "dusk"),
        ("/help list extra", "extra"),
        ("/whitelist add", "Missing argument"),
        ("/whitelist invalid Joe", "invalid"),
    ] {
        assert!(correction(line, Role::Operator).unwrap().starts_with(token));
    }
    assert!(correction("/time set day", Role::Guest).is_none());
    assert!(correction("/give @s 264", Role::CreativeOwner).is_some());
    assert!(correction("/give @s 4390:8", Role::CreativeOwner).is_none());
}

#[test]
fn trailing_and_incomplete_input_cannot_request_an_action() {
    for line in [
        "stop now",
        "save-all now",
        "whitelist on Guest",
        "allowlist list extra",
        "help list extra",
        "give Scout 264 1 x",
        "tp Scout",
        "time set night x",
        "tell Miner",
        "logic inspect extra",
        "test reset extra",
        "me",
        "say",
    ] {
        assert!(parse(line, Role::Operator).is_err(), "{line}");
    }
    assert_eq!(time("set night").unwrap(), 13000);
    assert_eq!(time("9999").unwrap(), 9999);
    assert!(parse("logic inspect", Role::Console).is_err());
}

#[test]
fn stale_suggestions_cannot_grant_authority_or_block_new_permissions() {
    for role in [Role::Guest, Role::Agent, Role::SharedOwner] {
        for text in ["/give Scout 264", "/time set night", "/help time", "/? op"] {
            assert!(correction(text, role).is_none());
            assert!(parse(&text[1..], role).is_err());
            assert!(parse(&text[1..], Role::Operator).is_ok());
        }
        for query in ["help tell", "help msg", "? w"] {
            assert!(
                matches!(parse(query, role), Ok(Parsed::Help(s)) if s.contains("Also /msg, /w"))
            );
        }
    }
}

#[test]
fn offline_cheats_recheck_the_world_switch_before_mutating() {
    for (role, allowed) in [
        (Role::Solo, false),
        (Role::SoloCheats, true),
        (Role::CreativeOwner, true),
        (Role::Solo, false),
    ] {
        let mut clock = 6000;
        assert_eq!(
            suggest("/ti", 3, role, &[])
                .choices
                .contains(&"time".into()),
            allowed
        );
        assert_eq!(help(role, "time").is_ok(), allowed);
        let before = clock;
        let result = solo("/time set night", role, |edit| {
            let OwnerEdit::Time(time) = edit else {
                panic!()
            };
            clock = time;
            Ok(String::new())
        });
        assert_eq!(result.is_ok(), allowed);
        assert_eq!(clock, if allowed { 13000 } else { before });
        assert!(solo("/cheats on", role, |_| unreachable!()).is_err());
    }
}

#[test]
fn summon_commands_and_their_completions_need_an_in_world_editor() {
    for role in [
        Role::CreativeOwner,
        Role::Operator,
        Role::Console,
        Role::Solo,
        Role::SoloCheats,
        Role::AdminOnly,
        Role::Guest,
        Role::SharedOwner,
        Role::Agent,
    ] {
        let allowed = matches!(role, Role::CreativeOwner | Role::Operator);
        assert_eq!(
            parse("logic summon mannequin waving", role).is_ok(),
            allowed,
            "{role:?}"
        );
        assert_eq!(
            parse("logic summon rabbit killer", role).is_ok(),
            allowed,
            "{role:?}"
        );
        for kind in ["giant", "illusioner"] {
            assert_eq!(
                parse(&format!("logic summon {kind}"), role).is_ok(),
                allowed
            );
            assert!(parse(&format!("logic summon {kind} young"), role).is_err());
        }
        for (text, word) in [
            ("/logic c", "cart"),
            ("/logic cart ", "night"),
            ("/logic s", "summon"),
            ("/logic summon ", "rabbit"),
            ("/logic summon ", "giant"),
            ("/logic summon ", "illusioner"),
            ("/logic summon rabbit ", "killer"),
            ("/logic summon ", "mannequin"),
            ("/logic summon mannequin ", "waving"),
        ] {
            let choices = suggest(text, text.len(), role, &[]).choices;
            assert_eq!(
                choices.iter().any(|s| s == word),
                allowed,
                "{text} {role:?}"
            );
        }
    }
}

#[test]
fn operators_can_grant_only_registered_single_book_ranks() -> Result<()> {
    use rustcraft_survival::{Inventory, Stack, creative};
    assert_eq!(gift("403")?, Stack::one(403));
    assert_eq!(gift("enchanted_book")?, Stack::one(403));
    let mut checked = 0;
    for (slot, stack, _) in creative::search("enchanted book") {
        let key = creative::key(slot.into()).unwrap();
        assert_eq!(gift(key)?, stack);
        let grant = Stack { count: 2, ..stack };
        let mut items = Inventory::default();
        assert!(grant.grantable());
        assert!(!grant.valid_for_transfer());
        assert!(items.insert_bulk(grant).is_none());
        assert_eq!(&items.belt[..2], &[Some(stack); 2]);
        checked += 1;
    }
    assert_eq!(checked, 81);
    for key in [
        "403:1",
        "enchanted_book_lure_4",
        "enchanted_book_unbreaking_0",
        "enchanted_book_1025",
        "enchanted_book_",
    ] {
        assert!(gift(key).is_err());
    }
    Ok(())
}
