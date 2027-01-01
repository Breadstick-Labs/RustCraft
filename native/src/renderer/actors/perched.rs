//! A local, first-person shoulder is inside the near plane. Omit only
//! that mesh. The visible list still drives the spatial call and a second
//! client can see the bird. F5 includes a local avatar with an empty name.
use super::*;
use glam::Vec3;

pub(super) fn in_camera(frame: &ActorFrame<'_>, e: &ActorView) -> bool {
    let Some(at) = e.parrot_carrier_position() else {
        return false;
    };
    if frame.peers.last().is_some_and(|p| p.name.is_empty()) {
        return false;
    }
    closest(at, frame.listener, frame.peers.iter().map(|p| p.feet))
}

fn closest(at: [f32; 3], here: [f32; 3], mut others: impl Iterator<Item = [f32; 3]>) -> bool {
    let origin = Vec3::from(at);
    let error = Vec3::from(here).distance_squared(origin);
    // Use the remote wearer's current snapshot to disambiguate a close
    // pass. The local player can be ahead of the server's position.
    error < 0.49 && !others.any(|feet| Vec3::from(feet).distance_squared(origin) + 0.0001 < error)
}

#[test]
fn only_the_nearest_carrier_hides_a_first_person_perch() {
    let here = [0., 80., 0.];
    let peer = [0.31, 80., 0.22];
    assert!(closest([0.005, 80., 0.001], here, [peer].into_iter()));
    assert!(closest([-0.5, 80., 0.], here, [peer].into_iter()));
    assert!(!closest([0.308, 80., 0.221], here, [peer].into_iter()));
    assert!(!closest([0., 81., 0.], here, std::iter::empty()));
}
