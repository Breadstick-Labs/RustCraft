//! The server saves both genes with the family. A visible panda has
//! only its expressed coat, just like one in a world predating genetics.
use super::*;
mod behavior;
mod meals;
pub(super) use behavior::Activity;
pub(super) use meals::Forage;
pub(in crate::life) use meals::Meal;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[repr(u8)]
pub(super) enum Gene {
    Normal,
    Lazy,
    Worried,
    Playful,
    Brown,
    Weak,
    Aggressive,
}

use Gene::*;
const ALL: [Gene; 7] = [Normal, Lazy, Worried, Playful, Brown, Weak, Aggressive];

fn draw(roll: u64) -> Gene {
    match roll % 16 {
        0..=4 => Normal,
        5..=9 => Weak,
        10..=11 => Brown,
        12 => Lazy,
        13 => Worried,
        14 => Playful,
        _ => Aggressive,
    }
}

fn express([main, hidden]: [Gene; 2]) -> Gene {
    if matches!(main, Brown | Weak) && main != hidden {
        Normal
    } else {
        main
    }
}

fn inherit(a: [Gene; 2], b: [Gene; 2], roll: u64) -> [Gene; 2] {
    let mut genes = [a[(roll & 1) as usize], b[((roll >> 1) & 1) as usize]];
    if roll & 4 != 0 {
        genes.swap(0, 1);
    }
    // Each inherited gene gets a separate one-in-32 replacement roll.
    let mut bits = roll >> 3;
    for gene in &mut genes {
        if bits & 31 == 0 {
            *gene = draw(bits >> 5);
        }
        bits >>= 9;
    }
    genes
}

impl family::Families {
    pub(in crate::life) fn forget_panda(&mut self, id: u64) {
        self.pandas.remove(&id);
        self.panda_meals.remove(&id);
    }

    fn genes(&self, parent: &Entity) -> [Gene; 2] {
        // A historical panda has only its coat. Never turn a previously
        // visible recessive trait into a hidden one on import.
        self.pandas
            .get(&parent.id)
            .copied()
            .filter(|&g| express(g) as u8 == parent.form.coat())
            .unwrap_or_else(|| {
                [ALL.get(parent.form.coat() as usize)
                    .copied()
                    .unwrap_or(Normal); 2]
            })
    }

    pub(super) fn cub(&self, a: &Entity, b: &Entity, roll: u64) -> [Gene; 2] {
        inherit(self.genes(a), self.genes(b), roll)
    }

    pub(super) fn newborn_panda(&mut self, e: &mut Entity, genes: [Gene; 2]) {
        debug_assert!(matches!(
            e.body,
            Body::Creature(Creature::Panda) | Body::Young(Creature::Panda)
        ));
        self.pandas.insert(e.id, genes);
        let coat = express(genes);
        e.paint(coat as u8);
        if coat == Weak {
            e.health = 10;
        }
    }

    pub(super) fn wild_panda(&mut self, e: &mut Entity, roll: u64) {
        self.newborn_panda(e, [draw(roll), draw(roll >> 4)]);
    }
}

impl crate::life::Actor {
    pub(in crate::life) fn weak_panda(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Panda) | Body::Young(Creature::Panda)
        ) && self.form.coat() == Weak as u8
    }

    pub(super) fn panda_speed(&self) -> f32 {
        if self.form.coat() == Lazy as u8 {
            7. / 15.
        } else {
            1.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panda_appearance_health_and_hidden_genes_survive_saves() {
        let mut counts = [0; 7];
        for i in 0..16 {
            counts[draw(i) as usize] += 1;
        }
        assert_eq!(counts, [5, 1, 1, 1, 2, 5, 1]);
        let mut life = Life::default();
        for main in ALL {
            for hidden in ALL {
                life.entity([0.; 3], Body::Creature(Creature::Panda), 20);
                life.families
                    .newborn_panda(life.entities.last_mut().unwrap(), [main, hidden]);
            }
        }
        let saved = serde_json::to_vec(&life).unwrap();
        let mut life: Life = serde_json::from_slice(&saved).unwrap();
        for (i, e) in life.entities.iter().enumerate() {
            let (main, hidden) = (ALL[i / 7], ALL[i % 7]);
            assert_eq!(life.families.genes(e), [main, hidden]);
            let visible = match main {
                Brown | Weak if hidden != main => Normal,
                other => other,
            };
            assert_eq!(e.form.coat(), visible as u8);
            assert_eq!(e.panda_speed(), if visible == Lazy { 7. / 15. } else { 1. });
            let cap = crate::life::splash::vitality_cap(
                e,
                Creature::Panda,
                &Default::default(),
                &Default::default(),
            );
            assert_eq!(cap, if visible == Weak { 10 } else { 20 });
            assert_eq!(e.health, cap);
            life.families.pandas.remove(&e.id);
            assert_eq!(life.families.genes(e), [visible; 2]);
        }
        let mut invalid = serde_json::from_slice::<serde_json::Value>(&saved).unwrap();
        invalid["families"]["pandas"][life.entities[0].id.to_string()][0] = "Alien".into();
        assert!(serde_json::from_value::<Life>(invalid).is_err());
        let old: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert!(old.families.pandas.is_empty());
        assert_eq!(old.families.genes(&old.entities[32]), [Brown; 2]);
    }

    #[test]
    fn panda_inheritance_selects_either_gene_from_each_parent_and_mutates_independently() {
        let a = [Aggressive, Brown];
        let b = [Lazy, Weak];
        for selection in 0..8 {
            let left = if selection & 1 == 0 {
                Aggressive
            } else {
                Brown
            };
            let right = if selection & 2 == 0 { Lazy } else { Weak };
            let original = if selection < 4 {
                [left, right]
            } else {
                [right, left]
            };
            for x in 0..32 {
                for y in 0..32 {
                    let roll = selection | x << 3 | 13 << 8 | y << 12 | 14 << 17;
                    let [first, second] = inherit(a, b, roll);
                    assert_eq!(first, if x == 0 { Worried } else { original[0] });
                    assert_eq!(second, if y == 0 { Playful } else { original[1] });
                }
            }
        }
    }
}
