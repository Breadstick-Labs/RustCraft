use super::*;
use crate::held::Equip;
use glam::Vec2;
use rustcraft_survival::{
    life::{Aim, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::World;

const BURST: usize = 16 * 36;
const AIM: Aim = Aim {
    feet: [0.5, 115., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn snapshot(actor: &Explorer, now: u64) -> Peer {
    Peer {
        session: 0,
        epoch: 0,
        gesture: actor.interaction.gesture(now),
        held: actor.pack.items.belt[0],
        feet: AIM.feet,
        armor: [0; 4],
        yaw: 0.6,
        pitch: 0.05,
        swing: 0,
        weapon_pose: None,
        offhand_spear: None,
        sneak: true,
        name: "Guest".into(),
        skin: None,
    }
}

#[test]
fn final_serving_agrees_across_both_views_even_when_the_hand_changes() {
    let mut world = World::new(43);
    for (item, count, mode, after) in [
        (297, 1, Mode::Survival, None),
        (682, 1, Mode::Survival, Some(281)),
        (656, 2, Mode::Survival, Some(656)),
        (260, 1, Mode::Creative, Some(260)),
        (335, 1, Mode::Survival, Some(325)),
        (373, 1, Mode::Survival, Some(374)),
        (620, 1, Mode::Survival, Some(374)),
        (677, 1, Mode::Survival, None),
    ] {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        if mode != Mode::Creative {
            actor.vitals.food = 2;
            actor.vitals.saturation = 0.;
        }
        actor.pack.items.belt[0] = Some(Stack {
            count,
            meta: if item == 682 { 6 } else { 0 },
            ..Stack::one(item)
        });
        let mut seen = Observed::default();
        let end = 157 + meal_ticks(item);
        for now in 157..=end {
            life.time = now;
            life.act(
                &mut world,
                &mut actor,
                AIM,
                false,
                (now == 157).then_some(Command::Use),
            );
            if now == end - 5 {
                seen.update(&snapshot(&actor, now), now);
                assert!(seen.finished.is_none());
                assert!(Serving::owner(actor.interaction, now).is_none());
            }
        }
        assert_eq!(actor.pack.items.belt[0].map(|s| s.id), after);
        assert_eq!(actor.interaction.eating(), count == 2);

        let hand = Equip::default().view(
            actor.pack.items.belt[0],
            None,
            0.,
            Vec2::ZERO,
            16. / 9.,
            None,
        );
        let mut base = vec![];
        hand.vertices(&mut base);
        // First snapshot arrives late. Repeat it, then let the cue expire.
        for age in [2, 2, 4, 7, 8] {
            let now = end + age;
            let peer = snapshot(&actor, now);
            seen.update(&peer, now);
            let mut other = vec![];
            seen.append(&mut other, &peer, now, false);
            let owner = Serving::owner(actor.interaction, now);
            if age == SOUND_WINDOW || matches!(item, 335 | 373 | 620 | 677) {
                assert!(other.is_empty() && owner.is_none());
                continue;
            }
            let owner = owner.unwrap();
            assert_eq!(owner.item, item);
            let mut local = vec![];
            hand.finished(Some(owner), |at, ticks| (now - at) as f32 / ticks as f32)
                .vertices(&mut local);
            assert_eq!(local.len(), base.len() + BURST);
            assert_eq!(other.len(), BURST);
            for (a, b) in local[base.len()..].iter().zip(other) {
                assert_eq!(a.color, b.color);
                assert!(b.pos[1] > AIM.feet[1] + 0.9);
            }
        }
    }
}

#[test]
fn release_switch_or_unmatched_sound_cannot_imply_a_meal() {
    let mut world = World::new(43);
    for mode in [Mode::Survival, Mode::Creative] {
        for switch in [false, true] {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.vitals.food = 10;
            actor.pack.items.belt[0] = Some(Stack::one(297));
            actor.pack.items.belt[1] = Some(Stack::one(260));
            life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
            let mut seen = Observed::default();
            seen.update(&snapshot(&actor, life.time), life.time);
            assert!(seen.pending.is_some());
            let end = life.time + 32;
            let mut mistimed = snapshot(&actor, life.time);
            mistimed.gesture.sound = Some((end - 1, ActionSound::Finish));
            let mut sparse = Observed::default();
            sparse.update(&snapshot(&actor, life.time), life.time);
            sparse.update(&mistimed, end);
            assert!(sparse.finished.is_none());
            life.time = end - 1;
            let aim = Aim {
                slot: usize::from(switch),
                ..AIM
            };
            life.act(
                &mut world,
                &mut actor,
                aim,
                false,
                (!switch).then_some(Command::EndMeal),
            );
            assert!(!actor.interaction.eating());
            assert!(Serving::owner(actor.interaction, end).is_none());
            let mut peer = snapshot(&actor, end);
            peer.held = actor.pack.items.belt[aim.slot];
            seen.update(&peer, end);
            assert!(seen.pending.is_none() && seen.finished.is_none());
            peer.gesture.sound = Some((end, ActionSound::Finish));
            seen.update(&peer, end);
            assert!(seen.finished.is_none());
        }
    }
}

#[test]
fn only_current_solid_servings_emit_and_the_camera_keeps_a_clear_crosshair() {
    for def in rustcraft_survival::ITEMS {
        let item = def.id;
        let action = Interaction {
            notice: Some((Feedback::Ate(item, 0), 71)),
            last_sound: Some((71, ActionSound::Finish)),
            ..Default::default()
        };
        assert!(Serving::owner(action, 70).is_none());
        assert!(Serving::owner(action, 79).is_none());
        let owner = Serving::owner(action, 71);
        assert_eq!(
            owner.is_some(),
            rustcraft_survival::life::consumable_stack(Stack::one(item))
                && !matches!(item, 335 | 354 | 373 | 620 | 677)
        );
        let Some(food) = owner else { continue };
        for aspect in [9. / 16., 4. / 3., 16. / 9., 21. / 9.] {
            for age in 0..8 {
                let mut out = vec![];
                food.burst(|_, ticks| age as f32 / ticks as f32)
                    .camera(&mut out, aspect);
                assert_eq!(out.len(), BURST, "item {item}");
                for v in out {
                    let [x, y, z] = v.pos;
                    assert!(z < -3. && (0.8 * x / (-z * aspect)).abs() < 0.5);
                    assert!((0.52..1.).contains(&(0.5 + 0.8 * y / z)));
                }
            }
        }
    }
}
