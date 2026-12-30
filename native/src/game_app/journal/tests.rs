use super::*;

impl Journal {
    fn advance(&mut self, slots: usize, now: Instant) -> Option<JournalCue> {
        self.update_notices(
            slots,
            now,
            crate::preferences::Preferences::default().notice_time(),
        )
    }
}

#[test]
fn the_chosen_notice_time_counts_only_visible_time_for_each_award_and_recipe() {
    for millis in [2500, 8500, 50000] {
        let span = Duration::from_millis(millis);
        let start = Instant::now();
        let mut progress = Progress::default();
        progress.award(Goal::Iron);
        progress.award(Goal::Diamonds);
        let mut j = Journal::default();
        j.observe(&progress);
        j.recipe_elapsed = Some(Duration::ZERO);
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(j.update_notices(1, start, span), Some(JournalCue::Show));
        j.update_notices(1, at(millis - 1), span);
        assert!(j.messages().next().unwrap().ends_with(Goal::Iron.title()));
        j.update_notices(0, at(millis - 1), span);
        assert_eq!(j.update_notices(1, at(2 * millis - 1), span), None);
        assert!(j.messages().next().unwrap().ends_with(Goal::Iron.title()));
        assert_eq!(
            j.update_notices(2, at(2 * millis), span),
            Some(JournalCue::Show)
        );
        j.update_notices(2, at(3 * millis - 1), span);
        let lines: Vec<_> = j.messages().collect();
        assert!(lines[0].ends_with(Goal::Diamonds.title()));
        assert_eq!(lines[1], "New recipes in the recipe guide");
        assert_eq!(
            j.update_notices(2, at(3 * millis), span),
            Some(JournalCue::Hide)
        );
        assert_eq!(j.messages().next(), None);
    }
}

#[test]
fn a_correction_is_quiet_and_rearms_only_the_retracted_achievement() {
    use rustcraft_survival::life::{AchievementEdit, AchievementSelection, Explorer};
    let mut j = Journal::default();
    let mut a = Explorer::default();
    let start = Instant::now();
    a.journal.award(Goal::Iron);
    a.journal.award(Goal::Diamonds);
    let older = a.journal.clone();
    j.observe(&a.journal);
    j.advance(2, start);
    assert_eq!(j.messages().count(), 2);
    let remove = AchievementEdit {
        grant: false,
        selection: AchievementSelection::Only(Goal::Diamonds, None),
    };
    assert_eq!(remove.apply(&mut a), Ok(1));
    j.observe(&a.journal);
    j.observe(&older);
    j.advance(2, start);
    assert_eq!(j.messages().count(), 1);
    assert!(j.messages().next().unwrap().ends_with(Goal::Iron.title()));
    let everything = AchievementEdit {
        grant: true,
        selection: AchievementSelection::Everything,
    };
    assert_eq!(everything.apply(&mut a), Ok(GOALS.len() - 1));
    j.observe(&a.journal);
    j.advance(2, start + Duration::from_secs(6));
    j.advance(2, start + Duration::from_secs(12));
    assert_eq!(j.messages().count(), 0);
    // No intermediate snapshot between the revocation and the new pickup.
    assert_eq!(remove.apply(&mut a), Ok(1));
    a.received_item(rustcraft_survival::Stack::one(264));
    j.observe(&a.journal);
    j.observe(&older);
    j.observe(&a.journal);
    j.advance(2, start + Duration::from_secs(13));
    assert_eq!(j.messages().count(), 1);
    assert!(
        j.messages()
            .next()
            .unwrap()
            .ends_with(Goal::Diamonds.title())
    );
}

#[test]
fn an_unrelated_revoke_between_frames_keeps_unseen_pickups_and_reearned_awards() {
    use rustcraft_survival::life::{AchievementEdit, AchievementSelection, Explorer};
    let mut a = Explorer::default();
    a.journal.award(Goal::Iron);
    a.journal.award(Goal::Wood);
    let mut j = Journal::start(a.journal.completed());
    let revoke = |a: &mut Explorer, g| {
        let change = AchievementEdit {
            grant: false,
            selection: AchievementSelection::Only(g, None),
        };
        assert_eq!(change.apply(a), Ok(1));
    };
    a.received_item(rustcraft_survival::Stack::one(264));
    revoke(&mut a, Goal::Iron);
    a.received_item(rustcraft_survival::Stack::one(265));
    revoke(&mut a, Goal::Wood);
    j.observe(&a.journal);
    j.observe(&a.journal);
    j.advance(3, Instant::now());
    let messages = j.messages().collect::<Vec<_>>();
    assert_eq!(messages.len(), 2);
    assert!(messages[0].ends_with(Goal::Iron.title()));
    assert!(messages[1].ends_with(Goal::Diamonds.title()));
}

#[test]
fn awards_never_queue_behind_recipes_even_with_one_visible_slot() {
    let mut j = Journal::default();
    let now = Instant::now();
    let at = |s| now + Duration::from_secs(s);
    let lesson = |p: &Progress, count: u32| {
        let mut data = serde_json::to_value(p).unwrap();
        data["learned"] = serde_json::json!((1..=count).collect::<Vec<_>>());
        serde_json::from_value::<Progress>(data).unwrap()
    };
    let mut p = lesson(&Progress::default(), 1);
    j.observe(&p);
    j.advance(1, at(0));
    assert_eq!(j.messages().next(), Some("New recipes in the recipe guide"));
    p.award(Goal::Iron);
    j.observe(&p);
    j.advance(1, at(2));
    assert!(j.messages().next().unwrap().ends_with(Goal::Iron.title()));
    j.advance(1, at(7));
    assert_eq!(j.messages().next(), Some("New recipes in the recipe guide"));
    j.advance(1, at(10));
    assert_eq!(j.messages().next(), None);
    p = lesson(&p, 2);
    p.award(Goal::Diamonds);
    j.observe(&p);
    j.observe(&lesson(&p, 5));
    j.advance(1, at(12));
    assert!(
        j.messages()
            .next()
            .unwrap()
            .ends_with(Goal::Diamonds.title())
    );
    j.advance(3, at(13));
    assert_eq!(j.messages().count(), 2);
    j.advance(3, at(18));
    assert_eq!(j.messages().next(), None);
}

#[test]
fn a_visible_batch_sounds_once_and_a_waiting_challenge_is_silent_until_shown() {
    let mut j = Journal::default();
    let now = Instant::now();
    let at = |s| now + Duration::from_secs(s);
    let mut p = Progress::default();
    for goal in [Goal::Diamonds, Goal::Froglights, Goal::Elytra] {
        p.award(goal);
    }
    j.observe(&p);
    assert_eq!(j.advance(0, at(0)), None);
    assert_eq!(j.advance(1, at(4)), Some(JournalCue::Show));
    assert_eq!(j.advance(0, at(4)), None);
    assert_eq!(j.advance(1, at(4)), None);
    assert_eq!(j.advance(1, at(8)), None);
    // A challenge and an ordinary goal replace the expired notice together.
    assert_eq!(j.advance(3, at(9)), Some(JournalCue::Challenge));
    assert_eq!(j.advance(1, at(9)), None);
    assert_eq!(j.advance(3, at(9)), None);
    assert_eq!(j.advance(3, at(14)), Some(JournalCue::Hide));
    assert_eq!(j.advance(3, at(15)), None);
    assert_eq!(Journal::start(p.completed()).advance(3, now), None);
}

#[test]
fn notice_labels_distinguish_challenges_even_without_xp() {
    let mut j = Journal::default();
    let mut p = Progress::default();
    for g in [Goal::Diamonds, Goal::Froglights, Goal::Elytra] {
        p.award(g);
    }
    j.observe(&p);
    j.advance(3, Instant::now());
    assert_eq!(
        j.messages().collect::<Vec<_>>(),
        [
            format!("Achievement unlocked · {}", Goal::Diamonds.title()),
            format!("Challenge complete · {}", Goal::Froglights.title()),
            format!("Goal reached · {}", Goal::Elytra.title()),
        ]
    );
}

#[test]
fn introductory_entries_update_quietly_without_delaying_a_simultaneous_award() {
    let mut j = Journal::default();
    let mut p = Progress::default();
    let t = Instant::now();
    for goal in [Goal::Bench, Goal::Eat] {
        p.award(goal);
        j.observe(&p);
        assert_eq!(j.seen, p.completed());
        assert_eq!(j.advance(1, t), None);
        assert_eq!(j.messages().next(), None);
    }
    p.award(Goal::Adventure);
    p.award(Goal::Enemy);
    j.observe(&p);
    assert_eq!(j.seen, p.completed());
    assert_eq!(j.advance(1, t), Some(JournalCue::Show));
    assert!(j.messages().next().unwrap().ends_with(Goal::Enemy.title()));
    assert_eq!(
        j.advance(1, t + Duration::from_secs(5)),
        Some(JournalCue::Hide)
    );
    j.observe(&p);
    assert_eq!(j.advance(1, t + Duration::from_secs(6)), None);
    assert_eq!(j.messages().next(), None);
    for arrival in [Goal::Nether, Goal::End] {
        assert!(arrival.show_toast() && arrival.announce_to_chat());
    }
    assert!(Goal::Pack.show_toast() && !Goal::Pack.announce_to_chat());
}

#[test]
fn batches_across_all_words_queue_once_and_pause_for_hidden_frames() {
    let mut p = Progress::default();
    p.award(Goal::Pack);
    let mut j = Journal::start(p.completed());
    let t = Instant::now();
    j.advance(1, t);
    assert_eq!(j.messages().next(), None);
    for g in [Goal::Wood, Goal::Tame, Goal::Gateway] {
        p.award(g);
    }
    j.observe(&p);
    j.observe(&p);
    j.advance(0, t);
    assert_eq!(j.messages().next(), None);
    let at = |s| t + Duration::from_secs(s);
    j.advance(1, at(60));
    assert!(j.messages().next().unwrap().ends_with(Goal::Wood.title()));
    j.advance(0, at(61));
    j.advance(1, at(300));
    assert!(j.messages().next().unwrap().ends_with(Goal::Wood.title()));
    j.advance(1, at(305));
    assert!(j.messages().next().unwrap().ends_with(Goal::Tame.title()));
    j.advance(1, at(310));
    assert!(
        j.messages()
            .next()
            .unwrap()
            .ends_with(Goal::Gateway.title())
    );
    j.advance(1, at(315));
    assert_eq!(j.messages().next(), None);
    let mut rejoined = Journal::start(p.completed());
    rejoined.observe(&p);
    rejoined.advance(1, at(316));
    assert_eq!(rejoined.messages().next(), None);
}

#[test]
fn each_visible_award_gets_five_seconds_when_the_screen_shrinks_mid_batch() {
    let mut j = Journal::default();
    let mut p = Progress::default();
    let now = Instant::now();
    let at = |s| now + Duration::from_secs(s);
    p.award(Goal::Wood);
    j.observe(&p);
    j.advance(3, now);
    let older = p.clone();
    for g in [Goal::Furnace, Goal::Tame, Goal::Gateway] {
        p.award(g);
    }
    j.observe(&p);
    j.advance(3, at(3));
    assert_eq!(j.messages().count(), 3);
    j.advance(1, at(4));
    assert!(j.messages().next().unwrap().ends_with(Goal::Wood.title()));
    j.advance(1, at(5));
    assert!(
        j.messages()
            .next()
            .unwrap()
            .ends_with(Goal::Furnace.title())
    );
    j.advance(1, at(9));
    assert!(j.messages().next().unwrap().ends_with(Goal::Tame.title()));
    j.advance(3, at(10));
    assert_eq!(j.messages().count(), 2);
    j.advance(3, at(13));
    assert!(
        j.messages()
            .next()
            .unwrap()
            .ends_with(Goal::Gateway.title())
    );
    // An out-of-order snapshot cannot queue the same award twice.
    j.observe(&older);
    j.observe(&p);
    j.advance(3, at(15));
    assert_eq!(j.messages().count(), 0);
}

fn draw(
    ctx: &egui::Context,
    size: egui::Vec2,
    mut render: impl FnMut(&egui::Context),
) -> Vec<String> {
    let mut labels = Vec::new();
    for _ in 0..3 {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            &mut render,
        );
        labels.clear();
        for clipped in output.shapes {
            if let egui::Shape::Text(t) = clipped.shape {
                let rect = t.visual_bounding_rect();
                if clipped.clip_rect.contains(rect.center()) {
                    assert!(
                        rect.left() >= -1. && rect.right() <= size.x + 1.,
                        "{:?} {:?}",
                        t.galley.text(),
                        rect
                    );
                    labels.push(t.galley.text().to_owned());
                }
            }
        }
    }
    labels
}

#[test]
fn shortcut_returns_to_play_only_when_opened_from_play() {
    use crate::preferences::Preferences;
    let prefs: Preferences = serde_json::from_str(r#"{"bindings":{"achievements":"K"}}"#).unwrap();
    let mut j = Journal {
        stats_page: true,
        ..Journal::default()
    };
    let key = |j: &Journal, key, repeat, focused| {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            focused,
            events: vec![egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        if repeat {
            // egui computes repeat from the keys held on the previous pass.
            let _ = ctx.run(input.clone(), |_| {});
        }
        ctx.begin_pass(input);
        let hit = j.shortcut_pressed(&ctx, &prefs);
        let _ = ctx.end_pass();
        hit
    };
    assert!(!key(&j, egui::Key::K, false, true));
    j.open_from_play();
    assert!(j.open && !j.stats_page);
    assert!(!key(&j, egui::Key::L, false, true));
    assert!(!key(&j, egui::Key::K, true, true));
    assert!(!key(&j, egui::Key::K, false, false));
    assert!(key(&j, egui::Key::K, false, true));
    assert!(j.close());
    assert!(!j.open);
    j.open = true;
    assert!(!j.close());
}

#[test]
fn controller_focus_cannot_trigger_a_rebound_journal_key() {
    use crate::{game_app::pad_ui, preferences::Preferences};
    let prefs: Preferences =
        serde_json::from_str(r#"{"bindings":{"achievements":"Tab"}}"#).unwrap();
    let ctx = egui::Context::default();
    let mut journal = Journal::default();
    journal.open_from_play();
    ctx.begin_pass(egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    });
    assert!(journal.shortcut_pressed(&ctx, &prefs));
    ctx.data_mut(|data| {
        data.insert_temp(
            pad_ui::id(),
            pad_ui::Navigation {
                active: true,
                initial_focus: true,
                ..Default::default()
            },
        )
    });
    assert!(!journal.shortcut_pressed(&ctx, &prefs));
    let _ = ctx.end_pass();
}

#[test]
fn only_visible_full_size_notices_draw_badges_and_the_recipe_row_stays_plain() {
    let ctx = egui::Context::default();
    let mut journal = Journal::default();
    let mut p = Progress::default();
    p.award(Goal::Iron);
    p.award(Goal::NetheriteHoe);
    journal.observe(&p);
    journal.recipe_elapsed = Some(Duration::ZERO);
    let now = Instant::now();
    let mut render = |slots, width, compact| {
        journal.advance(slots, now);
        // CentralPanel fills the viewport, so size the actual viewport
        // before laying out the HUD rows.
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 400.),
            )),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    assert_eq!(ui.available_width(), width);
                    for (index, text) in journal.messages().enumerate() {
                        journal.message_row(ui, index, text.into(), compact);
                    }
                });
        });
        output
            .shapes
            .iter()
            .filter(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(r)
                if r.rect.size() == egui::Vec2::splat(24.))
            })
            .count()
    };
    assert_eq!(render(3, 480., false), 2);
    assert_eq!(render(1, 480., false), 1);
    assert_eq!(render(1, 480., true), 0);
    assert_eq!(render(1, 180., false), 0);
    assert_eq!(render(0, 480., false), 0);
}

#[test]
fn paths_draw_each_link_between_its_two_icons_even_after_filtering() {
    use Goal::*;
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    let mut p = Progress::default();
    for goal in [Iron, Stone, BetterPick] {
        p.award(goal);
    }
    for filtered in [false, true] {
        let selected = Journal {
            paths: true,
            remaining_only: filtered,
            ..Default::default()
        };
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(242., 4096.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    crate::game_app::theme::menu_style(ui);
                    selected.section_rows(ui, &p, Bench.section());
                });
            },
        );
        let mut icons = Vec::new();
        let mut ends = Vec::new();
        for painted in output.shapes {
            match painted.shape {
                egui::Shape::Rect(r) if r.rect.size() == egui::Vec2::splat(24.) => {
                    icons.push(r.rect)
                }
                egui::Shape::LineSegment { points: [a, b], .. } if a.y == b.y && a.x < b.x => {
                    ends.push(b)
                }
                _ => (),
            }
        }
        let visible = GOALS
            .iter()
            .copied()
            .filter(|&g| path_section(g) == Bench.section() && (!filtered || !p.has(g)))
            .collect::<Vec<_>>();
        assert_eq!(icons.len(), visible.len());
        assert_eq!(
            ends.len(),
            branches(&visible)
                .iter()
                .filter(|(_, parent)| parent.is_some())
                .count()
        );
        assert!(
            ends.iter()
                .all(|end| icons.iter().any(|icon| icon.left_center() == *end))
        );
    }
}

#[test]
fn paths_keep_the_original_links_and_count_each_shared_arrival_once() {
    use Goal::*;
    let normal = Journal::default();
    assert_ne!(normal.section(IronPick), normal.section(Diamonds));
    let journal = Journal {
        paths: true,
        ..Default::default()
    };
    for goal in [
        IronPick,
        Diamonds,
        Table,
        Nether,
        CureVillager,
        Stronghold,
        End,
    ] {
        assert_eq!(journal.section(goal), Bench.section(), "{goal:?}");
    }
    let sizes = Goal::SECTIONS.map(|section| {
        let goals: Vec<_> = GOALS
            .iter()
            .copied()
            .filter(|&g| journal.section(g) == section)
            .collect();
        for (goal, parent) in branches(&goals) {
            // The two arrival references are shown at the top of their
            // branches. Every other step connects to its direct parent.
            let expected = goal
                .path_parent()
                .filter(|&p| !matches!(p, Nether | End) || p.section() != section);
            assert_eq!(parent, expected, "{section} {goal:?}");
        }
        goals.len()
    });
    assert_eq!(sizes, [31, 0, 44, 31, 23, 9]);
    assert_eq!(sizes.iter().sum::<usize>(), GOALS.len());
}

#[test]
fn paths_keep_descendants_visible_across_filtered_parents_and_section_boundaries() {
    use Goal::*;
    assert_eq!(
        branches(&[Pack, Bench, IronPick, Diamonds, Nether]),
        vec![
            (Pack, None),
            (Bench, None),
            (IronPick, Some(Bench)),
            (Diamonds, Some(IronPick)),
            (Nether, Some(Bench))
        ]
    );
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    let journal = Journal {
        paths: true,
        remaining_only: true,
        ..Journal::default()
    };
    let render = |p: &Progress, section: &str| {
        draw(&ctx, egui::vec2(242., 4096.), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                crate::game_app::theme::menu_style(ui);
                journal.section_rows(ui, p, section);
            });
        })
    };
    let mut p = Progress::default();
    p.award(Wood);
    p.award(Iron);
    for section in Goal::SECTIONS {
        let labels = render(&p, section);
        for entry in [Nether, End] {
            let related = format!("Related · {} ({})", entry.title(), Bench.section());
            assert_eq!(labels.contains(&related), entry.section() == section);
        }
        for g in GOALS.iter().filter(|&&g| path_section(g) == section) {
            let found = labels.iter().filter(|s| s.starts_with(g.title())).count();
            assert_eq!(found, usize::from(!p.has(*g) && !g.secret()), "{g:?}");
        }
    }
    for (entry, child) in [(Nether, Fortress), (End, DragonKill)] {
        p.award(entry);
        let labels = render(&p, entry.section());
        assert!(!labels.iter().any(|s| s.contains(entry.title())));
        assert!(labels.contains(&child.title().to_owned()));
    }
}

#[test]
fn secrets_can_be_revealed_and_completed_ones_move_to_the_regular_list() {
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    let journal = Journal::default();
    let render = |p: &Progress, section: &str| {
        // Revealing everything also expands the monster and biome lists
        // above the secrets. Include those rows in the painted viewport.
        draw(&ctx, egui::vec2(320., 4096.), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                crate::game_app::theme::menu_style(ui);
                journal.section_rows(ui, p, section);
            });
        })
    };
    let mut p = Progress::default();
    assert_eq!(GOALS.iter().filter(|g| g.secret()).count(), 8);
    let hidden = render(&p, Goal::Hero.section());
    assert!(hidden.contains(&"2 secrets".to_owned()));
    assert!(!hidden.iter().any(|s| s.contains(Goal::Hero.title())));
    p.award(Goal::Hero);
    let found = render(&p, Goal::Hero.section());
    assert!(
        found
            .iter()
            .any(|s| s.starts_with("Completed") && s.contains(Goal::Hero.title()))
    );
    assert!(found.contains(&"1 secret".to_owned()));
    assert!(
        !found
            .iter()
            .any(|s| s.contains(Goal::VoluntaryExile.title()))
    );
    ctx.memory_mut(|m| m.set_everything_is_visible(true));
    assert!(render(&p, Goal::Hero.section()).contains(&Goal::VoluntaryExile.title().to_owned()));
    let empty = Progress::default();
    for section in Goal::SECTIONS {
        let revealed = render(&empty, section);
        for goal in GOALS
            .iter()
            .filter(|g| g.secret() && g.section() == section)
        {
            let shown = revealed.iter().filter(|s| s.starts_with(goal.title()));
            assert_eq!(shown.count(), 1, "{section} {goal:?}");
        }
    }
}

#[test]
fn player_journal_renders_a_real_count_filter_and_independent_statistics() {
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    let mut p = Progress::default();
    p.award(Goal::Wood);
    p.award(Goal::SafeLightning);
    let mut j = Journal::start(p.completed());
    for width in [320., 1280.] {
        let size = egui::vec2(width, 720.);
        j.stats_page = false;
        for hide in [false, true] {
            j.remaining_only = hide;
            let labels = draw(&ctx, size, |ctx| j.window(ctx, &p));
            assert!(
                labels.contains(&format!("2 of {} completed", GOALS.len())),
                "{labels:?}"
            );
            assert_eq!(
                labels.contains(&format!("Completed · {}", Goal::Wood.title())),
                !hide
            );
            assert!(labels.contains(&Goal::Bench.title().to_owned()));
        }
        j.stats_page = true;
        let stats = draw(&ctx, size, |ctx| j.window(ctx, &p));
        assert!(stats.iter().any(|s| s.starts_with("Time played")));
        assert!(!stats.contains(&Goal::Bench.title().to_owned()));
    }
}

#[test]
fn checklists_wrap_at_phone_width_and_only_show_unfinished_components() {
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    ctx.memory_mut(|m| m.set_everything_is_visible(true));
    let mut player = rustcraft_survival::life::Explorer::default();
    player.received_item(rustcraft_survival::Stack::one(680));
    let p = &player.journal;
    for &g in GOALS.iter().filter(|g| g.required() > 1) {
        let labels = draw(&ctx, egui::vec2(242., 1200.), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                crate::game_app::theme::menu_style(ui);
                goal_row(ui, p, g, g.section());
            });
        });
        assert!(
            labels
                .iter()
                .any(|label| label.contains(&format!("{}/{}", p.count(g), g.required()))),
            "{g:?} {labels:?}"
        );
        if g.xp() > 0 {
            assert!(labels.iter().any(|s| s.contains(&format!("{} XP", g.xp()))));
        }
        let missing = p.remaining(g).collect::<Vec<_>>().join(", ");
        assert!(
            labels.contains(&format!("Remaining · {missing}")),
            "{g:?} {labels:?}"
        );
    }
}
