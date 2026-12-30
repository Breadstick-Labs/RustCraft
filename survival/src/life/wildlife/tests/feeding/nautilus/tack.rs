use super::*;
use crate::life::{
    Station,
    horses::{Tack, TackSlot},
};
use Creature::ZombieNautilus;

fn stock(kind: Creature) -> (Life, World, u64) {
    let (mut life, w) = pool();
    life.entity(point(0, -2), Body::Creature(kind), 15);
    let id = life.next_id;
    life.environment.owner.insert(id, 31);
    (life, w, id)
}

fn drops(life: &Life, id: u16) -> usize {
    life.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(id)))
        .count()
}

#[test]
fn a_guest_can_board_a_tame_shell_with_a_sword_in_hand() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut life, mut w, id) = stock(kind);
        let (mut guest, p) = keeper(53, 0);
        guest.pack.items.belt[0] = Some(Stack::one(276));
        point_use(&mut life, &mut w, &mut guest, &p);
        assert_eq!(guest.mount, Some(crate::life::Ride::Horse(id)));
        assert_eq!(guest.pack.items.belt[0], Some(Stack::one(276)));
    }
}

#[test]
fn adult_shells_accept_visitor_gear_and_return_every_piece_once() {
    for kind in [Nautilus, ZombieNautilus] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut life, mut w, id) = stock(kind);
            let (mut guest, p) = keeper(53, 0);
            guest.mode = mode;
            for piece in [329, 529] {
                let stack = Stack::one(piece);
                guest.pack.items.belt[0] = Some(stack);
                point_use(&mut life, &mut w, &mut guest, &p);
                assert_eq!(
                    guest.pack.items.belt[0],
                    (mode == Mode::Creative).then_some(stack)
                );
                assert_eq!(guest.mount, None);
            }
            life = reload(&life);
            assert!(life.valid_horses());
            assert_eq!(life.environment.owner[&id], 31);
            let gear = Tack {
                saddle: Some(Stack::one(329)),
                armor: Some(Stack::one(529)),
            };
            assert_eq!(life.horse_tack(id), Some(gear));
            let visible = life.visible(p.feet);
            let mut view = life.horse_view(p.feet, &visible, &guest, []);
            assert!(view.valid(&visible, &guest, 0));
            assert_eq!(view.animal(id).unwrap().tack, gear);
            view.animals[0].tack.armor = Some(Stack::one(419));
            assert!(!view.valid(&visible, &guest, 0));
            let mut wrong = life.clone();
            wrong.environment.owner.insert(id, 53);
            assert!(!wrong.valid_horses());
            wrong = life.clone();
            wrong.entities[0].body = Body::Young(kind);
            assert!(!wrong.valid_horses());
            wrong = life.clone();
            wrong.horses.get_mut(&id).unwrap().tack.armor = Some(Stack::one(417));
            assert!(!wrong.valid_horses());
            let mut sheared = life.clone();
            guest.pack.items.belt[0] = Some(Stack::one(359));
            for step in 1..=2 {
                point_use(&mut sheared, &mut w, &mut guest, &p);
                assert_eq!(drops(&sheared, 529), 1);
                assert_eq!(drops(&sheared, 329), usize::from(step == 2));
                assert_eq!(
                    guest.pack.items.belt[0].unwrap().damage(),
                    if mode == Mode::Creative { 0 } else { step }
                );
            }
            assert_eq!(sheared.horse_tack(id), Some(Tack::default()));
            life.entities[0].health = 0;
            ticks(&mut life, &mut w, p.feet, 2);
            assert_eq!(life.horse_tack(id), None);
            assert_eq!((drops(&life, 529), drops(&life, 329)), (1, 1));
        }
    }
}

#[test]
fn two_guests_exchange_only_the_visible_piece_on_a_tame_adult() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut life, mut w, id) = stock(kind);
        let (mut a, mut p) = keeper(42, 0);
        let (mut b, _) = keeper(87, 0);
        p.sneaking = true;
        for guest in [&mut a, &mut b] {
            guest.pack.items.belt[0] = Some(Stack::one(349));
            point_use(&mut life, &mut w, guest, &p);
            assert_eq!(guest.station, Station::Horse(id));
        }
        assert!(life.environment.love.is_empty());
        let put = |l: &mut Life, w: &mut World, guest: &mut Explorer, expected| {
            press(
                l,
                w,
                guest,
                &p,
                Command::HorseSlot {
                    id,
                    slot: TackSlot::Armor,
                    expected,
                },
            );
        };
        let piece = Some(Stack::one(528));
        a.pack.cursor = piece;
        put(&mut life, &mut w, &mut a, None);
        assert_eq!(a.pack.cursor, None);
        b.pack.cursor = Some(Stack::one(527));
        put(&mut life, &mut w, &mut b, None);
        assert_eq!(b.pack.cursor, Some(Stack::one(527)));
        b.pack.cursor = Some(Stack::one(419));
        put(&mut life, &mut w, &mut b, piece);
        assert_eq!(b.pack.cursor, Some(Stack::one(419)));
        assert_eq!(life.horse_tack(id).unwrap().armor, piece);
        put(&mut life, &mut w, &mut a, piece);
        assert_eq!(a.pack.cursor, piece);
        assert_eq!(life.horse_tack(id).unwrap().armor, None);
    }
}

#[test]
fn dispensers_check_shell_extents_and_require_a_tame_adult() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut life, mut w, id) = stock(kind);
        let (mut a, p) = keeper(11, 0);
        for young in [false, true] {
            let mut l = life.clone();
            if young {
                l.entities[0].body = Body::Young(kind);
            } else {
                l.environment.owner.remove(&id);
            }
            for piece in [526, 329] {
                a.pack.items.belt[0] = Some(Stack::one(piece));
                point_use(&mut l, &mut w, &mut a, &p);
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(piece)));
                assert_eq!(a.mount, None);
                assert!(!l.dispense_resident(&w, [0, Y, -2], Stack::one(piece)));
            }
            assert!(l.horses.is_empty());
        }
        for piece in [530, 329] {
            for at in [[1, Y, -2], [0, Y + 1, -2]] {
                assert!(!life.dispense_resident(&w, at, Stack::one(piece)));
            }
            assert!(life.dispense_resident(&w, [0, Y, -2], Stack::one(piece)));
            assert!(!life.dispense_resident(&w, [0, Y, -2], Stack::one(piece)));
            life = reload(&life);
            assert!(life.valid_horses());
        }
        assert_eq!(life.horses.get_mut(&id).unwrap().physical_damage(10), 3);
    }
}

#[test]
fn undead_armor_shades_and_unarmored_water_mounts_resist_attack_pushes() {
    let (mut life, mut w) = arena();
    life.set_world_time(6000);
    for x in [0, 2] {
        life.entity(point(x, -2), Body::Creature(ZombieNautilus), 15);
        life.environment.owner.insert(life.next_id, 57);
    }
    let bare = life.entities[0].id;
    let shaded = life.entities[1].id;
    assert!(life.dispense_resident(&w, [2, Y, -2], Stack::one(527)));
    for _ in 0..80 {
        life.time += 1;
        life.prepare_mobs(&mut w, &[Observer::at(point(0, 0))], false);
    }
    assert!(life.burning.contains_key(&bare));
    assert!(!life.burning.contains_key(&shaded));
    for e in &mut life.entities {
        let [x, y, z] = e.at;
        e.knockback(&mut w, [x, y, z + 1.], false);
        assert!((e.at[2] - z - 0.7).abs() < 0.0001);
    }
}

fn strike(life: &mut Life, w: &mut World, guest: &mut Explorer, p: &Player, weapon: u16) -> f32 {
    guest.pack.items.belt[0] = (weapon != 0).then_some(Stack::one(weapon));
    guest.strike_damage(weapon, life.time, 0);
    life.time += 25;
    let start = life.entities[0].at;
    press(life, w, guest, p, Command::Attack);
    let delta = start[2] - life.entities[0].at[2];
    life.entities[0].at = start;
    delta
}

#[test]
fn feeding_accounts_for_fractional_mount_wounds_even_at_displayed_maximum() {
    for kind in [Nautilus, ZombieNautilus] {
        for armor in 526..=530 {
            for weapon in [276, 0] {
                let (mut life, mut w, id) = stock(kind);
                let (mut guest, p) = keeper(42, 0);
                for piece in [329, armor] {
                    guest.pack.items.belt[0] = Some(Stack::one(piece));
                    point_use(&mut life, &mut w, &mut guest, &p);
                    assert_eq!(guest.pack.items.belt[0], None);
                }
                let mut fresh = life.clone();
                strike(&mut life, &mut w, &mut guest, &p, weapon);
                assert_eq!(mob(&life, id).health == 15, weapon == 0);
                life = reload(&life);
                guest.pack.items.belt[0] = Some(Stack::one(fish::COOKED_SALMON));
                point_use(&mut life, &mut w, &mut guest, &p);
                assert_eq!(guest.interaction.message(life.time), Some(Feedback::Healed));
                assert_eq!(guest.pack.items.belt[0], None);
                assert!(life.environment.love.is_empty());
                assert_eq!(mob(&life, id).health, 15);
                life = reload(&life);
                assert!(life.valid_horses());
                let mut control = guest.clone();
                for _ in 0..5 {
                    strike(&mut life, &mut w, &mut guest, &p, 0);
                    strike(&mut fresh, &mut w, &mut control, &p, 0);
                    assert_eq!(
                        mob(&life, id).health,
                        mob(&fresh, id).health,
                        "{kind:?} {armor} {weapon}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_small_meal_leaves_the_fraction_of_a_wound_it_cannot_heal() {
    let (mut life, mut w, id) = stock(Nautilus);
    let (mut guest, p) = keeper(42, 0);
    assert!(life.dispense_resident(&w, [0, Y, -2], Stack::one(529)));
    strike(&mut life, &mut w, &mut guest, &p, 276);
    assert_eq!(mob(&life, id).health, 11);
    guest.pack.items.belt[0] = Some(Stack::one(349));
    point_use(&mut life, &mut w, &mut guest, &p);
    assert_eq!(mob(&life, id).health, 15);
    life = reload(&life);
    strike(&mut life, &mut w, &mut guest, &p, 0);
    assert_eq!(mob(&life, id).health, 14);
}

#[test]
fn fractional_hits_still_apply_the_mounts_knockback_resistance_once() {
    for kind in [Nautilus, ZombieNautilus] {
        for (armor, scale) in [(529, 0.7), (530, 0.6)] {
            let (mut life, mut w, id) = stock(kind);
            let (mut guest, p) = keeper(42, 0);
            assert!(life.dispense_resident(&w, [0, Y, -2], Stack::one(armor)));
            let push = strike(&mut life, &mut w, &mut guest, &p, 0);
            assert_eq!(mob(&life, id).health, 15);
            assert!((push - 0.4 * p.pitch.cos() * scale).abs() < 1e-5);
            let at = mob(&life, id).at;
            press(&mut life, &mut w, &mut guest, &p, Command::Attack);
            assert_eq!(mob(&life, id).at, at);
            assert_eq!(mob(&life, id).health, 15);
        }
    }
}

#[test]
fn nautilus_target_works_with_local_bonds_and_projected_bonds_without_an_owner_id() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut host, mut w, id) = stock(kind);
        let (visitor, p) = keeper(12, 0);
        let client = host.visible(p.feet);
        let local = host.horse_target(&mut w, &p, None).unwrap();
        assert_eq!(local.id, id);
        let view = host.horse_view(p.feet, &client, &visitor, []);
        assert!(
            view.animal(id)
                .is_some_and(|h| h.tame && h.tack == Tack::default())
        );
        let picked = ActorView::nearest(&client, &mut w, &p, None).unwrap();
        assert_eq!((picked.id, picked.mount_kind()), (id, Some(kind)));
        assert!(!serde_json::to_string(picked).unwrap().contains("owner"));
        host.environment.owner.clear();
        assert!(host.horse_target(&mut w, &p, None).is_none());
        let client = host.visible(p.feet);
        assert!(
            ActorView::nearest(&client, &mut w, &p, None)
                .unwrap()
                .mount_kind()
                .is_none()
        );
    }
}
