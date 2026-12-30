use super::*;
use crate::alchemy::{Delivery, Formula, Grade, Kind};
use crate::progress::Mode;
use rustcraft_voxel::player::Player;
use villagers::{Career, Origin, Outfit, Profession};

const AIM: Aim = Aim {
    feet: WATCH,
    direction: [1., 0., 0.],
    hit: None,
    slot: 0,
    can_place: false,
};

fn actor(owner: u64) -> Explorer {
    Explorer {
        owner,
        ..Default::default()
    }
}

fn finale(level: u8) -> (Life, World) {
    let (mut l, w) = start(Difficulty::Easy, level);
    let r = &mut l.raids.0[0];
    r.wave = r.waves();
    r.cooldown = 0;
    (l, w)
}

fn opponent(l: &mut Life) -> u64 {
    l.entity([5.5, 116., 3.5], Body::Creature(Creature::Pillager), 1);
    let r = &mut l.raids.0[0];
    r.members.insert(l.next_id);
    r.total_health += 1;
    l.next_id
}

fn level(l: &Life, id: u64) -> u64 {
    let v = l.village_view(WATCH, id, &l.resident_views());
    assert!(v.valid());
    u64::from(v.hero_level)
}

#[test]
fn no_victory_no_reward_and_a_saved_result_cannot_pay_twice() {
    let (mut l, mut w) = finale(4);
    opponent(&mut l);
    let mut a = actor(17);
    assert!(l.attack(&mut w, AIM, 0, &mut a, 1));
    advance(&mut l, &mut w, 40);
    let p = Player::new(3);
    let observer = Observer::new(&a, &p);
    let mut lost = reload(&l);
    lost.entities.clear();
    lost.tick_raids(&mut w, &[observer]);
    assert_eq!(lost.raids.0[0].outcome, Outcome::Defeat);
    assert_eq!(level(&reload(&lost), 17), 0);
    l.tick_raids(&mut w, &[observer]);
    assert_eq!(level(&l, 17), 4);
    l.relics.clear_omen(17);
    l = reload(&l);
    l.tick_raids(&mut w, &[observer]);
    assert_eq!(level(&l, 17), 0);
}

#[test]
fn claims_and_viewers_cannot_add_extra_contributors_or_excess_power() {
    let (mut l, _) = finale(3);
    l.relics.award_hero(0, 2);
    let view = l.village_view(WATCH, 0, &l.resident_views());
    let mut v = serde_json::to_value(&view).unwrap();
    assert_eq!(
        serde_json::from_value::<recovery::VillageView>(v.clone()).unwrap(),
        view
    );
    v["hero_level"] = 6.into();
    assert!(
        !serde_json::from_value::<recovery::VillageView>(v.clone())
            .unwrap()
            .valid()
    );
    v.as_object_mut().unwrap().remove("hero_level");
    assert_eq!(
        serde_json::from_value::<recovery::VillageView>(v)
            .unwrap()
            .hero_level,
        0
    );
    let json = serde_json::to_value(l).unwrap();
    for bad in [vec![0u64, 0], (0..=256).collect()] {
        let mut state = json.clone();
        state["raids"][0]["contributors"] = serde_json::json!(bad);
        assert!(serde_json::from_value::<Life>(state).is_err());
    }
    for bad in [vec![0; 5], vec![1; 6], vec![48_001; 5]] {
        let mut state = json.clone();
        state["relics"]["heroes"]["0"] = serde_json::json!(bad);
        assert!(serde_json::from_value::<Life>(state).is_err());
    }
}

#[test]
fn discounts_add_to_cure_gratitude_and_cannot_reduce_payment_to_zero() {
    let quote = Profession::Farmer.offer().unwrap();
    for (tier, count) in [20, 14, 13, 12, 11, 9].into_iter().enumerate() {
        for grateful in [false, true] {
            let deal = quote.discounted(grateful, tier as u8);
            assert_eq!(deal.buys.count, count - u8::from(grateful));
            assert_eq!(deal.price, 1);
        }
    }
    let books = Profession::Librarian.offer().unwrap();
    assert_eq!(books.discounted(false, 1).price, 7);
    assert_eq!(books.discounted(false, 5).price, 5);
    assert_eq!(books.discounted(true, 5).price, 4);
    assert_eq!(books.discounted(false, 6).price, 9);
}

#[test]
fn only_present_contributors_share_victory_even_far_outside_the_village() {
    for power in [1, 5] {
        let (mut l, mut w) = finale(power);
        for id in [0, 17, 19, 21, 17] {
            opponent(&mut l);
            let i = l.entities.len() - 1;
            assert!(l.attack(&mut w, AIM, 0, &mut actor(id), i));
            assert_eq!(l.entities.len(), i);
        }
        // A kill outside the event never establishes eligibility.
        l.entity([5.5, 116., 3.5], Body::Creature(Creature::Pillager), 1);
        let i = l.entities.len() - 1;
        assert!(l.attack(&mut w, AIM, 0, &mut actor(23), i));
        l = reload(&l);
        advance(&mut l, &mut w, 40);
        assert_eq!(l.raids.0[0].outcome, Outcome::Ongoing);
        assert_eq!(level(&l, 17), 0);
        let mut p = Player::new(1);
        p.feet = [120.5, 116., 0.5];
        let mut creative = actor(0);
        creative.mode = Mode::Creative;
        let mut dead = actor(21);
        dead.vitals.health = 0;
        l.tick_players(
            &mut w,
            [
                (&creative, &p),
                (&actor(17), &p),
                (&dead, &p),
                (&actor(23), &p),
            ],
        );
        assert_eq!(l.raids.0[0].outcome, Outcome::Victory);
        l = reload(&l);
        for id in [0, 17, 19, 21, 23] {
            let mut participant = actor(id);
            l.record_progress(&mut participant, WATCH);
            assert_eq!(
                participant.journal.has(crate::progress::Goal::Hero),
                matches!(id, 0 | 17)
            );
            participant
                .gear
                .assert_xp(if matches!(id, 0 | 17) { 100 } else { 0 });
        }
        for id in [0, 17] {
            assert_eq!(level(&l, id), u64::from(power));
        }
        l.tick_players(&mut w, [(&actor(19), &p), (&actor(21), &p)]);
        for id in [19, 21, 23] {
            assert_eq!(level(&l, id), 0, "{id}");
        }
    }
}

#[test]
fn only_a_lethal_player_blast_or_shaft_contributes_to_raid_victory() {
    use crate::progress::Goal;
    for (tnt, player, wins) in [
        (true, Some(17), true),
        (true, None, false),
        (false, Some(17), false),
    ] {
        let (mut l, mut w) = finale(3);
        let mut shooter = actor(17);
        if tnt {
            // Keep the blast outside the lone villager's damage radius.
            let at = [12, 116, 3];
            assert!(l.change(&mut w, at, Block::Tnt));
            if player.is_some() {
                shooter.pack.items.belt[0] = Some(Stack::one(259));
                let aim = Aim {
                    feet: [9.5, 116., 3.5],
                    hit: Some((at, [11, 116, 3])),
                    can_place: true,
                    ..AIM
                };
                let out = l.act(&mut w, &mut shooter, aim, false, Some(Command::Use));
                assert_eq!(out.changed, Some(at));
            } else {
                assert!(l.machines.prime(&mut w, at, l.time));
            }
            l.time += 79;
        }
        let id = opponent(&mut l);
        l.recent_hits.credit(id, l.time, 17, true, false);
        if tnt {
            l.entities.last_mut().unwrap().at = [11.5, 116., 3.5];
        } else {
            // The physical hit leaves the raider alive. The second,
            // magical hit earns the archer loot but no raid contribution.
            l.entities.last_mut().unwrap().health = 12;
            let source = l.launch_projectile([3.5, 117., 3.5], [3., -1.2, 0.], 262, player);
            let tipped = Formula::find(Kind::Harming, Grade::Strong)
                .unwrap()
                .stack(Delivery::Tipped);
            l.alchemy.payloads.insert(source, tipped);
        }
        let mut p = Player::new(1);
        p.feet = [3.5, 116., 6.5];
        l = reload(&l);
        l.tick_players(&mut w, [(&shooter, &p)]);
        assert!(!l.entities.iter().any(|e| e.id == id && e.health > 0));
        l.deliver_progress(&mut shooter);
        assert!(shooter.journal.has(Goal::Enemy));
        assert_eq!(shooter.journal.has(Goal::ShootArrow), !tnt);
        assert!(!shooter.journal.has(Goal::Hero));
        l = reload(&l);
        for _ in 0..42 {
            l.time += 1;
            l.tick_spawners(&mut w, &[Observer::new(&shooter, &p)]);
        }
        assert_eq!(l.raids.0[0].outcome, Outcome::Victory);
        l.deliver_progress(&mut shooter);
        assert_eq!(shooter.journal.has(Goal::Hero), wins, "{tnt} {player:?}");
        shooter.gear.assert_xp(if wins { 100 } else { 0 });
    }
}

#[test]
fn player_arrows_and_splash_kills_count_but_unowned_shots_do_not() {
    for (item, owner) in [(262, Some(17)), (373, Some(17)), (262, None), (373, None)] {
        let (mut l, mut w) = finale(3);
        let id = opponent(&mut l);
        let source = l.launch_projectile([3.5, 117., 3.5], [3., -1.2, 0.], item, owner);
        if item == 373 {
            let stack = Formula::find(Kind::Harming, Grade::Base)
                .unwrap()
                .stack(Delivery::Splash);
            l.alchemy.payloads.insert(source, stack);
        }
        let mut p = Player::new(1);
        p.feet = [3.5, 116., 6.5];
        let shooter = actor(17);
        for _ in 0..3 {
            l.tick_players(&mut w, [(&shooter, &p)]);
        }
        assert!(
            !l.entities.iter().any(|e| e.id == id && e.health > 0),
            "{item} {owner:?}"
        );
        for _ in 0..42 {
            l.time += 1;
            l.tick_spawners(&mut w, &[Observer::new(&shooter, &p)]);
        }
        assert_eq!(l.raids.0[0].outcome, Outcome::Victory);
        assert_eq!(
            level(&l, 17),
            if owner.is_some() { 3 } else { 0 },
            "{item} {owner:?}"
        );
    }
}

#[test]
fn a_disconnected_thrower_cannot_rejoin_to_claim_raid_victory() {
    use crate::progress::Goal;
    for item in [262, 373] {
        let (mut l, mut w) = finale(3);
        let id = opponent(&mut l);
        let mut first = actor(17);
        let mut shooter = actor(18);
        l.recent_hits.credit(id, l.time, first.owner, true, false);
        let shot = l.launch_projectile([3.5, 117., 3.5], [3., -1.2, 0.], item, Some(shooter.owner));
        if item == 373 {
            let stack = Formula::find(Kind::Harming, Grade::Base)
                .unwrap()
                .stack(Delivery::Splash);
            l.alchemy.payloads.insert(shot, stack);
        }
        l.set_combat_roster(std::iter::once(first.owner));
        let mut p = Player::new(1);
        p.feet = [3.5, 116., 6.5];
        for _ in 0..3 {
            l.tick_players(&mut w, [(&first, &p)]);
        }
        assert!(!l.entities.iter().any(|e| e.id == id && e.health > 0));
        l.deliver_progress(&mut first);
        assert!(first.journal.has(Goal::Enemy), "{item}");
        assert!(!first.journal.has(Goal::ShootArrow));
        l.discard_offline_awards();
        l.set_combat_roster([first.owner, shooter.owner].into_iter());
        for _ in 0..42 {
            l.time += 1;
            l.tick_spawners(&mut w, &[Observer::new(&shooter, &p)]);
        }
        assert_eq!(l.raids.0[0].outcome, Outcome::Victory);
        l.deliver_progress(&mut shooter);
        assert!(!shooter.journal.has(Goal::Hero));
        assert!(!shooter.journal.has(Goal::Enemy));
    }
}

#[test]
fn hero_pays_the_discounted_price_and_a_bystander_needs_the_whole_lot() {
    let (mut l, mut w) = finale(5);
    opponent(&mut l);
    let mut buyer = actor(12);
    assert!(l.attack(&mut w, AIM, 0, &mut buyer, 1));
    let mut p = Player::new(1);
    p.feet = WATCH;
    advance(&mut l, &mut w, 40);
    l.time += 1;
    l.tick_spawners(&mut w, &[Observer::new(&buyer, &p)]);
    let e = &mut l.entities[0];
    e.form = Form::Villager {
        outfit: Outfit {
            origin: Origin::Desert,
            profession: Profession::Farmer,
        },
        exhausted: false,
    };
    l.careers.insert(e.id, Career::legacy(e));
    for (mut shopper, count, sold) in [
        (actor(13), 9, false),
        (actor(12), 8, false),
        (buyer, 9, true),
    ] {
        let wheat = Stack {
            count,
            ..Stack::one(296)
        };
        shopper.pack.items.belt[0] = Some(wheat);
        assert!(l.villager_use(&mut w, &mut shopper, AIM, 0, None));
        assert_eq!(shopper.pack.items.belt[0] != Some(wheat), sold);
    }
}
