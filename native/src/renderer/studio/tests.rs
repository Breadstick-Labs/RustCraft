use super::*;

#[test]
fn lookup_reaches_every_state_through_one_stack() {
    let entries = catalog::items();
    for &block in &Block::ALL[1..] {
        let query = format!("#{}", block.state_id());
        let mut matches = entries.iter().filter(|entry| entry.matches(&query));
        let found = matches.next().unwrap();
        assert_eq!(found.block.unwrap().launch_id(), block.launch_id());
        assert!(matches.next().is_none());
        assert_eq!(catalog::state_query(&query), Some(block));
    }
    assert!(entries.iter().all(|e| !e.matches("#65535")));
}

#[test]
fn every_grip_has_geometry_and_fits_through_a_turn() {
    let mut model = Vec::new();
    for entry in catalog::items() {
        for (yaw, pitch) in [
            (0., 0.),
            (std::f32::consts::FRAC_PI_2, 0.7),
            (std::f32::consts::PI, -0.45),
        ] {
            model.clear();
            let controls = Controls {
                yaw,
                pitch,
                ..Default::default()
            };
            let aspect = 4. / 3.;
            centered_model(&mut model, entry.stack, aspect, controls);
            assert!(
                !model.is_empty() && model.len().is_multiple_of(3),
                "{}",
                entry.key
            );
            for v in &model {
                let p = Vec3::from(v.pos);
                assert!(p.is_finite() && -p.z > 3., "{} {:?}", entry.key, p);
                let uv = p.truncate() * Vec2::new(1.6 / aspect, 1.6) / -p.z;
                assert!(uv.abs().max_element() < 0.99, "{} {:?}", entry.key, uv);
            }
        }
    }
}

#[test]
fn camera_and_projection_remain_invertible_at_orbit_limits() {
    for &b in Block::ALL {
        for view in VIEWS {
            for (pitch, zoom) in [(-0.45, -0.65), (1.2, 0.85)] {
                let (eye, projection) = camera(
                    view,
                    Some(b),
                    16. / 9.,
                    Controls {
                        pitch,
                        zoom,
                        ..Default::default()
                    },
                );
                assert!(
                    eye.is_finite() && projection.inverse().is_finite(),
                    "{view:?} {b:?}"
                );
            }
        }
    }
}
