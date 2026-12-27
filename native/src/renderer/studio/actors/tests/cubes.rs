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

#[test]
fn the_poppy_and_material_are_visible_without_changing_ownership() -> Result<()> {
    for ornate in [false, true] {
        let mut fingerprints = HashSet::new();
        for kind in [Creature::CopperGolem, Creature::SulfurCube] {
            let key = format!("mob:{}", kind.symbol());
            let options = forms::carrying(kind);
            let mut forms = vec!["".to_string()];
            forms.extend(options.iter().map(|s| format!("carrying {s}")));
            for option in forms {
                let args = if kind == Creature::CopperGolem {
                    format!("variant Weathered {option}")
                } else {
                    option.clone()
                };
                let actor = preview(&key, &args)?.actor;
                let (life, _) = actor.at_origin(64, 0);
                let e = &life.entities[0];
                if kind == Creature::SulfurCube {
                    let item = e.form.swallowed();
                    assert_eq!(
                        item.map(|s| format!("carrying {s:?}")).unwrap_or_default(),
                        option
                    );
                } else {
                    assert_eq!(
                        e.form,
                        Form::Copper {
                            stage: 2,
                            carrying: !option.is_empty()
                        }
                    );
                }
                assert!(!kind.bondable());
                let mut mesh = vec![];
                crate::avatars::append_entity(&mut mesh, e, ornate);
                let bytes: &[u8] = bytemuck::cast_slice(&mesh);
                assert!(fingerprints.insert(bytes.to_vec()), "{key} {option}");
            }
        }
        assert_eq!(fingerprints.len(), 16);
    }
    Ok(())
}

#[test]
fn empty_cubes_replay_a_dry_jump_and_only_tnt_extends_the_fuse() -> Result<()> {
    use rustcraft_survival::life::{CubePulse::*, MobSignal::Fuse};
    for (key, form, land, apex) in [
        ("Slime", "variant Large", 12, 1.2522),
        ("MagmaCube", "young", 14, 1.8361),
        ("MagmaCube", "variant Medium", 16, 2.5168),
        ("MagmaCube", "variant Big", 21, 4.1537),
        ("SulfurCube", "", 12, 1.2522),
        ("SulfurCube", "young", 12, 1.2522),
    ] {
        let key = format!("mob:{key}");
        let d = preview(&key, &format!("hop {form}"))?;
        let (life, _) = d.actor.at_origin(64, 0);
        let mut peak = 0f32;
        for step in (0..d.frames()).rev() {
            let mut e = life.entities[0].clone();
            let h = e.stage_hop(step);
            peak = peak.max(h);
            assert_eq!(h > 0., (1..land).contains(&step), "{key} {form} {step}");
            let edge = match step {
                1..=3 => Some(Jump((step - 1) as u8)),
                s if (land..land + 3).contains(&s) => Some(Land((s - land) as u8)),
                _ => None,
            };
            assert_eq!(e.cube_pulse(), edge);
        }
        assert!((peak - apex).abs() < 0.001);
        assert!(preview(&key, "ignite").is_err());
    }
    let key = "mob:SulfurCube";
    for invalid in [
        "hop carrying Stone",
        "carrying Tnt hop",
        "young ignite",
        "ignite carrying Stone",
        "carrying Tnt ignite young",
        "ignite carrying Tnt hop",
    ] {
        assert!(preview(key, invalid).is_err(), "{invalid}");
    }
    let mut d = preview(key, "ignite carrying Tnt")?;
    assert_eq!(d.frames(), 140);
    for frame in (0..d.frames()).rev() {
        d.frame = frame;
        let (life, _) = d.actor.at_origin(64, frame);
        let mut e = life.entities[0].clone();
        d.exercise.unwrap().pose(frame, &mut e);
        assert_eq!(d.blast_age().is_some(), (130..139).contains(&frame));
        if (10..130).contains(&frame) {
            assert_eq!(e.mob_signal(), Fuse((1 + (frame - 10) * 29 / 120) as u8));
        } else {
            assert!(!matches!(e.mob_signal(), Fuse(_)));
        }
    }
    Ok(())
}
