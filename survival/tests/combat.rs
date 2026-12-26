use rustcraft_survival::{Difficulty, Stack, life::Explorer, progress::Mode};

#[test]
fn armor_absorbs_contact_accumulates_fractional_damage_and_breaks() {
    let mut miner = Explorer::default();
    miner.vitals.food = 17; // Keep the armor damage visible between hits.
    miner.gear.armor = [310, 311, 312, 313].map(|id| Some(Stack::one(id)));
    assert_eq!(miner.gear.armor_points(), 20);
    for round in 0..5 {
        miner.hurt(1, 0, true);
        miner.hurt(1, 0, true);
        for _ in 0..20 {
            miner
                .vitals
                .tick(Difficulty::Normal, false, false, false, false);
        }
        assert!(
            miner
                .gear
                .armor
                .iter()
                .flatten()
                .all(|s| s.damage() == round + 1)
        );
    }
    assert_eq!(miner.vitals.health, 19);
    let helm = miner.gear.armor[0].as_mut().unwrap();
    helm.meta = u64::from(rustcraft_survival::item(helm.id).unwrap().wear - 1);
    miner.hurt(8, 0, true);
    assert!(miner.gear.armor[0].is_none());
    assert_eq!(miner.gear.armor[1].unwrap().damage(), 7);
}
#[test]
fn fall_damage_and_creative_do_not_wear_protective_gear() {
    let mut player = Explorer::default();
    player.gear.armor[0] = Some(Stack::one(310));
    player.hurt(4, 2, false);
    assert_eq!(player.vitals.health, 16);
    assert_eq!(player.gear.armor[0].unwrap().damage(), 0);
    player.mode = Mode::Creative;
    player.hurt(20, 0, true);
    assert_eq!(player.vitals.health, 16);
    assert_eq!(player.gear.armor[0].unwrap().damage(), 0);
}

#[test]
fn tougher_equipment_reduces_heavy_contact_damage_and_impulse() {
    for (first, loss, scale) in [(310, 3, 1.), (668, 2, 0.6)] {
        let mut player = Explorer::default();
        player.gear.armor = std::array::from_fn(|i| Some(Stack::one(first + i as u16)));
        player.hurt(10, 0, true);
        assert_eq!(20 - player.vitals.health, loss);
        assert_eq!(player.gear.knockback_scale(), scale);
    }
}

#[test]
fn heavy_blasts_and_projectiles_pierce_armor_according_to_toughness() {
    // A 20-point hit leaves 5, 15 or 16 effective defense points.
    for (first, loss) in [(306, 16), (310, 8), (668, 7)] {
        for protection in [0, 3, 4] {
            let mut player = Explorer::default();
            player.gear.armor = std::array::from_fn(|i| Some(Stack::one(first + i as u16)));
            player.hurt(20, protection, true);
            assert_eq!(20 - player.vitals.health, loss, "{first} / {protection}");
            player.hurt(20, protection, true);
            assert_eq!(20 - player.vitals.health, loss);
            assert!(
                player
                    .gear
                    .armor
                    .into_iter()
                    .all(|piece| piece.unwrap().damage() == 5)
            );
        }
    }
}
