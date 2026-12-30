//! Rotate the completed pose about its local forward axis. An instance
//! retains its actual motion history, lighting, hull and equipment flags.
use super::*;
use crate::terrain::Vertex;

const INVERT: u32 = 1 << 22;

#[derive(Clone, Copy)]
pub(in crate::renderer) struct Inversion {
    pub lift: f32,
    forward: Vec3,
}

impl Instance {
    pub(in crate::renderer) fn orient_name(
        &mut self,
        actor: &ActorView,
        name: Option<&str>,
    ) -> Option<Inversion> {
        if !matches!(name, Some("Dinnerbone" | "Grumm"))
            || !actor.can_be_named()
            || actor.villager_sleeping()
        {
            return None;
        }
        let lift = actor.body_height()? + 0.1;
        // Only the draw copy moves. Add the same translation to both
        // samples so a rename or a fresh observer cannot stretch the body.
        self.at[1] += lift;
        self.previous[1] += lift;
        self.ride |= INVERT;
        Some(Inversion {
            lift,
            forward: Vec3::new(self.facing[0], 0., -self.facing[1]).normalize_or(Vec3::NEG_Z),
        })
    }
}

impl Inversion {
    // The CPU draws loose hand items and equipment for posed displays
    // in world space. Rotate around the same axis as the instanced body.
    pub(in crate::renderer) fn vector(self, v: Vec3) -> Vec3 {
        2. * self.forward.dot(v) * self.forward - v
    }

    pub(in crate::renderer) fn mesh(self, vertices: &mut [Vertex], at: [f32; 3]) {
        let base = Vec3::from(at);
        for v in vertices {
            let local = Vec3::from(v.pos) - base;
            v.pos = (base + self.vector(local) + self.lift * Vec3::Y).to_array();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{
        Stack,
        fish::Puff,
        life::{Form, recovery::VillageView},
    };

    const AT: [f32; 3] = [6., 116., -17.];

    #[test]
    fn the_two_exact_public_names_affect_only_their_living_owner() {
        let village = VillageView {
            names: vec![(2, "Dinnerbone".into()), (4, "Grumm".into())],
            ..Default::default()
        };
        for id in 1..=5 {
            let mut actor = ActorView::staged(id, AT, Body::Creature(Creature::Cow), Form::Natural);
            let (_, sample) = Motion::sample(None, AT, actor.health, 10, 511);
            let mut i = sample;
            let turn = i.orient_name(&actor, village.name_for(id));
            assert_eq!(turn.is_some(), matches!(id, 2 | 4));
            assert_eq!(i.at == AT, turn.is_none());
            assert_eq!(i.ride & INVERT != 0, turn.is_some());
            for label in ["grumm", "DinnerBone", "Grumm ", "jeb_", ""] {
                let mut i = sample;
                assert!(i.orient_name(&actor, Some(label)).is_none());
                assert_eq!(i.at, AT);
                assert_eq!(i.ride, 0);
            }
            actor.health = 0;
            let mut i = sample;
            assert!(i.orient_name(&actor, Some("Grumm")).is_none());
            actor.health = 1;
            actor.body = Body::Drop(Stack::one(203));
            assert!(i.orient_name(&actor, Some("Dinnerbone")).is_none());
            assert_eq!(i.at, AT);
        }
    }

    #[test]
    fn changing_height_lifts_both_samples_and_preserves_hull_and_sheen() {
        for (body, form, height) in [
            (Body::Creature(Creature::Giant), Form::Natural, 12.),
            (Body::Young(Creature::Turtle), Form::Natural, 0.12),
            (
                Body::Creature(Creature::Pufferfish),
                Form::Puffer(Puff::Calm),
                0.35,
            ),
            (
                Body::Creature(Creature::Pufferfish),
                Form::Puffer(Puff::Full),
                0.7,
            ),
        ] {
            let actor = ActorView::staged(2, AT, body, form);
            let (_, mut i) = Motion::sample(None, AT, actor.health, 10, 511);
            i.previous = [6., 115.5, -16.75];
            i.ride = 0x8000_0003;
            let initial = i;
            let flip = i.orient_name(&actor, Some("Grumm")).unwrap();
            assert!((flip.lift - (height + 0.1)).abs() < 1e-5);
            let v = Vec3::from(i.at) - Vec3::from(i.previous);
            assert!((v - Vec3::new(0., 0.5, -0.25)).length() < 1e-4);
            assert_eq!(i.lighting, initial.lighting);
            assert_eq!(i.ride, initial.ride | INVERT);
            for hand in [false, true] {
                let gear = i.enchanted(hand, 63);
                assert_eq!(gear.ride, initial.enchanted(hand, 63).ride | INVERT);
                assert_eq!(gear.previous, i.previous);
                assert_eq!(gear.at, i.at);
            }
            assert_eq!(actor.at, AT);
        }
    }

    #[test]
    fn external_equipment_follows_a_half_turn_with_positive_winding() {
        let actor = ActorView::staged(1, AT, Body::Creature(Creature::Allay), Form::Natural);
        for heading in [[0., 1.], [-1., 0.], [0.6, -0.8]] {
            let (_, mut i) = Motion::sample(None, AT, actor.health, 10, 511);
            i.facing = heading;
            let turn = i.orient_name(&actor, Some("Dinnerbone")).unwrap();
            let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| turn.vector(v));
            assert!((x.cross(y).dot(z) - 1.).abs() < 1e-5);
            assert_eq!(y, Vec3::NEG_Y);
            let mut mesh = Vec::new();
            crate::avatars::miniature(&mut mesh, AT, 0., Stack::one(276));
            assert!(!mesh.is_empty());
            let initial: Vec<_> = mesh.iter().map(|v| Vec3::from(v.pos)).collect();
            turn.mesh(&mut mesh, AT);
            for (before, after) in initial.iter().zip(&mesh) {
                let local = *before - Vec3::from(AT);
                // The lift moves the origin, while rotation preserves
                // the size and distance of a held piece from that origin.
                let moved = Vec3::from(after.pos) - Vec3::from(i.at);
                assert!((moved.length() - local.length()).abs() < 1e-4);
                assert!((moved.y + local.y).abs() < 1e-4);
            }
            turn.mesh(&mut mesh, AT);
            for (before, after) in initial.iter().zip(&mesh) {
                assert!((*before - Vec3::from(after.pos)).length() < 1e-4);
            }
        }
    }
}
