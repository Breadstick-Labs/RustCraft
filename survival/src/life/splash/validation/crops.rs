use super::*;
use crate::{alchemy::CARROT, mining::HarvestRoll};

#[test]
fn a_carrot_plants_or_feeds_but_a_direct_meal_ignores_the_farmland() {
    let mut l = Life::default();
    let mut w = arena();
    let soil = [0, 111, -1];
    let site = [0, 112, -1];
    let aim = Aim {
        hit: Some((soil, site)),
        can_place: true,
        ..AIM
    };
    let mut a = Explorer::default();
    a.vitals.food = 11;
    a.vitals.saturation = 0.;
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(CARROT)
    });
    w.set(0, 111, -1, Block::Farmland);
    l.act(&mut w, &mut a, aim, false, Some(Command::Eat));
    for _ in 0..32 {
        l.time += 1;
        l.act(&mut w, &mut a, aim, false, None);
    }
    assert_eq!(a.vitals.food, 14);
    assert!((a.vitals.saturation - 3.6).abs() < 0.001);
    assert_eq!(at(&mut w, site), Block::Air);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(CARROT)));
    let action = l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(action.changed, Some(site));
    assert_eq!(at(&mut w, site), Block::Carrots);
    assert_eq!(a.pack.items.belt[0], None);
    for _ in 0..4 {
        let age = at(&mut w, site).carrot_age().unwrap();
        if age == 7 {
            break;
        }
        l.time += 1;
        assert!(l.environment.fertilize_at(&mut w, l.time, site));
        let after = at(&mut w, site).carrot_age().unwrap();
        assert!(((age + 2).min(7)..=(age + 5).min(7)).contains(&after));
    }
    assert_eq!(at(&mut w, site), Block::Carrots7);
    assert!(!l.environment.fertilize(&mut w, site));
    record(
        "elixir_ingredient",
        CARROT,
        json!({"food":3,"saturation":a.vitals.saturation,"age":7,"direct":true}),
    );
}

#[test]
fn light_eight_allows_planting_and_nine_allows_growth_across_eight_saved_stages() {
    let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
    let p = [15, 110, 0];
    let mut env = crate::environment::Environment::default();
    w.set(15, 109, 0, Block::Farmland);
    assert!(!env.plant(&mut w, 0, p, Block::Carrots));
    w.set(21, 110, 0, Block::Torch);
    assert_eq!(w.light_at(p, 0), 8);
    assert!(env.plant(&mut w, 0, p, Block::Carrots));
    for t in 1..=200 {
        env.plant_tick(&mut w, t, 18000, p);
    }
    assert_eq!(at(&mut w, p), Block::Carrots);
    w.set(20, 110, 0, Block::Torch);
    assert_eq!(w.light_at(p, 0), 9);
    let mut first = vec![0];
    for t in 201..=1200 {
        let age = at(&mut w, p).carrot_age().unwrap();
        env.plant_tick(&mut w, t, 18000, p);
        let b = at(&mut w, p);
        if b.carrot_age() != Some(age) {
            assert_eq!(b.carrot_age(), Some(age + 1));
            first.push(t);
        }
        if b == Block::Carrots7 {
            break;
        }
    }
    assert_eq!(first.len(), 8);
    for age in 0..=7 {
        let b = Block::carrots(age);
        assert_eq!(
            b.state_id(),
            Block::DownPolishedBlackstonePressurePlate.state_id() + 1 + u16::from(age)
        );
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        assert_eq!(crate::placement::pick(b), Some(Stack::one(CARROT)));
        assert!(!b.is_solid());
        assert_eq!(b.ticks_as_plant(), age < 7);
        assert_eq!(rustcraft_voxel::lighting::opacity(b), 0);
        assert_eq!(b.launch_id(), 180);
    }
    assert_eq!(Block::SlimeBlock.state_id(), Block::Carrots7.state_id() + 1);
    record(
        "elixir_crop",
        "stages",
        json!({"plant":8,"grow":9,"visits":first,"start":Block::Carrots.state_id()}),
    );
}

#[test]
fn mature_and_unripe_loot_share_the_same_guarded_carrot() {
    let mut rates = Vec::new();
    for rank in 0..=3 {
        let magic = (0..20)
            .map(|i| crate::enchant::Enchantments((rank as u64) << (3 * i)))
            .find(|e| e.level(35) == rank)
            .unwrap();
        let mut count = [0u32; 9];
        for t in 0..12000 {
            let roll = HarvestRoll::new(200, t, [0, 112, -1]);
            let base = Some(Stack::one(CARROT));
            let before = roll.product(Block::Carrots6, 6, magic, base).unwrap();
            assert_eq!(before, Stack::one(CARROT));
            let s = roll.product(Block::Carrots7, 7, magic, base).unwrap();
            assert!(s.valid() && s.id == CARROT && (2..=5 + rank).contains(&s.count));
            count[s.count as usize] += 1;
        }
        let mean = count
            .iter()
            .enumerate()
            .map(|(i, n)| i as f64 * f64::from(*n))
            .sum::<f64>()
            / 12000.;
        assert!((mean - (2. + f64::from(3 + rank) * 4. / 7.)).abs() < 0.06);
        rates.push(count);
    }
    record(
        "elixir_crop",
        "yield",
        json!({"counts":rates,"attempts":12000}),
    );
}

#[test]
fn surveying_crops_and_slime_preserves_old_wood_fungi_and_stone_on_the_same_map() {
    use rustcraft_voxel::maps::{Atlas, SIZE, WINDOW, ink};

    let saved = [
        (17, [49, 96, 53]),
        (180, [86, 44, 62]),
        (181, [189, 48, 49]),
        (182, [22, 126, 134]),
        (183, [20, 180, 133]),
        (190, [151, 109, 77]),
        (191, [247, 233, 163]),
        (192, [112, 2, 0]),
    ];
    let mut pixels = vec![0u8; (SIZE * SIZE) as usize];
    let old = (SIZE * SIZE / 2 + SIZE / 2 - 12) as usize;
    for (i, &(byte, _)) in saved.iter().enumerate() {
        pixels[old + i] = byte;
    }
    let mut atlas: Atlas = serde_json::from_value(json!({
        "sheets": [{"origin":[-512,-512],"pixels":pixels}]
    }))
    .unwrap();
    let mut id = 1;
    let mut w = World::new(64);
    let unloaded = World::new(64);
    let middle = (WINDOW * WINDOW / 2) as usize;
    let check = |view: &[u8], current| {
        for (i, &(byte, rgb)) in saved.iter().enumerate() {
            let sample = view[middle - 12 + i];
            assert_eq!(sample, byte);
            assert_eq!(ink(sample), Some(rgb));
        }
        assert_eq!(view[middle], current);
    };
    check(&atlas.survey(&unloaded, &mut id, [4, 4]), 0);
    for (block, byte, rgb) in (0..=7)
        .map(|age| (Block::carrots(age), 193, [0, 124, 0]))
        .chain([(Block::SlimeBlock, 194, [127, 178, 56])])
    {
        w.set(4, 117, 4, block);
        check(&atlas.survey(&w, &mut id, [4, 4]), byte);
        assert_eq!(ink(byte), Some(rgb));
        atlas = reload(&atlas);
        check(&atlas.survey(&unloaded, &mut id, [4, 4]), byte);
    }
    record(
        "elixir_map",
        "ink",
        json!({
            "legacy": saved, "carrots":ink(193), "slime":ink(194)
        }),
    );
}
