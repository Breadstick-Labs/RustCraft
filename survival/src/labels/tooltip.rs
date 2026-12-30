//! A stack's visible item facts, shared between inspection surfaces and
//! accessibility. Never display raw metadata, which can be a private ticket.
use crate::{
    Components, Stack,
    alchemy::{Dose, Effect, Formula},
    equipment, item,
    life::{combat::weapon, equipment::Gear, horses::Armor},
};
use rustcraft_voxel::Block;

#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    pub creative: bool,
    pub advanced: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Common,
    Uncommon,
    Rare,
    Epic,
    Muted,
    Technical,
    Total,
    Bonus,
    Penalty,
    Enchantment,
    Curse,
    Lore,
    Dyed,
    Hint,
}

use Style::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Description {
    pub lines: Vec<(Style, String)>,
}

impl Description {
    pub fn plain(&self) -> String {
        self.lines
            .iter()
            .map(|(_, line)| line.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn line(&mut self, style: Style, line: impl Into<String>) {
        self.lines.push((style, line.into()));
    }

    fn section(&mut self, heading: &str) {
        self.line(Muted, "");
        self.line(Muted, heading);
    }

    fn attributes(&mut self, stack: Stack) {
        if let Some(attack) = weapon(stack.id) {
            self.section("When in Main Hand:");
            self.line(Total, format!(" {} Attack Damage", attack.damage));
            self.line(Total, format!(" {} Attack Speed", attack.speed));
        }
        let gear = equipment(stack.id);
        let (armor, toughness, resistance) = if let Some(slot) = gear.armor_slot() {
            self.section(
                [
                    "When on Head:",
                    "When on Chest:",
                    "When on Legs:",
                    "When on Feet:",
                ][usize::from(slot)],
            );
            (
                gear.armor,
                stack.armor_toughness(),
                stack.knockback_resistance(),
            )
        } else if let Some(tack) = Armor::of(stack.id) {
            self.section("When equipped:");
            (
                tack.points(),
                tack.toughness(),
                ((1. - tack.knockback_scale()) * 10.).round() as u8,
            )
        } else {
            return;
        };
        for (value, name) in [
            (armor, "Armor"),
            (toughness, "Armor Toughness"),
            (resistance, "Knockback Resistance"),
        ] {
            if value > 0 {
                self.line(Bonus, format!("+{value} {name}"));
            }
        }
    }

    fn effects(&mut self, doses: impl Iterator<Item = Dose>) {
        use Effect::*;
        let mut changes = vec![];
        for dose in doses {
            let name = match dose.effect {
                Speed => "Speed",
                Slowness => "Slowness",
                Strength => "Strength",
                Healing => "Instant Health",
                Harming => "Instant Damage",
                Regeneration => "Regeneration",
                FireResistance => "Fire Resistance",
                Weakness => "Weakness",
                Poison => "Poison",
                Hunger => "Hunger",
                Nausea => "Nausea",
                WaterBreathing => "Water Breathing",
                NightVision => "Night Vision",
                Invisibility => "Invisibility",
                JumpBoost => "Jump Boost",
                Luck => "Luck",
                Resistance => "Resistance",
                SlowFalling => "Slow Falling",
                Infested => "Infested",
                Oozing => "Oozing",
                Weaving => "Weaving",
                WindCharged => "Wind Charged",
                Freezing => "Freezing",
                Glowing => "Glowing",
                Haste => "Haste",
                ConduitPower => "Conduit Power",
                Levitation => "Levitation",
                DolphinsGrace => "Dolphin's Grace",
                Blindness => "Blindness",
                Wither => "Wither",
                Saturation => "Saturation",
            };
            let tone = match dose.effect {
                Slowness | Harming | Weakness | Poison | Hunger | Nausea | Freezing
                | Levitation | Blindness | Wither => Penalty,
                _ => Bonus,
            };
            let level = dose.amplifier + 1;
            let mut text = name.to_owned();
            if level > 1 {
                text.push_str(rank(level));
            }
            if dose.ticks > 1 && dose.effect != Saturation {
                let sec = dose.ticks / 20;
                text.push_str(&format!(" ({}:{:02})", sec / 60, sec % 60));
            }
            self.line(tone, text);
            let change = match dose.effect {
                Speed => format!("+{}% Speed", Gear::SPEED_PERCENT * level),
                Slowness => format!("-{}% Speed", Gear::SLOW_PERCENT * level),
                Strength => format!("+{} Attack Damage", Gear::STRENGTH * level),
                Weakness => format!("-{} Attack Damage", Gear::LIVE_WEAKNESS),
                Luck => format!("+{level} Luck"),
                _ => continue,
            };
            changes.push((tone, change));
        }
        if self.lines.len() == 1 {
            self.line(Muted, "No Effects");
        }
        if !changes.is_empty() {
            self.section("When Applied:");
            self.lines.extend(changes);
        }
    }

    fn details(&mut self, s: Stack, view: View) {
        match s.components() {
            Some(Components::FireworkStar(burst)) => {
                for fact in burst.details() {
                    self.line(Muted, fact);
                }
            }
            Some(Components::FireworkRocket(rocket)) => {
                self.line(Muted, format!("Flight Duration {}", rocket.flight));
                if rocket.stars > 0 {
                    self.line(
                        Muted,
                        format!(
                            "{} explosive star{}",
                            rocket.stars,
                            if rocket.stars == 1 { "" } else { "s" }
                        ),
                    );
                }
                for fact in rocket.burst.details() {
                    self.line(Muted, fact);
                }
            }
            Some(Components::Equipment(tool)) => {
                if let Some(trim) = tool.trim {
                    self.line(Muted, "Upgrade:");
                    self.line(Bonus, format!(" {} Armor Trim", trim.pattern()));
                    self.line(Bonus, format!(" {} Material", trim.name()));
                }
                if s.id == crate::life::combat::SHIELD {
                    if tool.shield_banner.is_none() {
                        self.line(Hint, "Craft with a banner to decorate");
                    }
                    self.line(Hint, "Repair with planks at an anvil");
                }
                if let Some(arrow) = tool.loaded_arrow {
                    self.line(Muted, format!("Projectile: {}", title(arrow)));
                }
            }
            Some(Components::Map { sheet, dimension }) if sheet != 0 || dimension.is_some() => {
                self.line(Muted, format!("ID #{sheet}"));
                if let Some(dim) = dimension {
                    self.line(Muted, format!("{dim:?}"));
                }
            }
            Some(Components::Omen(level)) => {
                if let Some(rank) = omen_rank(u64::from(level)) {
                    self.line(Bonus, format!("Bad Omen{rank} (100:00)"));
                }
            }
            Some(Components::Stew(Some(effect))) if view.creative => {
                self.effects(std::iter::once(effect))
            }
            Some(Components::Compass(Some((_, dim)))) if view.advanced => {
                self.line(Muted, format!("Bound in the {dim:?}"));
            }
            Some(Components::ExplorerMap(target)) => {
                self.line(
                    Muted,
                    if target.is_some() {
                        "Follow the red marker in the Overworld"
                    } else {
                        "Use in the Overworld to mark a destination"
                    },
                );
            }
            Some(Components::Bundle { used, .. }) => {
                self.line(Muted, format!("Capacity: {used} / 64"));
                self.line(Hint, "Click with an item to pack it");
                self.line(Hint, "Right-click with an empty hand to unpack");
            }
            Some(Components::Shulker(Some(_))) => {
                self.line(Muted, "Contains items · Place and open to inspect")
            }
            Some(Components::Elixir(recipe, form)) => self.effects(recipe.doses(form)),
            Some(Components::Hive {
                residents, honey, ..
            }) => {
                self.line(Muted, format!("Bees: {residents} / 3"));
                self.line(Muted, format!("Honey: {honey} / 5"));
            }
            _ => {}
        }
        match s.id {
            52 | 4318 => {
                self.line(Muted, "Interact with Spawn Egg:");
                self.line(Bonus, " Sets Mob Type");
            }
            id if crate::trim::is_template(id) => {
                self.line(Muted, "Smithing Template");
                self.section("Applies to:");
                self.line(Bonus, " Armor");
                self.line(Muted, "Ingredients:");
                self.line(Bonus, " Ingots and crystals");
            }
            662 => {
                self.line(Muted, "Smithing Template");
                self.section("Applies to:");
                self.line(Bonus, " Diamond Equipment");
                self.line(Muted, "Ingredients:");
                self.line(Bonus, " Netherite Ingot");
            }
            2256..=crate::furnishings::Record::RELIC => {
                if let Some(track) = item(s.id).and_then(|def| def.name.strip_prefix("Music disc "))
                {
                    self.line(Muted, track);
                }
            }
            680 | 681 | 693..=699 | 730..=743 => {
                self.line(
                    Hint,
                    "Combine four sherds or bricks to make a decorated pot",
                );
            }
            775 => {
                self.line(Hint, "Use for enchanting or armor trims");
                self.line(Hint, "Craft into blue dye");
            }
            4328 => {
                let mut materials = String::new();
                super::append_pot_materials(&mut materials, s);
                for side in materials.lines().skip(1) {
                    self.line(Muted, side);
                }
            }
            id if crate::stations::STENCILS.iter().any(|&(n, _)| n == id) => {
                self.line(Hint, "Reusable at a loom with a banner and dye");
            }
            836 => self.line(
                Hint,
                "Creative operators · /logic cart day|night|clear|inspect",
            ),
            837 => self.line(
                Hint,
                "Creative operators · Mine selects · Use edits · Sneak reverses",
            ),
            4399 | 4400 => self.line(Hint, "Creative operators · /test help"),
            id if Block::is_logic_item(id) => self.line(Hint, "Creative operators · /logic help"),
            id if Block::is_operator_item(id) => self.line(Hint, "Creative operators only"),
            _ => {}
        }
        if let Some(detail) = crate::fish::Fish::bucket_detail(s) {
            self.line(Muted, detail);
        }
        if !s.is_ominous_banner() {
            for (pattern, dye) in s.shield_banner().unwrap_or(s).banner_layers() {
                let pigment = super::variant_name(Stack::dye(15 - dye).unwrap());
                let motif = crate::stations::pattern_name(pattern).expect("validated banner layer");
                self.line(Muted, format!("{motif} · {pigment}"));
            }
        }
        for (name, level) in s.spells().names() {
            let suffix = if level == 1 && matches!(name, "Silk Touch" | "Aqua Affinity") {
                ""
            } else {
                rank(level)
            };
            self.line(Enchantment, format!("{name}{suffix}"));
        }
        if let Some([r, g, b]) = Armor::tint(s)
            .or_else(|| s.wolf_tint())
            .or_else(|| s.leather_tint())
        {
            if view.advanced {
                self.line(Muted, format!("Color: #{r:02X}{g:02X}{b:02X}"));
            } else {
                self.line(Dyed, "Dyed");
            }
        }
    }
}

pub(super) fn rank(level: u8) -> &'static str {
    ["", " I", " II", " III", " IV", " V", " VI", " VII"][usize::from(level)]
}

pub(super) fn omen_rank(amplifier: u64) -> Option<&'static str> {
    match amplifier {
        0 => Some(""),
        1..=4 => Some(rank(amplifier as u8 + 1)),
        _ => None,
    }
}

fn rarity(s: Stack) -> Style {
    let base = match s.id {
        122 | 678 | 4317 | 4321 | 4389 | 4391 | 4394..=4400 => Epic,
        403 | 689 | 4325 | 4380 => Rare,
        302..=305
        | 583
        | 662
        | crate::trim::TIDE..=760
        | 677
        | 680
        | 681
        | 690
        | 691
        | 693..=699
        | 2256..=crate::furnishings::Record::RELIC
        | 4320
        | 4322..=4324
        | 4326
        | 4381 => Uncommon,
        _ if s.is_ominous_banner() => Uncommon,
        _ => Common,
    };
    if s.id == 403 || s.spells().0 == 0 {
        return base;
    }
    match base {
        Common | Uncommon => Rare,
        _ => Epic,
    }
}

fn title(s: Stack) -> String {
    if Formula::read(s).is_some() {
        return super::elixir_title(s);
    }
    if s.id == 4390 {
        return super::name(Some(Stack { count: 1, ..s }));
    }
    if matches!(s.id, 2256..=crate::furnishings::Record::RELIC) {
        return "Music Disc".into();
    }
    if let Some(pattern) = crate::trim::pattern(s.id) {
        return format!("{pattern} Armor Trim");
    }
    if s.id == 662 {
        return "Netherite Upgrade".into();
    }
    if matches!(s.id, 403 | 677)
        || s.hive_bees().is_some()
        || Armor::tint(s).is_some()
        || s.wolf_tint().is_some()
        || s.leather_tint().is_some()
        || crate::fish::Fish::bucket_detail(s).is_some()
    {
        return item(s.id).map_or("?", |def| def.name).to_owned();
    }
    super::variant_name(s)
}

/// Villager trades are single-line world prompts. Keep lot sizes and
/// summarize the same equipment totals without expanding the HUD.
pub fn trade_label(s: Stack) -> String {
    let label = super::name(Some(s));
    if let Some(attack) = weapon(s.id) {
        format!("{label} ({} damage, {}/s)", attack.damage, attack.speed)
    } else if equipment(s.id).armor > 0 {
        format!("{label} (+{} armor)", equipment(s.id).armor)
    } else {
        label
    }
}

pub fn describe(s: Stack, view: View) -> Description {
    let mut tip = Description::default();
    tip.line(rarity(s), title(s));
    tip.details(s, view);
    tip.attributes(s);
    if view.advanced {
        if let Some(wear) = s.durability().filter(|d| d.remaining < d.total) {
            tip.line(
                Common,
                format!("Durability: {} / {}", wear.remaining, wear.total),
            );
        }
        if let Some(key) = s.display_key() {
            tip.line(Technical, format!("rustcraft:{key}"));
        }
        tip.line(Technical, format!("Item ID {}", s.id));
    }
    tip
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ITEMS,
        alchemy::{Delivery, Grade, Kind},
        creative,
    };

    #[test]
    fn shield_titles_identify_the_base_and_tooltips_keep_every_layer_and_rank() {
        let mut bare = Stack::one(crate::life::combat::SHIELD);
        assert!(
            describe(bare, Default::default())
                .plain()
                .contains("Craft with a banner")
        );
        let mut spells = bare.spells();
        spells.add(34, 3);
        bare.enchant(spells);
        let flag = crate::stations::preview([Stack::one(4271), Stack::dye(4).unwrap()], 6).unwrap();
        let shield = bare.decorate_shield(flag).unwrap();
        assert_eq!(crate::labels::name(Some(shield)), "Enchanted Red Shield");
        let text = describe(shield, Default::default()).plain();
        assert!(text.contains("Red Shield"));
        assert!(text.contains("Fess · Blue Dye"));
        assert!(text.contains("Unbreaking III"));
        assert!(text.contains("Repair with planks"));
        assert!(!text.contains("Craft with a banner"));
        let ominous = bare.decorate_shield(Stack::ominous_banner()).unwrap();
        let text = describe(ominous, Default::default()).plain();
        assert!(text.contains("Ominous Shield"));
        assert!(text.contains("Roundel · Light gray Dye"));
        assert!(text.contains("Bordure · Black Dye"));
    }

    #[test]
    fn special_disc_tooltips_distinguish_the_two_titles() {
        for (id, label) in [(2268, "Tears"), (2269, "Lava Chicken")] {
            let (_, stack, _) = creative::search(&id.to_string())
                .find(|(_, stack, _)| stack.id == id)
                .unwrap();
            assert_eq!(stack, Stack::one(id));
            let tip = describe(stack, NORMAL);
            assert_eq!(tip.lines[0].1, "Music Disc");
            assert_eq!(tip.lines[1], (Muted, label.to_string()));
        }
    }

    #[test]
    fn ominous_bottle_levels_survive_inventory_and_show_the_effect() {
        let mut inventory = crate::Inventory::default();
        let mut labels = std::collections::BTreeSet::new();
        for (meta, level) in ["", " II", " III", " IV", " V"].into_iter().enumerate() {
            let (_, s, _) = creative::search("677")
                .find(|(_, stack, _)| stack.id == 677 && stack.meta == meta as u64)
                .unwrap();
            assert_eq!((s.id, s.meta, s.count), (677, meta as u64, 64));
            let single = Stack { count: 1, ..s };
            assert!(s.valid_for_transfer());
            assert!(labels.insert(crate::labels::name(Some(single))));
            let tip = describe(s, NORMAL);
            assert_eq!(tip.lines[1], (Bonus, format!("Bad Omen{level} (100:00)")));
            assert_eq!(inventory.insert(single), None);
            assert_eq!(inventory.insert(single), None);
            assert_eq!(inventory.belt[meta], Some(Stack { count: 2, ..s }));
            assert_eq!(
                serde_json::from_slice::<Stack>(&serde_json::to_vec(&s).unwrap()).unwrap(),
                s
            );
        }
        for meta in [5, 255, 1 << 32, u64::MAX] {
            let invalid = Stack {
                meta,
                ..Stack::one(677)
            };
            assert!(!invalid.valid_for_transfer());
            assert_eq!(inventory.insert(invalid), Some(invalid));
        }
    }

    const NORMAL: View = View {
        creative: false,
        advanced: false,
    };
    const ADVANCED: View = View {
        creative: false,
        advanced: true,
    };

    fn verify(stack: Stack) {
        let ordinary = describe(stack, NORMAL);
        let advanced = describe(stack, ADVANCED);
        let title = &ordinary.lines[0].1;
        assert!(!title.is_empty() && title != "?", "{stack:?}");
        assert_eq!(advanced.lines[0], ordinary.lines[0]);
        assert_eq!(ordinary, describe(Stack { count: 1, ..stack }, NORMAL));
        assert!(advanced.plain().ends_with(&format!("Item ID {}", stack.id)));
        if stack.id != 682 {
            assert_eq!(
                ordinary,
                describe(
                    stack,
                    View {
                        creative: true,
                        ..NORMAL
                    }
                )
            );
        }
    }

    #[test]
    fn pottery_stencils_and_minerals_explain_their_uses() {
        for id in 730..=743 {
            let tip = describe(Stack::one(id), NORMAL).plain();
            assert!(tip.contains("Pottery Sherd") && tip.contains("decorated pot"));
        }
        for &(id, pattern) in crate::stations::STENCILS {
            let tip = describe(Stack::one(id), NORMAL).plain();
            assert!(
                tip.contains(pattern) && tip.contains("Reusable at a loom"),
                "{tip}"
            );
        }
        let mineral = describe(Stack::one(775), NORMAL).plain();
        let dye = describe(Stack::dye(4).unwrap(), NORMAL).plain();
        assert!(mineral.starts_with("Lapis Lazuli") && mineral.contains("enchanting"));
        assert!(dye.starts_with("Blue Dye") && !dye.contains("enchanting"));
    }

    #[test]
    fn registry_including_noncreative_variants_and_damaged_equipment() {
        for item in ITEMS {
            let stack = Stack::one(item.id);
            verify(stack);
            if item.wear > 1 {
                let used = Stack {
                    meta: u64::from(item.wear - 1),
                    ..stack
                };
                verify(used);
                assert!(
                    describe(used, ADVANCED)
                        .plain()
                        .contains("Durability: 1 / ")
                );
                assert!(!describe(stack, ADVANCED).plain().contains("Durability"));
            }
        }
        for row in include_str!("../../variants.csv").lines().skip(1) {
            let [slot, id, meta, name, _]: [&str; 5] =
                row.split(',').collect::<Vec<_>>().try_into().unwrap();
            let id: u16 = id.parse().unwrap();
            let meta: u64 = meta.parse().unwrap();
            let stack = if name == "ominous_banner" {
                Stack::ominous_banner()
            } else {
                Stack {
                    meta,
                    ..Stack::one(id)
                }
            };
            assert_eq!(creative::variant_key(id, meta), Some(name));
            verify(stack);
            if let Ok(index) = slot.parse::<usize>()
                && let Some(selected) = creative::stack(index)
            {
                assert_eq!(describe(stack, NORMAL), describe(selected, NORMAL));
            }
        }
        for egg in crate::eggs::EGGS {
            let stack = Stack {
                meta: egg.meta.into(),
                ..Stack::one(383)
            };
            verify(stack);
            assert!(describe(stack, NORMAL).plain().contains(egg.name));
        }
        for recipe in Formula::all() {
            for form in [
                Delivery::Drink,
                Delivery::Splash,
                Delivery::Lingering,
                Delivery::Tipped,
            ] {
                let s = recipe.stack(form);
                verify(s);
                assert_eq!(
                    describe(s, NORMAL).plain().contains("No Effects"),
                    recipe.doses(form).next().is_none()
                );
            }
        }
    }

    #[test]
    fn goldens_separate_totals_bonuses_penalties_and_wear() {
        let mut sword = Stack::one(272);
        let tip = describe(sword, NORMAL);
        assert_eq!(
            tip.plain(),
            "Stone Sword\n\nWhen in Main Hand:\n 5 Attack Damage\n 1.6 Attack Speed"
        );
        assert_eq!(
            tip.lines.iter().map(|l| l.0).collect::<Vec<_>>(),
            [Common, Muted, Muted, Total, Total]
        );
        sword.meta = 3;
        let mut spells = crate::enchant::Enchantments::default();
        spells.add(16, 3);
        sword.enchant(spells);
        let tip = describe(sword, ADVANCED);
        assert_eq!(tip.lines[0].0, Rare);
        assert_eq!(tip.lines[1], (Enchantment, "Sharpness III".into()));
        assert!(
            tip.plain()
                .ends_with("Durability: 128 / 131\nrustcraft:stone_sword\nItem ID 272")
        );
        assert!(
            describe(Stack::one(669), NORMAL)
                .plain()
                .ends_with("When on Chest:\n+8 Armor\n+3 Armor Toughness\n+1 Knockback Resistance")
        );
        let slow = Formula::find(Kind::Slowness, Grade::Strong)
            .unwrap()
            .stack(Delivery::Drink);
        let tip = describe(slow, NORMAL);
        assert_eq!(tip.lines.last(), Some(&(Penalty, "-60% Speed".into())));
        let haste = Formula::find(Kind::Swiftness, Grade::Strong)
            .unwrap()
            .stack(Delivery::Tipped);
        assert_eq!(
            describe(haste, NORMAL).plain(),
            "Arrow of Swiftness\nSpeed II (0:11)\n\nWhen Applied:\n+40% Speed"
        );
    }

    #[test]
    fn inspection_respects_hidden_details() {
        for meta in 1..=36 {
            let stew = Stack {
                meta,
                ..Stack::one(682)
            };
            assert_eq!(describe(stew, NORMAL).plain(), "Suspicious Stew");
            let creative = describe(
                stew,
                View {
                    creative: true,
                    ..NORMAL
                },
            );
            assert!(creative.lines.len() > 1);
            if matches!(meta, 12 | 34..=36) {
                assert_eq!(creative.plain(), "Suspicious Stew\nSaturation");
            }
            assert_eq!(
                describe(stew, ADVANCED),
                describe(Stack::one(682), ADVANCED)
            );
        }
        for id in [386, 4337, 4353] {
            let s = Stack {
                meta: 123456789,
                ..Stack::one(id)
            };
            for view in [NORMAL, ADVANCED] {
                let text = describe(s, view).plain();
                assert!(!text.contains("123456789"));
                assert_eq!(text.contains("Contains items"), id != 386);
            }
        }
        assert_eq!(
            describe(Stack::ominous_banner(), ADVANCED).plain(),
            "Ominous Banner\nrustcraft:ominous_banner\nItem ID 4257"
        );
        let horse = Stack {
            meta: 0x123457,
            ..Stack::one(512)
        };
        assert_eq!(describe(horse, NORMAL).lines[1], (Dyed, "Dyed".into()));
        assert_eq!(describe(horse, ADVANCED).lines[1].1, "Color: #123456");
    }

    #[test]
    fn trades_keep_quantities_and_equipment_totals() {
        assert_eq!(
            trade_label(Stack::one(403)),
            "Enchanted Book · Frost Walker I"
        );
        assert_eq!(trade_label(Stack::one(258)), "Iron Axe (9 damage, 0.9/s)");
        assert_eq!(trade_label(Stack::one(306)), "Iron Helmet (+2 armor)");
        assert_eq!(
            trade_label(Stack {
                count: 6,
                ..Stack::one(297)
            }),
            "Bread ×6"
        );
    }

    #[test]
    fn inspect_dynamic_stacks_without_losing_their_variant() {
        use crate::{
            fish::{Fish, Pattern, Size, Tropical},
            stations::{PATTERNS, preview},
        };
        for pattern in Pattern::ALL {
            for colors in u8::MIN..=u8::MAX {
                let t = Tropical { pattern, colors };
                let s = Fish::Tropical(t).bucket(3).unwrap();
                assert_eq!(describe(s, NORMAL).lines[1].1, t.label());
                assert_eq!(
                    describe(s, ADVANCED),
                    describe(Fish::Tropical(t).bucket(1).unwrap(), ADVANCED)
                );
            }
        }
        for size in Size::ALL {
            let s = Fish::Salmon(size).bucket(2).unwrap();
            assert_eq!(describe(s, NORMAL).lines[1].1, format!("{size:?}"));
        }
        for (i, pattern) in PATTERNS.iter().enumerate() {
            for meta in 0..16 {
                let dye = Stack::dye(meta).unwrap();
                let banner = preview([Stack::one(4257), dye], i as u8 + 1).unwrap();
                let label = describe(banner, NORMAL);
                assert_eq!(
                    label.lines[1].1,
                    if meta == 15 {
                        format!("{pattern} · White Dye")
                    } else {
                        format!("{pattern} · {}", super::super::variant_name(dye))
                    }
                );
            }
        }
        for bees in 0..=3 {
            for honey in 0..=5 {
                let stack = Stack {
                    meta: (if bees > 0 { 4 << 5 } else { 0 }) + bees * 8 + honey,
                    ..Stack::one(237)
                };
                let label = describe(stack, NORMAL);
                assert_eq!(label.lines[1].1, format!("Bees: {bees} / 3"));
                assert_eq!(label.lines[2].1, format!("Honey: {honey} / 5"));
            }
        }
        for dim in 1..=3 {
            let s = Stack {
                meta: dim << 16 | 128,
                ..Stack::one(358)
            };
            assert_eq!(describe(s, NORMAL).lines[1].1, "ID #128");
            assert_eq!(
                describe(s, NORMAL).lines[2].1,
                format!("{:?}", s.map_dimension().unwrap())
            );
        }
        for level in 0..=15 {
            let s = Stack {
                meta: level + 1,
                ..Stack::one(4390)
            };
            assert!(
                describe(s, NORMAL)
                    .plain()
                    .starts_with(&format!("Light {level}\n"))
            );
        }
        for (meta, rank) in [(0, "I"), (1, "II")] {
            let s = Stack {
                meta,
                ..Stack::one(403)
            };
            assert_eq!(
                describe(s, NORMAL).plain(),
                format!("Enchanted Book\nFrost Walker {rank}")
            );
        }
    }
}
