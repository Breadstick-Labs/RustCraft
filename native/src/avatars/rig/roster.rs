//! Probe real render selections without enumerating the art directory.
//! Only selectors that change geometry or paint need distinct probes.
use crate::avatars::creatures::{CreatureModel as Model, Harness};
use rustcraft_survival::{
    fish::{Fish, Pattern, Puff, Size, Tropical},
    life::{ArmorMaterial, Creature, Weapon, horses::Armor},
    trim::worn_piece,
};

pub(crate) fn inventory() -> Vec<Model> {
    use Creature::*;
    let mut out = Vec::new();
    for &kind in Creature::ALL {
        for young in [false, true] {
            if young
                && kind.species().young.is_none()
                && !matches!(
                    kind,
                    Spider
                        | SnowGolem
                        | Skeleton
                        | Silverfish
                        | Ghast
                        | Enderman
                        | Creeper
                        | CaveSpider
                        | Blaze
                        | Stray
                        | Bogged
                        | Breeze
                )
            {
                continue;
            }
            let body = |code| {
                if young {
                    Model::Young(kind, code)
                } else {
                    Model::Adult(kind, code)
                }
            };
            let end = match kind {
                Villager | Zombie if !young => 105,
                Villager | Zombie | Bee | IronGolem => 7,
                Piglin | Pigman => 15,
                Horse => 34,
                Sheep => 32,
                Shulker => 15,
                Slime | MagmaCube => 4,
                SulfurCube => 31,
                Strider => 1,
                Skeleton | Stray | Bogged | Parched | Illusioner | Goat => 3,
                Frog | WanderingTrader | SnowGolem | Spider => 2,
                Enderman | Fox => 255,
                _ => kind.coats_at(young).len().saturating_sub(1) as u8,
            };
            for code in 0..=end {
                out.push(body(code));
                if kind == Zombie {
                    out.push(Model::Helmeted {
                        outfit: code,
                        young,
                    });
                }
                if kind.bondable() || kind == CopperGolem || (kind.tack_mount() && kind != Horse) {
                    out.push(body(code | 16));
                }
                if matches!(kind, Cat | Wolf | Parrot) {
                    for seated in [false, true] {
                        for dye in [1, 2] {
                            for coat in [code, code | 64] {
                                out.push(Model::Companion {
                                    kind,
                                    coat,
                                    young,
                                    seated,
                                    dye,
                                });
                                out.push(body(coat));
                            }
                        }
                    }
                }
            }
        }
        if kind.tack_mount() {
            for ridden in [false, true] {
                if kind == HappyGhast {
                    for color in [1, 2] {
                        out.push(Model::Tack(kind, Harness::Flight { color, ridden }));
                    }
                } else {
                    out.push(Model::Tack(kind, Harness::Saddle { ridden }));
                }
            }
            if kind.pack_slots() > 0 {
                out.push(Model::Tack(kind, Harness::Chest));
            }
            if matches!(kind, Llama | TraderLlama) {
                for color in [1, 2] {
                    out.push(Model::Tack(kind, Harness::Carpet(color)));
                }
            }
            if matches!(
                kind,
                Horse | ZombieHorse | SkeletonHorse | Nautilus | ZombieNautilus
            ) {
                for material in Armor::ALL {
                    for dye in [None, Some([0; 3]), Some([255; 3])] {
                        if material != Armor::Leather && dye.is_some() {
                            continue;
                        }
                        out.push(Model::Tack(kind, Harness::Armor { material, dye }));
                    }
                }
            }
        }
    }
    out.extend([
        Model::ChargedCreeper,
        Model::Adult(Sheep, 48),
        Model::Young(Sheep, 48),
    ]);
    for coat in 0..3 {
        out.push(Model::SaddledPig(coat));
    }
    for milk in [false, true] {
        out.push(Model::TraderDrink { milk });
    }
    for seated in [false, true] {
        for cracks in 0..4 {
            for dye in [None, Some([0; 3]), Some([255; 3])] {
                out.push(Model::WolfArmor {
                    seated,
                    dye,
                    cracks,
                });
            }
        }
    }
    out.extend(Size::ALL.map(|size| Model::Fish(Fish::Salmon(size))));
    out.extend(Puff::ALL.map(|puff| Model::Fish(Fish::Pufferfish(puff))));
    for pattern in Pattern::ALL {
        for colors in [0, 16, 255] {
            out.push(Model::Fish(Fish::Tropical(Tropical { pattern, colors })));
        }
    }
    for (young, tall) in [(false, false), (true, false), (false, true)] {
        for &weapon in Weapon::ALL {
            out.push(Model::Carried {
                weapon,
                young,
                tall,
                shell: None,
            });
        }
        for left in [false, true] {
            out.push(Model::Carried {
                weapon: Weapon::Bare,
                young,
                tall,
                shell: Some(left),
            });
        }
        for id in (0..=728).chain(761..=764) {
            let layer = Model::equipment(id, young, None, tall);
            if id == 0 || layer != Model::equipment(0, young, None, tall) {
                out.push(layer);
            }
            for shift in [1, 2] {
                let trimmed = 0x8000 | shift << 10 | id;
                if worn_piece(trimmed).1.is_some() {
                    out.push(Model::Equipment {
                        id: trimmed,
                        young,
                        tall,
                        shell: None,
                    });
                }
            }
        }
        for material in ArmorMaterial::ALL.into_iter().skip(1) {
            for slot in 0..4 {
                for archer in [false, true] {
                    for trim in [None, worn_piece(0x8400 | 298).1, worn_piece(0x8800 | 298).1] {
                        out.push(Model::Worn {
                            slot,
                            material,
                            trim,
                            dye: None,
                            young,
                            archer,
                            tall,
                        });
                    }
                }
            }
        }
    }
    out
}
