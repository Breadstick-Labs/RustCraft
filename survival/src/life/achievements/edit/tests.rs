use super::*;
use crate::Stack;
use Selection::*;

fn edit(a: &mut Explorer, grant: bool, selection: Selection) -> usize {
    AchievementEdit { grant, selection }.apply(a).unwrap()
}

#[test]
fn branch_corrections_never_complete_a_sibling() {
    use Goal::*;
    for (selection, parents, children) in [
        (Only(Diamonds, None), false, false),
        (Until(Diamonds), true, false),
        (From(Diamonds), false, true),
        (Through(Diamonds), true, true),
    ] {
        let mut a = Explorer::default();
        let changed = edit(&mut a, true, selection);
        assert_eq!(edit(&mut a, true, selection), 0);
        assert!(a.journal.has(Diamonds));
        for ancestor in [Bench, Stone, BetterPick, Iron, IronPick] {
            assert_eq!(a.journal.has(ancestor), parents, "{ancestor:?}");
        }
        for child in [DiamondArmor, Enchant, Table, HeavyHit, Library] {
            assert_eq!(a.journal.has(child), children, "{child:?}");
        }
        for separate in [Pack, Sword, IronArmor, Obsidian, Nether, ReturnFire] {
            assert!(!a.journal.has(separate), "{separate:?}");
        }
        a.achieve(IronArmor);
        assert_eq!(edit(&mut a, false, selection), changed);
        assert_eq!(edit(&mut a, false, selection), 0);
        assert!(a.journal.has(IronArmor));
        assert!(!a.journal.has(Diamonds));
    }
}

#[test]
fn branch_edits_follow_the_journal_across_sections_without_touching_siblings() {
    use Goal::*;
    for (root, children, sibling) in [
        (Sleep, &[OverworldTour, PowderWalk, MeadowMusic][..], Trade),
        (Trade, &[HighTrade, SummonGolem], Sleep),
        (Sow, &[Diet, NetheriteHoe], Tame),
        (ShootArrow, &[Snipe, Bullseye], Totem),
        (Fortress, &[Rod, LocalBrewery, WitherSkull], Bastion),
        (Stronghold, &[End, DragonKill, DragonBreath], Fortress),
        (BoostStrider, &[NetherTour, StriderLava], NetheriteArmor),
    ] {
        let mut a = Explorer::default();
        let n = edit(&mut a, true, From(root));
        for &child in children {
            assert!(a.journal.has(child), "{root:?} to {child:?}");
        }
        assert!(!a.journal.has(sibling));
        assert_eq!(edit(&mut a, false, From(root)), n);
        assert_eq!(a.journal.completed().since(Default::default()).count(), 0);
    }
}

#[test]
fn corrections_round_trip_every_step_without_resetting_its_neighbors() {
    for &goal in GOALS {
        let mut a = Explorer::default();
        let n = goal.required();
        assert_eq!(edit(&mut a, true, Only(goal, Some(n))), 0);
        assert_eq!(edit(&mut a, false, Only(goal, Some(n))), 0);
        assert_eq!(edit(&mut a, true, Only(goal, None)), 1);
        for step in 0..n {
            let selection = Only(goal, Some(step));
            let before = (a.gear.levels, a.gear.progress);
            assert_eq!(edit(&mut a, false, selection), 1);
            assert_eq!(edit(&mut a, false, selection), 0);
            assert_eq!(before, (a.gear.levels, a.gear.progress));
            a.journal = serde_json::from_value(serde_json::to_value(&a.journal).unwrap()).unwrap();
            assert_eq!(a.journal.count(goal), u32::from(n - 1));
            if n > 1 {
                assert_eq!(a.journal.remaining(goal).count(), 1);
                assert_eq!(edit(&mut a, true, Only(goal, Some((step + 1) % n))), 0);
            }
            assert_eq!(edit(&mut a, true, selection), 1);
            assert!(a.journal.has(goal));
        }
    }
}

#[test]
fn a_bulk_grant_pays_once_without_announcing_the_whole_journal() {
    let mut a = Explorer::default();
    a.recover_inventory_progress();
    a.journal.ticks = 44;
    a.journal.made.insert(265, 7);
    let initial = a.journal.completed();
    assert_eq!(edit(&mut a, true, Everything), GOALS.len());
    assert_eq!(edit(&mut a, true, Everything), 0);
    let all = a.journal.completed();
    assert_eq!(a.journal.notice_baseline(initial), Some(all));
    assert_eq!(a.public_achievements().since(initial).count(), 0);
    let mut reference = Explorer::default();
    reference.gear.gain(GOALS.iter().map(|g| g.xp()).sum());
    let expected = (reference.gear.levels, reference.gear.progress);
    assert_eq!(expected, (a.gear.levels, a.gear.progress));
    assert_eq!(edit(&mut a, false, Everything), GOALS.len());
    assert_eq!(expected, (a.gear.levels, a.gear.progress));
    assert_eq!(a.journal.ticks, 44);
    assert_eq!(a.journal.made[&265], 7);
    assert!(GOALS.iter().all(|&g| a.journal.count(g) == 0));
    a.received_item(Stack::one(265));
    assert!(a.public_achievements().has(Goal::Iron));
}

#[test]
fn a_revoked_goal_stays_revoked_until_a_new_event_even_after_loading() {
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(264));
    a.recover_inventory_progress();
    assert!(a.journal.has(Goal::Diamonds));
    assert_eq!(edit(&mut a, false, Only(Goal::Diamonds, None)), 1);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(264)));
    a = serde_json::from_value(serde_json::to_value(a).unwrap()).unwrap();
    a.recover_inventory_progress();
    assert!(!a.journal.has(Goal::Diamonds));
    a.received_item(Stack::one(4));
    assert!(!a.journal.has(Goal::Diamonds));
    a.received_item(Stack::one(264));
    assert!(a.public_achievements().has(Goal::Diamonds));
}
