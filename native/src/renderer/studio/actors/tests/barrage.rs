use super::*;
use rustcraft_survival::life::{Body, MobSignal::*, ShotKind::*};

#[test]
fn captain_variant_keeps_the_banner_and_crossbow_during_volley() -> Result<()> {
    use Creature::Pillager;
    let d = preview("mob:Pillager", "variant Captain volley")?;
    assert!(preview("mob:Pillager", "young variant Captain").is_err());
    assert!(preview("mob:Evoker", "variant Captain").is_err());
    for f in [0, 35, 61] {
        let (mut life, _) = d.actor.at_origin(77, f);
        d.attack.unwrap().enact(d.actor, f, &mut life);
        let e = &life.entities[0];
        assert!(e.patrol_captain());
        let model = CreatureModel::of(e).unwrap();
        assert!(model == CreatureModel::Adult(Pillager, 1));
        for ornate in [false, true] {
            let mut normal = vec![];
            let mut captain = vec![];
            CreatureModel::Adult(Pillager, 0).append_with_style(&mut normal, [0.; 3], ornate);
            model.append_with_style(&mut captain, [0.; 3], ornate);
            assert!(captain.len() > normal.len());
            let stock = |v: &crate::terrain::Vertex| (128..=134).contains(&(v.tile & 255));
            assert!(normal.iter().any(stock));
            assert!(
                normal
                    .iter()
                    .filter(|v| stock(v))
                    .map(|v| v.pos)
                    .eq(captain.iter().filter(|v| stock(v)).map(|v| v.pos))
            );
            assert!(captain.iter().any(|v| v.pos[1] > 2.3));
            assert!(
                captain
                    .iter()
                    .all(|v| v.pos.into_iter().all(f32::is_finite))
            );
        }
    }
    Ok(())
}

#[test]
fn vindicator_captain_keeps_the_banner_on_both_models() -> Result<()> {
    use Creature::Vindicator;
    let previewed = preview("mob:Vindicator", "variant Captain")?;
    assert!(preview("mob:Vindicator", "young variant Captain").is_err());
    let (life, _) = previewed.actor.at_origin(77, 0);
    let e = &life.entities[0];
    assert!(e.raid_captain());
    assert!(!e.patrol_captain());
    let model = CreatureModel::of(e).unwrap();
    assert!(model == CreatureModel::Adult(Vindicator, 1));
    for ornate in [false, true] {
        let mut normal = vec![];
        let mut captain = vec![];
        CreatureModel::Adult(Vindicator, 0).append_with_style(&mut normal, [0.; 3], ornate);
        model.append_with_style(&mut captain, [0.; 3], ornate);
        assert!(captain.len() > normal.len());
        assert!(captain.iter().any(|v| v.pos[1] > 2.3));
        assert!(
            captain
                .iter()
                .all(|v| v.pos.into_iter().all(f32::is_finite))
        );
    }
    Ok(())
}

#[test]
fn ranged_modes_scrub_both_ways_with_live_launches() -> Result<()> {
    for (name, period, first, kind, starts) in [
        ("Pillager", 62, 61, None, 1),
        ("Piglin", 55, 54, None, 1),
        ("Blaze", 172, 60, Some(SmallFireball), 3),
        ("Ghast", 60, 19, Some(Fireball), 1),
        ("Breeze", 36, 30, Some(WindCharge), 1),
        ("Witch", 60, 0, Some(Potion), 1),
        ("Shulker", 80, 19, None, 1),
    ] {
        let key = format!("mob:{name}");
        assert!(preview(&key, &format!("volley frame {period}")).is_err());
        let d = preview(&key, &format!("volley frame {first}"))?;
        assert_eq!(d.frames(), period);
        let action = d.attack.unwrap();
        let mut releases = vec![];
        for f in (0..period * 2).rev() {
            let (mut life, _) = d.actor.at_origin(77, f % period);
            action.enact(d.actor, f, &mut life);
            let caster = &life.entities[0];
            let pose = caster.mob_signal();
            if pose == Strike(0) {
                releases.push(f);
                let shot = &life.entities[1];
                match shot.body {
                    Body::Shot { kind: actual, .. } => assert_eq!(Some(actual), kind),
                    Body::Missile { arrow: true, .. } => {
                        assert!(matches!(name, "Piglin" | "Pillager"))
                    }
                    Body::ShulkerBullet { .. } => assert_eq!(name, "Shulker"),
                    _ => panic!("{name} fired {:?}", shot.body),
                }
                for ornate in [true, false] {
                    let mut mesh = vec![];
                    crate::avatars::append_entity(&mut mesh, shot, ornate);
                    assert!(!mesh.is_empty(), "{name}");
                }
            }
            if let Some(e) = life.entities.get(1) {
                let Strike(age) = pose else {
                    panic!("stale projectile")
                };
                if name != "Shulker" {
                    let (velocity, t) = e.projectile_sample().unwrap();
                    assert_eq!(t, u32::from(age));
                    assert!(velocity[2] < 0.);
                }
            }
            if matches!(name, "Pillager" | "Piglin") {
                match f % period {
                    0..=6 => assert!(matches!(pose, Strike(1..=7))),
                    7..=24 => assert!(matches!(pose, Draw(5..=19))),
                    n if n == first => assert_eq!(pose, Strike(0)),
                    _ => assert_eq!(pose, Draw(20)),
                }
            }
        }
        let want: Vec<_> = (0..=1)
            .rev()
            .flat_map(|i| (0..starts).rev().map(move |n| i * period + first + n * 6))
            .collect();
        assert_eq!(releases, want, "{name}");
    }
    Ok(())
}

#[test]
fn charge_and_drink_use_dedicated_hinges_in_both_packs() -> Result<()> {
    for (mob, options, range) in [
        ("Piglin", "volley left", 128..=134),
        ("Pillager", "volley", 128..=134),
        ("Witch", "drink left", 135..=139),
        ("Witch", "volley", 135..=139),
        ("Ghast", "volley", 140..=141),
    ] {
        let d = preview(&format!("mob:{mob}"), options)?;
        let (mut life, _) = d.actor.at_origin(77, 0);
        life.entities[0].kit = d.kit;
        d.attack.unwrap().enact(d.actor, 20, &mut life);
        for ornate in [true, false] {
            let mut mesh = vec![];
            crate::avatars::append_entity(&mut mesh, &life.entities[0], ornate);
            for id in range.clone() {
                let id = if mob == "Ghast" && ornate { id + 4 } else { id };
                assert!(
                    mesh.iter().any(|v| v.tile & 255 == id),
                    "{mob} {ornate} joint {id}"
                );
            }
        }
    }
    let witch = preview("mob:Witch", "drink")?;
    for f in 0..witch.frames() {
        let (mut life, _) = witch.actor.at_origin(56, f);
        witch.attack.unwrap().enact(witch.actor, f, &mut life);
        assert_eq!(life.entities.len(), 1);
        let want = if (10..=42).contains(&f) {
            Drink((f - 10).min(31) as u8)
        } else {
            Rest
        };
        assert_eq!(life.entities[0].mob_signal(), want);
    }
    for (name, options) in [
        ("Witch", "drink volley"),
        ("Witch", "drink walk"),
        ("Piglin", "young volley"),
        ("Piglin", "volley weapon GoldenSword"),
        ("Pillager", "volley drink"),
        ("Ghast", "volley left"),
        ("Breeze", "volley helmet Iron"),
        ("Cow", "volley"),
    ] {
        assert!(
            preview(&format!("mob:{name}"), options).is_err(),
            "{name} {options}"
        );
    }
    Ok(())
}

#[test]
fn lobbers_acquire_launch_and_follow_through_at_both_sizes() -> Result<()> {
    for (name, young, interval, height, lead) in [
        ("SnowGolem", false, 20, 1.6, 0.),
        ("Llama", false, 40, 1.6765, 0.95),
        ("TraderLlama", false, 40, 1.6765, 0.95),
        ("Llama", true, 40, 0.78825, 0.725),
        ("TraderLlama", true, 40, 0.78825, 0.725),
    ] {
        let key = format!("mob:{name}");
        let d = preview(&key, if young { "volley young" } else { "volley" })?;
        let period = interval * 2 + 8;
        assert_eq!(d.frames(), period);
        for frame in (0..period * 2).rev() {
            let f = frame % period;
            let (mut life, _) = d.actor.at_origin(77, f);
            d.attack.unwrap().enact(d.actor, frame, &mut life);
            let caster = &life.entities[0];
            let age = f % interval;
            let winding = interval - age;
            let released = f >= interval;
            let want = if released && age < 8 {
                Strike(age as u8)
            } else if winding <= 8 {
                Draw(((8 - winding) * 19 / 7) as u8)
            } else {
                Follow
            };
            assert_eq!(caster.mob_signal(), want, "{name} {young} {frame}");
            assert_eq!(life.entities.len(), 1 + usize::from(released && age <= 1));
            if let Some(e) = life.entities.get(1) {
                match e.body {
                    Body::Missile { arrow: false, .. } => assert_eq!(name, "SnowGolem"),
                    Body::Shot { kind: Spit, .. } => assert_ne!(name, "SnowGolem"),
                    _ => panic!("unexpected launch {:?}", e.body),
                }
                let (v, ticks) = e.projectile_sample().unwrap();
                assert_eq!(ticks, age);
                assert!(v[2] < -1.4);
                if age == 0 {
                    assert_eq!(e.at, [0., height, -lead]);
                    let speed = if name == "SnowGolem" { 1.6 } else { 1.5 };
                    assert!((Vec3::from(v).length() - speed).abs() < 0.0001);
                } else {
                    assert!(e.at[2] < -lead - 1.4);
                }
                for ornate in [false, true] {
                    let mut mesh = vec![];
                    crate::avatars::append_entity(&mut mesh, e, ornate);
                    assert!(!mesh.is_empty());
                }
            }
        }
    }
    assert!(preview("mob:SnowGolem", "volley young").is_err());
    assert!(preview("mob:Llama", "volley left").is_err());
    Ok(())
}
