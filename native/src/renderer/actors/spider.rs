//! Match the rider to its live host before choosing the raised carapace.
use super::{ActorView, Body, Creature, HorseView};

pub(super) fn carrying_archer(
    host: &ActorView,
    view: Option<&HorseView>,
    actors: &[ActorView],
) -> bool {
    if !matches!(host.body, Body::Creature(Creature::Spider)) || host.health == 0 {
        return false;
    }
    let Some(pair) = view.and_then(|v| v.jockeys.iter().find(|j| j.mount == host.id)) else {
        return false;
    };
    actors.iter().any(|rider| {
        rider.id == pair.rider
            && rider.health != 0
            && matches!(
                rider.body,
                Body::Creature(Creature::Skeleton | Creature::Stray)
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avatars::CreatureModel;
    use rustcraft_survival::life::{Creature::*, Jockey};

    #[test]
    fn spider_jockey_requires_a_live_pair_in_the_same_scene() {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], Body::Creature(Spider), 16);
        life.entity([0., 0.065, 0.], Body::Creature(Skeleton), 20);
        let mut rider = life.entities.pop().unwrap();
        let mut mount = life.entities.pop().unwrap();
        let mut horses = HorseView::default();
        horses.jockeys.push(Jockey {
            mount: mount.id,
            rider: rider.id,
        });
        let view = Some(&horses);
        let visible = |e: &ActorView| carrying_archer(&mount, view, std::slice::from_ref(e));
        assert!(visible(&rider));
        rider.body = Body::Creature(Stray);
        assert!(visible(&rider));
        rider.id += 1;
        assert!(!visible(&rider));
        rider.id -= 1;
        rider.body = Body::Creature(Zombie);
        assert!(!visible(&rider));
        rider.body = Body::Creature(Skeleton);
        rider.health = 0;
        assert!(!visible(&rider));
        rider.health = 20;
        assert!(!carrying_archer(&mount, None, std::slice::from_ref(&rider)));
        assert!(!carrying_archer(&mount, view, &[]));
        mount.body = Body::Creature(CaveSpider);
        assert!(!carrying_archer(&mount, view, std::slice::from_ref(&rider)));
        mount.body = Body::Creature(Spider);
        mount.health = 0;
        assert!(!carrying_archer(&mount, view, &[rider]));
    }

    #[test]
    fn spider_jockey_back_meets_the_seated_archer_in_both_looks() {
        for ornate in [false, true] {
            let mesh = |model: CreatureModel, y| {
                let mut vertices = Vec::new();
                model.append_with_style(&mut vertices, [0., y, 0.], ornate);
                vertices
            };
            let ordinary = mesh(CreatureModel::Adult(Spider, 0), 0.);
            let mounted = mesh(CreatureModel::RIDDEN_SPIDER, 0.);
            // Keep the mask, glow and all eight animated legs.
            assert!(
                mounted
                    .iter()
                    .zip(&ordinary)
                    .all(|(a, b)| { a.pos == b.pos && a.color == b.color && a.tile == b.tile })
            );
            let top = mounted.iter().map(|v| v.pos[1]).fold(0., f32::max);
            assert!(ordinary.iter().all(|v| v.pos[1] <= 0.65));
            let crown = mounted.iter().filter(|v| v.pos[1] == top);
            for axis in [0, 2] {
                assert!(crown.clone().any(|v| v.pos[axis] >= 0.12));
                assert!(crown.clone().any(|v| v.pos[axis] <= -0.12));
            }
            for kind in [Skeleton, Stray] {
                // The seat offset is at the soles. Joint 67 holds the pelvis
                // while the leg joints 78 and 79 swing forward in the shader.
                let rider = mesh(CreatureModel::Adult(kind, 0), 0.065);
                let hip = rider
                    .iter()
                    .filter(|v| v.tile & 255 == 67)
                    .map(|v| v.pos[1])
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    (0.0..0.065).contains(&(top - hip)),
                    "{kind:?} {ornate}: {top} vs {hip}"
                );
            }
        }
    }
}
