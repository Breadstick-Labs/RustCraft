//! An idle piglin looks at held gold. This is independent of its route,
//! its response to gold armor, and the single ingot it accepts in barter.
use super::*;

fn loved(stack: Stack) -> bool {
    let gold = match stack.id {
        // Gilded blackstone and golden dandelions share their item IDs.
        174 | 250 => stack.meta == 4,
        // Ore and metal, weighted plate, clock and bell.
        14 | 41 | 207 | 266 | 347 | 645 | 4101 | 4106 | 4110 | 4288 => true,
        // Tools, equipment and mount armor, including used pieces.
        283..=286 | 294 | 314..=317 | 418 | 528 | 537 => true,
        // Golden apples, glistering melon and golden carrot.
        322 | 382 | 584 | 701 => true,
        _ => false,
    };
    gold && stack.valid()
}

/// Build a list once, and only if an idle piglin needs it. A sorted
/// strip query bounds the candidates before checking loaded sight lines.
pub(in crate::life::wildlife) struct GoldHolders<'a> {
    players: &'a [Observer],
    sorted: Option<Vec<&'a Observer>>,
}

impl<'a> GoldHolders<'a> {
    pub(in crate::life::wildlife) fn new(players: &'a [Observer]) -> Self {
        Self {
            players,
            sorted: None,
        }
    }

    fn nearest(&mut self, w: &mut World, me: Mob, range: f32) -> Option<Point> {
        let holders = self.sorted.get_or_insert_with(|| {
            let mut players: Vec<_> = self
                .players
                .iter()
                .filter(|p| p.active && p.offers(loved))
                .collect();
            players.sort_unstable_by(|a, b| a.feet[0].total_cmp(&b.feet[0]));
            players
        });
        let follow = f32::from(me.kind.species().follow_range);
        let first = holders.partition_point(|p| p.feet[0] < me.at[0] - range);
        let mut best = (range * range, u64::MAX);
        let mut eye = None;
        for p in &holders[first..] {
            if p.feet[0] > me.at[0] + range {
                break;
            }
            let key = (dist(p.feet, me.at), p.owner);
            if key <= best
                && key.0 <= attention::detection_range(me, p, follow).powi(2)
                && terrain::loaded_sight(w, above(me.at, me.eye_height()), p.eye)
            {
                best = key;
                eye = Some(p.eye);
            }
        }
        eye
    }

    pub(in crate::life::wildlife) fn watch(&mut self, w: &mut World, s: &Senses, b: &mut Brain) {
        let range = match b.plan.goal {
            Goal::Rest | Goal::Roam => 14.,
            Goal::Sit if s.seats.contains_key(&s.me.id) => 8.,
            _ => return,
        };
        if b.free_to_hunt(s.now)
            && b.signal(s.now).is_none()
            && let Some(eye) = self.nearest(w, s.me, range)
        {
            b.attention
                .get_or_insert_with(Default::default)
                .face(s, Some(eye), false);
        }
    }
}

#[test]
fn gold_attention_is_variant_specific_and_includes_worn_tools() {
    let mut names = vec![];
    for &(key, (id, variant)) in crate::creative::VARIANTS {
        if loved(crate::creative::resolve(id, variant)) {
            names.push(key);
        }
    }
    assert_eq!(
        names,
        [
            "bell",
            "block_of_gold",
            "clock",
            "deepslate_gold_ore",
            "enchanted_golden_apple",
            "gilded_blackstone",
            "glistering_melon",
            "gold_ingot",
            "gold_ore",
            "golden_apple",
            "golden_axe",
            "golden_boots",
            "golden_carrot",
            "golden_chestplate",
            "golden_dandelion",
            "golden_helmet",
            "golden_hoe",
            "golden_horse_armor",
            "golden_leggings",
            "golden_nautilus_armor",
            "golden_pickaxe",
            "golden_shovel",
            "golden_spear",
            "golden_sword",
            "light_weighted_pressure_plate",
            "nether_gold_ore",
            "raw_gold",
            "raw_gold_block",
        ]
    );
    assert!(loved(Stack {
        meta: 5,
        ..Stack::one(283)
    }));
    assert!(!loved(Stack {
        count: 0,
        ..Stack::one(266)
    }));
}
