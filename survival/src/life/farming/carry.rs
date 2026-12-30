use super::*;

/// The material carried by a sulfur cube. The actual stack stays
/// with Families and cannot be recreated by painting an entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Swallowed {
    Stone,
    Wood,
    Earth,
    Metal,
    Coral,
    Wool,
    PackedIce,
    Mushroom,
    Honeycomb,
    SoulSand,
    Tnt,
    Magma,
    BlueIce,
}

impl Swallowed {
    // Group full materials by their behavior. A slab, wall, derivative
    // fixture or loose pile of sand does not inherit the material's group.
    pub(crate) fn of(item: Stack) -> Option<Self> {
        use Swallowed::*;
        // Avoid recursively validating a forged bucket inside a bucket.
        if item.id == 523 || item.meta > 15 || !item.valid() {
            return None;
        }
        let block = Block::from_item(item.id, item.meta)?;
        if item.meta != u64::from(block.variant()) {
            return None;
        }
        Some(match item.id {
            5 | 17 | 151..=153 | 204 | 205 => Wood,
            2 | 3 | 82 | 155 | 156 | 182..=184 | 242 | 252 | 4096 | 4097 => Earth,
            14 | 15 | 41 | 42 | 218..=220 | 4100..=4103 | 4106 | 4107 | 4110 | 4163..=4170 => Metal,
            19 | 86 | 91 | 103 | 186 | 187 | 216 | 4098 | 4099 | 4217 | 4218 | 4222 | 4224
            | 4225 | 4228 | 4232 | 4256 => Coral,
            35 => Wool,
            80 | 4154 | 4155 | 4159 | 4171 => PackedIce,
            99 | 100 | 110 | 4303 => Mushroom,
            157 if matches!(
                block,
                Block::NetherWartBlock | Block::WarpedWartBlock | Block::Shroomlight
            ) =>
            {
                Mushroom
            }
            222 => Honeycomb,
            88 | 4231 => SoulSand,
            46 => Tnt,
            4230 => Magma,
            4172 => BlueIce,
            163 if block != Block::RedSand => Stone,
            1
            | 4
            | 16
            | 21
            | 22
            | 24
            | 45
            | 48
            | 49
            | 56
            | 57
            | 73
            | 87
            | 89
            | 98
            | 112
            | 121
            | 128..=136
            | 142..=144
            | 157
            | 159
            | 161
            | 162
            | 167
            | 168
            | 172
            | 174
            | 235
            | 243
            | 251
            | 4104
            | 4105
            | 4108
            | 4109
            | 4111..=4114
            | 4122..=4125
            | 4135..=4138
            | 4148
            | 4149
            | 4152
            | 4223
            | 4234
            | 4251
            | 4277
            | 4286 => Stone,
            _ => return None,
        })
    }
}

impl Swallowed {
    pub const ALL: [Self; 13] = {
        use Swallowed::*;
        [
            Stone, Wood, Earth, Metal, Coral, Wool, PackedIce, Mushroom, Honeycomb, SoulSand, Tnt,
            Magma, BlueIce,
        ]
    };
}

pub(in crate::life) const POPPY: Stack = Stack {
    id: 250,
    meta: 9,
    count: 1,
};

impl Life {
    pub(in crate::life) fn dispense_cube(&mut self, at: Cell, stack: Stack) -> bool {
        self.outlet_residents(at, |kind, young| kind == Creature::SulfurCube && !young)
            .into_iter()
            .any(|(i, _)| self.give_block(i, stack))
    }

    pub(in crate::life) fn prime_cube_outlet(&mut self, at: Cell) -> bool {
        self.outlet_residents(at, |kind, young| kind == Creature::SulfurCube && !young)
            .into_iter()
            .any(|(i, _)| self.families.prime_cube(self.entities[i].id, 120))
    }

    pub(in crate::life) fn carried(&self, e: &Actor) -> Option<Stack> {
        let item = *self.families.carried.get(&e.id)?;
        match e.body {
            Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
                if self.families.fox_chew.contains_key(&e.id)
                    && item.count == 1
                    && item.valid() =>
            {
                Some(item)
            }
            Body::Creature(Creature::Fox) if item.fox_treasure() => Some(item),
            Body::Creature(Creature::CopperGolem) if item == POPPY => Some(item),
            Body::Creature(Creature::SulfurCube)
                if item.count == 1 && Swallowed::of(item).is_some() =>
            {
                Some(item)
            }
            _ => None,
        }
    }

    pub(in crate::life) fn give_block(&mut self, index: usize, stack: Stack) -> bool {
        let e = &self.entities[index];
        if e.health == 0
            || !matches!(e.body, Body::Creature(Creature::SulfurCube))
            || self.families.primer.contains_key(&e.id)
        {
            return false;
        }
        let Some(group) = Swallowed::of(stack) else {
            return false;
        };
        let item = Stack { count: 1, ..stack };
        let old = self.carried(e);
        if old == Some(item) {
            return false;
        }
        let (id, at) = (e.id, e.at);
        self.families.equip_cube(id, item, group);
        self.wild_since.remove(&id);
        self.entities[index].form = Form::Sulfur(group);
        if let Some(old) = old {
            self.drop_stack(at, old);
        }
        true
    }
}
