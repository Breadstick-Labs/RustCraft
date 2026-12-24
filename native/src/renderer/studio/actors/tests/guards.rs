use super::*;
use rustcraft_survival::life::MobSignal;

#[test]
fn watchman_shows_only_the_cracks_and_poppy_and_replays_ten_tick_lifts() -> Result<()> {
    for (stage, coat) in Creature::IronGolem.coats_at(false).iter().enumerate() {
        for exercise in ["lift", "offer"] {
            let d = preview("mob:IronGolem", &format!("variant {coat} {exercise}"))?;
            for f in (0..80).rev() {
                let mut e = d.actor.at_origin(13, 0).0.entities.remove(0);
                d.exercise.unwrap().pose(f, &mut e);
                let lifting = exercise == "lift" && matches!(f, 28..=37 | 48..=57);
                assert_eq!(matches!(e.mob_signal(), MobSignal::Strike(_)), lifting);
                if lifting {
                    assert_eq!(e.mob_signal(), MobSignal::Strike(((f - 28) % 20) as u8));
                }
                let bloom = exercise == "offer" && (10..65).contains(&f);
                let code = stage as u8 | (u8::from(bloom) << 2);
                let model = CreatureModel::of(&e).unwrap();
                assert!(model == CreatureModel::Adult(Creature::IronGolem, code));
                e.fleece |= 16;
                assert!(CreatureModel::of(&e) == Some(model));
                if matches!(f, 9 | 10 | 33 | 37 | 38 | 64 | 65) {
                    for ornate in [false, true] {
                        let mut mesh = vec![];
                        model.append_with_style(&mut mesh, [0.; 3], ornate);
                        let ids: HashSet<_> = mesh.iter().map(|v| v.tile & 255).collect();
                        assert_eq!(ids, (202..=if bloom { 208 } else { 207 }).collect());
                        let max = mesh.iter().map(|v| v.pos[1]).fold(0., f32::max);
                        assert!((max - 2.7).abs() < 0.001);
                        assert!(mesh.iter().any(|v| v.pos[1] == 0.));
                    }
                }
            }
        }
    }
    for (key, options) in [
        ("mob:CopperGolem", "lift"),
        ("mob:IronGolem", "lift offer"),
        ("mob:IronGolem", "lift young"),
        ("mob:SnowGolem", "offer"),
    ] {
        assert!(preview(key, options).is_err());
    }
    Ok(())
}
