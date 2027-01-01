//! A stack can be legal in storage but impossible to wear. Check the
//! physical slot limits on restore as well as before writing a checkpoint.
use super::{Gear, Stack};
use serde::{Deserialize, Deserializer, de::Error};

fn valid_armor(armor: &[Option<Stack>; 4]) -> bool {
    armor.iter().enumerate().all(|(index, slot)| {
        slot.is_none_or(|piece| {
            piece.count == 1
                && piece.valid_for_transfer()
                && piece.armor_slot() == Some(index as u8)
        })
    })
}

pub(super) fn read_armor<'de, D: Deserializer<'de>>(de: D) -> Result<[Option<Stack>; 4], D::Error> {
    let armor = <[Option<Stack>; 4]>::deserialize(de)?;
    if !valid_armor(&armor) {
        return Err(D::Error::custom("invalid armor slot"));
    }
    Ok(armor)
}

pub(super) fn read_offhand<'de, D: Deserializer<'de>>(de: D) -> Result<Option<Stack>, D::Error> {
    let stack = Option::<Stack>::deserialize(de)?;
    if stack.is_some_and(|s| !s.valid_for_transfer()) {
        return Err(D::Error::custom("invalid offhand stack"));
    }
    Ok(stack)
}

impl Gear {
    pub(in crate::life) fn valid_equipment(&self) -> bool {
        valid_armor(&self.armor) && self.offhand.is_none_or(Stack::valid_for_transfer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ITEMS, Slot,
        life::{Aim, Command, Explorer, Life, Station},
        travel::Dimension,
    };
    use rustcraft_voxel::World;
    use serde_json::{from_value, json, to_value};

    fn saveable(life: &Life, actor: &Explorer) -> bool {
        Life::check_custody(
            [(Dimension::Overworld, life)].into_iter(),
            [actor].into_iter(),
        )
        .is_ok()
    }

    #[test]
    fn every_wearable_moves_through_the_offhand_and_reloads_in_its_own_slot() {
        let mut life = Life::default();
        let mut world = World::new(77);
        let aim = Aim {
            feet: [7.5, 112., 4.5],
            direction: [0., 0., 1.],
            slot: 2,
            hit: None,
            can_place: true,
        };
        for mut item in ITEMS.iter().map(|def| def.fresh()) {
            let Some(slot) = item.armor_slot() else {
                continue;
            };
            let mut actor = Explorer {
                station: Station::Pack,
                ..Default::default()
            };
            if item.durability().is_some() {
                let mut marks = item.spells();
                marks.add(34, 3);
                item.enchant(marks);
                item.record_work(2);
                item.set_damage(12);
            }
            if item.trimmable() {
                item = item
                    .with_trim(crate::trim::TEMPLATES[1], Stack::one(265))
                    .unwrap();
            }
            if matches!(item.id, 298..=301) {
                item = item.with_armor_tint([11, 23, 61]).unwrap();
            }
            assert!(item.valid(), "{item:?}");
            let armor = Slot::Armor(slot);
            actor.gear.offhand = Some(item);
            life.act(
                &mut world,
                &mut actor,
                aim,
                false,
                Some(Command::MoveStack(Slot::Offhand, armor)),
            );
            assert_eq!(actor.gear.offhand, None, "{item:?}");
            assert_eq!(actor.gear.armor[usize::from(slot)], Some(item));
            assert!(saveable(&life, &actor));
            actor.gear = from_value(to_value(&actor.gear).unwrap()).unwrap();
            life.act(
                &mut world,
                &mut actor,
                aim,
                false,
                Some(Command::MoveStack(armor, Slot::Offhand)),
            );
            assert_eq!(actor.gear.armor, [None; 4]);
            assert_eq!(actor.gear.offhand, Some(item));
            assert!(actor.offhand_view().unwrap().valid());
            assert!(saveable(&life, &actor));
        }
    }

    #[test]
    fn valid_bag_stacks_cannot_bypass_equipment_rules_on_checkpoint_or_restore() {
        let life = Life::default();
        let mut actor = Explorer::default();
        for (slot, item) in [
            (0, Stack::one(301)),
            (0, Stack::checked(4256, 0, 2).unwrap()),
            (0, Stack::checked(4320, 0, 2).unwrap()),
            (1, Stack::one(386)),
            (2, Stack::one(842)),
            (3, Stack::one(700)),
        ] {
            assert!(item.valid());
            actor.gear.armor[slot] = Some(item);
            assert!(!saveable(&life, &actor));
            assert!(from_value::<Gear>(to_value(&actor.gear).unwrap()).is_err());
            actor.gear.offhand = actor.gear.armor[slot].take();
            assert!(saveable(&life, &actor));
            let restored: Gear = from_value(to_value(&actor.gear).unwrap()).unwrap();
            assert_eq!(restored.offhand, Some(item));
        }
        let old = Stack {
            meta: 65_535,
            ..Stack::one(373)
        };
        assert!(old.opaque_legacy_bottle());
        actor.gear.offhand = Some(old);
        assert!(!saveable(&life, &actor));
        assert!(from_value::<Gear>(to_value(&actor.gear).unwrap()).is_err());
        actor.pack.items.bag[0] = actor.gear.offhand.take();
        assert!(saveable(&life, &actor));
        let restored: Explorer = from_value(to_value(&actor).unwrap()).unwrap();
        assert_eq!(restored.pack.items.bag[0], Some(old));
    }

    #[test]
    fn older_missing_slots_and_inclusive_helmet_wear_still_load() {
        let mut saved = to_value(Gear::default()).unwrap();
        let old = saved.as_object_mut().unwrap();
        old.remove("armor");
        old.remove("offhand");
        let empty: Gear = from_value(saved.clone()).unwrap();
        assert_eq!(empty.armor, [None; 4]);
        assert_eq!(empty.offhand, None);
        let wear = crate::item(298).unwrap().wear;
        saved["armor"] = json!([{"id":298,"count":1,"meta":wear}, null, null, null]);
        let restored: Gear = from_value(saved).unwrap();
        assert_eq!(restored.armor[0].unwrap().damage(), wear - 1);
        assert!(restored.valid_equipment());
    }
}
