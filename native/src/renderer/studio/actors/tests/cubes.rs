use super::*;

#[test]
fn cube_forms_scale_the_live_body_at_the_feet_in_both_packs() -> Result<()> {
    let mut seen = HashSet::new();
    for (name, choices) in [
        (
            "Slime",
            &[
                "young",
                "variant Medium",
                "variant SemiLarge",
                "variant Large",
            ][..],
        ),
        (
            "MagmaCube",
            &["young", "variant Medium", "", "variant Big"][..],
        ),
    ] {
        let key = format!("mob:{name}");
        let mut unit = [Vec3::ZERO; 2];
        for (i, option) in choices.iter().enumerate() {
            if option.is_empty() {
                continue;
            }
            let units = i as u8 + 1;
            let show = preview(&key, option)?;
            let (life, _) = show.actor.at_origin(64, 0);
            let e = &life.entities[0];
            assert_eq!(e.cube_size(), Some(units));
            assert_eq!(e.health, u16::from(units).pow(2));
            let model = CreatureModel::of(e).unwrap();
            assert!(seen.insert(model));
            for ornate in [false, true] {
                let mut vertices = Vec::new();
                let anchor = Vec3::new(-5., 27., 13.);
                model.append_with_style(&mut vertices, anchor.to_array(), ornate);
                let mut lo = Vec3::splat(f32::INFINITY);
                let mut hi = -lo;
                for v in vertices {
                    let at = Vec3::from(v.pos) - anchor;
                    lo = lo.min(at);
                    hi = hi.max(at);
                }
                assert!(lo.y.abs() < 0.001, "{name} {option} {lo:?}");
                let side = hi - lo;
                let expected = &mut unit[usize::from(ornate)];
                if units == 1 {
                    *expected = side;
                    assert!(
                        side.min_element() > 0.42 && side.max_element() < 0.60,
                        "{name} {side:?}"
                    );
                }
                assert!((side - *expected * f32::from(units)).length() < 0.001);
            }
        }
        assert!(preview(&key, "young variant Medium").is_err());
    }
    assert!(preview("mob:MagmaCube", "variant SemiLarge").is_err());
    Ok(())
}
