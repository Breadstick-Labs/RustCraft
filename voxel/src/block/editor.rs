//! Explicit property transitions for the operator's debug stick. Each edit
//! changes one property and keeps the material and unrelated attributes.
//! Never step through raw registry numbers or synthesize a container payload.
use super::Block;

/// One independently editable field. An absent next pose means the selected
/// transition would leave the block without a valid shape, e.g. a bare vine.
#[derive(Debug)]
pub struct PropertyEdit {
    pub key: &'static str,
    pub value: String,
    pub next: Option<Block>,
}

const FACING: [&str; 4] = ["north", "east", "south", "west"];
const AXES: [&str; 3] = ["x", "y", "z"];
const HALF: [&str; 2] = ["bottom", "top"];

struct Properties {
    reverse: bool,
    wet: bool,
    edits: Vec<PropertyEdit>,
}

impl Properties {
    fn add(&mut self, key: &'static str, value: String, next: Option<Block>) {
        self.edits.push(PropertyEdit { key, value, next });
    }

    fn step(&self, n: u8, first: u8, count: u8) -> u8 {
        first + (n - first + if self.reverse { count - 1 } else { 1 }) % count
    }

    fn turn(&self, d: u8) -> u8 {
        self.step(d, 0, 4)
    }
}

impl Block {
    /// Some world states encode a selector as an item variant. A statue's
    /// pose and a slab's thickness must not reset the selected property.
    pub fn debug_material(self) -> (u16, u8) {
        let item = if self.is_lit_redstone_ore() {
            self.mining_state()
        } else {
            self.slab().map_or(self, |s| s.lower)
        };
        let variant = if item.copper_statue().is_some() || item.light_level().is_some() {
            0
        } else {
            item.variant()
        };
        (item.launch_id(), variant)
    }

    /// Stable alphabetical selection order. Handlers preserve wetness and
    /// carried data. Multi-cell forms and world-owned payloads stay untouched.
    pub fn property_edits(self, reverse: bool) -> Vec<PropertyEdit> {
        let mut fields = Properties {
            reverse,
            wet: self.is_waterlogged(),
            edits: Vec::new(),
        };
        for collect in [
            Self::shape_fields,
            Self::cluster_fields,
            Self::growth_fields,
            Self::device_fields,
            Self::plant_fields,
            Self::fixture_fields,
        ] {
            collect(self, &mut fields);
            if !fields.edits.is_empty() {
                break;
            }
        }
        fields.edits.sort_unstable_by_key(|edit| edit.key);
        fields.edits
    }

    fn shape_fields(self, fields: &mut Properties) {
        let id = self.launch_id();
        let wet = fields.wet;
        if let Some(stair) = self.stair() {
            let side = stair.facing;
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(stair.block(fields.turn(side), stair.upper, stair.wet)),
            );
            fields.add(
                "half",
                HALF[usize::from(stair.upper)].into(),
                Some(stair.block(side, !stair.upper, stair.wet)),
            );
        } else if let Some(slab) = self.slab() {
            let ty = if self.is_double_slab() {
                2
            } else {
                u8::from(self.is_upper_slab())
            };
            let next = fields.step(ty, 0, if wet { 2 } else { 3 });
            fields.add(
                "type",
                ["bottom", "top", "double"][ty as usize].into(),
                Some([slab.lower, slab.upper, slab.double][next as usize].with_waterlogged(wet)),
            );
        } else if let Some(axis) = self
            .timber_axis()
            .or_else(|| self.stone_pillar().map(|(_, a)| a))
            .or_else(|| self.chain_axis())
            .or_else(|| self.root_axis())
        {
            let new_axis = usize::from(fields.step(axis as u8, 0, 3));
            let offset = std::array::from_fn(|i| i32::from(i == new_axis));
            let next = self.attached(offset).map(|b| b.with_waterlogged(wet));
            fields.add("axis", AXES[axis].into(), next);
        } else if self.is_leaves() {
            let persistent = !self.natural_leaves();
            let natural = Self::from_item(id, u64::from(self.variant()))
                .map(|leaf| leaf.with_waterlogged(wet));
            fields.add(
                "persistent",
                persistent.to_string(),
                if persistent {
                    natural
                } else {
                    Some(self.placed())
                },
            );
        } else if let Some(n) = self.snow_layers() {
            fields.add(
                "layers",
                n.to_string(),
                Self::snow_layer(fields.step(n, 1, 8)),
            );
        }
    }

    fn cluster_fields(self, fields: &mut Properties) {
        let id = self.launch_id();
        let wet = fields.wet;
        let pores = self.mushroom_pores();
        if id == 106 || self.resin_faces() != 0 || self.lichen_faces().is_some() || pores.is_some()
        {
            let mask = pores
                .or_else(|| self.lichen_faces())
                .unwrap_or_else(|| self.resin_faces() | self.vine_faces());
            let supports = if id == 4278 {
                Self::LICHEN_FACES
            } else {
                Self::FACE_OFFSETS
            };
            for (i, d) in supports.into_iter().enumerate() {
                if id == 106 && d[1] < 0 {
                    continue;
                }
                let side = match d {
                    [-1, 0, 0] => "west",
                    [1, 0, 0] => "east",
                    [0, -1, 0] => "down",
                    [0, 1, 0] => "up",
                    [0, 0, -1] => "north",
                    _ => "south",
                };
                let toggled = mask ^ (1 << i);
                let next = match id {
                    106 => Self::vine(toggled),
                    99 | 100 | 4303 => Some(self.with_mushroom_pores(toggled)),
                    _ if toggled == 0 => None,
                    4278 => Some(Self::lichen(toggled, wet)),
                    _ => Some(Self::resin_clump(toggled, wet)),
                };
                let present = mask & (1 << i) != 0;
                // Caps and stems store exposed pores. A true property denotes skin.
                fields.add(side, (present != pores.is_some()).to_string(), next);
            }
        } else if self.moss_fringe_mask() != 0 {
            // Lower carpet edges follow their neighbors automatically. Only
            // the upper fringe owns a saved choice of sides.
            let mask = self.moss_fringe_mask();
            for (i, side) in ["west", "east", "north", "south"].into_iter().enumerate() {
                let edge = if mask & (1 << i) == 0 { "none" } else { "low" };
                fields.add(side, edge.into(), Self::moss_fringe(mask ^ (1 << i)));
            }
        } else if let Some((n, lit)) = self.candle() {
            fields.add(
                "candles",
                n.to_string(),
                self.with_candles(fields.step(n, 1, 4), lit, wet),
            );
            if !wet {
                fields.add("lit", lit.to_string(), self.with_candles(n, !lit, false));
            }
        } else if let Some((candle, lit)) = self.cake_candle() {
            fields.add("lit", lit.to_string(), Self::candle_cake(candle, !lit));
        } else if let Some(slices) = self.cake_slices() {
            let bites = 7 - slices;
            fields.add(
                "bites",
                bites.to_string(),
                Some(Self::cake(7 - fields.step(bites, 0, 7))),
            );
        } else if let Some(n) = self.light_level() {
            fields.add(
                "level",
                n.to_string(),
                Some(Self::light(fields.step(n, 0, 16), wet)),
            );
        } else if let Some(n) = self.compost_level() {
            fields.add(
                "level",
                n.to_string(),
                Some(Self::composter(fields.step(n, 0, 9))),
            );
        }
    }

    fn growth_fields(self, fields: &mut Properties) {
        let wet = fields.wet;
        if let Some(n) = self.sniffer_hatch() {
            fields.add(
                "hatch",
                n.to_string(),
                Some(Self::sniffer_egg(fields.step(n, 0, 3))),
            );
        } else if let Some((side, n, _)) = self.dried_ghast_state() {
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(Self::dried_ghast(fields.turn(side), n, wet)),
            );
            fields.add(
                "hydration",
                n.to_string(),
                Some(Self::dried_ghast(side, fields.step(n, 0, 4), wet)),
            );
        } else if let Some((count, stage)) = self.turtle_eggs() {
            fields.add(
                "eggs",
                count.to_string(),
                Some(Self::turtle_egg(fields.step(count, 1, 4), stage)),
            );
            fields.add(
                "hatch",
                stage.to_string(),
                Some(Self::turtle_egg(count, fields.step(stage, 0, 3))),
            );
        } else if let Some((thick, leaves, stopped)) = self.stalk() {
            fields.add(
                "age",
                u8::from(thick).to_string(),
                Some(Self::bamboo(!thick, leaves, stopped)),
            );
            fields.add(
                "leaves",
                ["none", "small", "large"][leaves as usize].into(),
                Some(Self::bamboo(thick, fields.step(leaves, 0, 3), stopped)),
            );
            fields.add(
                "stage",
                u8::from(stopped).to_string(),
                Some(Self::bamboo(thick, leaves, !stopped)),
            );
        } else if let Some((side, large)) = self.shelf() {
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(Self::shelf_mushroom(fields.turn(side), large)),
            );
            fields.add(
                "large",
                large.to_string(),
                Some(Self::shelf_mushroom(side, !large)),
            );
        } else if let Some(n) = self.pickle_count() {
            fields.add(
                "pickles",
                n.to_string(),
                Some(Self::sea_pickle(fields.step(n, 1, 4), wet)),
            );
        }
    }

    fn device_fields(self, fields: &mut Properties) {
        let wet = fields.wet;
        if let Some(age) = self.fire_age() {
            fields.add("age", age.to_string(), Self::fire(fields.step(age, 0, 16)));
        } else if self.is_tnt() {
            let unstable = self == Self::UnstableTnt;
            fields.add(
                "unstable",
                unstable.to_string(),
                Some(if unstable {
                    Self::Tnt
                } else {
                    Self::UnstableTnt
                }),
            );
        } else if let Some(side) = self.control_turn() {
            // Legacy switches only know their anchor through a machine node.
            // Leave those untouched instead of inventing a horizontal turn.
            let mount = self.button_pose() / 4;
            let powered = self.control_powered();
            let next_mount = usize::from(fields.step(mount as u8, 0, 3));
            let next_turn = usize::from(fields.turn(side as u8));
            fields.add(
                "face",
                ["floor", "wall", "ceiling"][mount].into(),
                Some(self.button_at(4 * next_mount + side, powered)),
            );
            fields.add(
                "facing",
                FACING[side].into(),
                Some(self.button_at(4 * mount + next_turn, powered)),
            );
            fields.add(
                "powered",
                powered.to_string(),
                Some(self.button_power(!powered)),
            );
        } else if let Some((side, mount, powered)) = self.bell_state() {
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(Self::bell(fields.turn(side), mount, powered)),
            );
        } else if self.is_furnace() {
            let side = self.rotation();
            fields.add(
                "facing",
                FACING[side].into(),
                Some(self.turn_to((usize::from(fields.turn(side as u8)) + 2) % 4)),
            );
        } else if let Some(n) = self.honey() {
            let side = self.hive_face().unwrap();
            let side = super::rod::FACING[2..]
                .iter()
                .position(|&d| d == side)
                .unwrap();
            fields.add(
                "facing",
                FACING[side].into(),
                Some(self.rotate_home(fields.turn(side as u8))),
            );
            fields.add(
                "honey_level",
                n.to_string(),
                self.with_honey(fields.step(n, 0, 6)),
            );
        } else if let Some(n) = self.anchor_charges() {
            fields.add(
                "charges",
                n.to_string(),
                Self::respawn_anchor(fields.step(n, 0, 5)),
            );
        } else if let Some(bulb) = self.copper_bulb() {
            let mut switched = bulb;
            switched.lit = !switched.lit;
            fields.add("lit", bulb.lit.to_string(), switched.block());
        } else if self.is_campfire() {
            let side = self.campfire_turn();
            let lit = self.campfire_lit();
            let signal = self.campfire_signal();
            fields.add(
                "facing",
                FACING[side].into(),
                Some(self.campfire_pose(usize::from(fields.turn(side as u8)), lit, signal, wet)),
            );
            if !wet {
                fields.add("lit", lit.to_string(), Some(self.with_campfire_lit(!lit)));
            }
            fields.add(
                "signal_fire",
                signal.to_string(),
                Some(self.campfire_pose(side, lit, !signal, wet)),
            );
        } else if let Some(head) = self.head() {
            let side = head.rotation;
            if head.wall {
                fields.add(
                    "facing",
                    FACING[(usize::from(side / 4) + 2) % 4].into(),
                    self.head_pose(4 * fields.turn(side / 4), true, head.powered),
                );
            } else {
                fields.add(
                    "rotation",
                    side.to_string(),
                    self.head_pose(fields.step(side, 0, 16), false, head.powered),
                );
            }
        } else if let Some(statue) = self.copper_statue() {
            let mut rotated = statue;
            rotated.turn = fields.turn(statue.turn);
            let mut posed = statue;
            posed.pose = fields.step(statue.pose, 0, 4);
            fields.add(
                "facing",
                FACING[statue.turn as usize].into(),
                rotated.block(),
            );
            fields.add(
                "pose",
                ["standing", "sitting", "running", "star"][statue.pose as usize].into(),
                posed.block(),
            );
        }
    }

    fn plant_fields(self, fields: &mut Properties) {
        let id = self.launch_id();
        let wet = fields.wet;
        if let Some(n) = self.flower_count().or_else(|| self.litter_count()) {
            let side = self.plant_turn().unwrap();
            let patch = |facing, count| {
                if id == 198 {
                    Self::litter(facing, count)
                } else {
                    self.flower_patch(facing, count)
                }
            };
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(patch(fields.turn(side), n)),
            );
            fields.add(
                if id == 198 {
                    "segment_amount"
                } else {
                    "flower_amount"
                },
                n.to_string(),
                Some(patch(side, fields.step(n, 1, 4))),
            );
        } else if let Some(tilt) = self.tilt() {
            let side = self.plant_turn().unwrap();
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(Self::big_leaf(fields.turn(side), tilt, wet)),
            );
        } else if let Some(n) = self.cocoa_age() {
            let side = self.plant_turn().unwrap();
            fields.add(
                "age",
                n.to_string(),
                Some(Self::cocoa(side, fields.step(n, 0, 3))),
            );
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(Self::cocoa(fields.turn(side), n)),
            );
        } else if id == 199 {
            if let Some(n) = self.cave_age() {
                fields.add(
                    "age",
                    n.to_string(),
                    Some(Self::cave_vine(Some(fields.step(n, 0, 26)), self.berries())),
                );
            }
            fields.add(
                "berries",
                self.berries().to_string(),
                Some(Self::cave_vine(self.cave_age(), !self.berries())),
            );
        } else if let Some(n) = self.sweet_berry_age() {
            fields.add(
                "age",
                n.to_string(),
                Some(Self::sweet_berry_bush(fields.step(n, 0, 4))),
            );
        } else if let Some(n) = self.chorus_age() {
            fields.add(
                "age",
                n.to_string(),
                Some(Self::chorus_flower(fields.step(n, 0, 6))),
            );
        } else if matches!(id, 104 | 105) {
            let n = self.young_stem_age().unwrap_or(7);
            fields.add(
                "age",
                n.to_string(),
                Some(self.stem_at(fields.step(n, 0, 8))),
            );
        } else if let Some(n) = self.crop_age() {
            let next = match id {
                59 => Self::wheat(fields.step(n, 0, 8)),
                180 => Self::carrots(fields.step(n, 0, 8)),
                4255 => Self::potatoes(fields.step(n, 0, 8)),
                4367 => Self::beetroots(fields.step(n, 0, 4)),
                4371 => {
                    if n == 0 {
                        Self::TorchflowerCrop1
                    } else {
                        Self::TorchflowerCrop
                    }
                }
                _ => return,
            };
            fields.add("age", n.to_string(), Some(next));
        }
    }

    fn fixture_fields(self, fields: &mut Properties) {
        let id = self.launch_id();
        let wet = fields.wet;
        if let Some(side) = self.glaze_turn() {
            let i = 16 * usize::from(fields.turn(side)) + usize::from(self.variant());
            fields.add(
                "facing",
                FACING[side as usize].into(),
                Some(Self::palette(id)[i]),
            );
        } else if let Some((hanging, width)) = self.spike_profile() {
            fields.add(
                "thickness",
                ["tip", "tip_merge", "frustum", "middle", "base"][width as usize].into(),
                Some(self.spike_pose(hanging, fields.step(width, 0, 5), wet)),
            );
            fields.add(
                "vertical_direction",
                ["up", "down"][usize::from(hanging)].into(),
                Some(self.spike_pose(!hanging, width, wet)),
            );
        } else if let Some(normal) = self
            .end_rod_facing()
            .or_else(|| self.rod_facing())
            .or_else(|| self.amethyst_facing())
            .or_else(|| self.ice_crystal_facing())
        {
            let which = super::rod::FACING
                .iter()
                .position(|&d| d == normal)
                .unwrap();
            let next = super::rod::FACING[usize::from(fields.step(which as u8, 0, 6))];
            fields.add(
                "facing",
                ["up", "down", "north", "east", "south", "west"][which].into(),
                self.attached(next.map(|v| -v)),
            );
        } else if let Some(hanging) = self.lantern_hanging() {
            fields.add(
                "hanging",
                hanging.to_string(),
                Some(self.lantern_pose(!hanging, wet)),
            );
        } else if matches!(id, 96 | 229 | 4275) {
            let upper = self.is_upper_hatch();
            let side = self.rotation();
            let open = self.is_open_trapdoor();
            fields.add(
                "facing",
                FACING[side].into(),
                Some(self.mounted_hatch(usize::from(fields.turn(side as u8)), upper)),
            );
            fields.add(
                "half",
                HALF[usize::from(upper)].into(),
                Some(self.upper_hatch(!upper)),
            );
            let toggled = if id == 4275 {
                Self::iron_hatch(side, upper, !open, self.iron_hatch_powered(), wet)
            } else {
                self.door_state(upper, !open)
            };
            fields.add("open", open.to_string(), Some(toggled));
        } else if id == 107 {
            let side = self.rotation();
            let open = self.is_open_gate();
            fields.add(
                "facing",
                FACING[side].into(),
                Some(Self::gate(
                    self.gate_slot() / 8,
                    usize::from(fields.turn(side as u8)),
                    open,
                )),
            );
            fields.add(
                "open",
                open.to_string(),
                Some(self.door_state(false, !open)),
            );
        } else if matches!(id, 120 | 149 | 4256 | 4293) {
            let side = match id {
                120 => self.end_frame_turn(),
                149 => Some(self.stonecutter_turn() as u8),
                4256 => self.plant_turn(),
                _ => self.loom_turn(),
            };
            let next = side.map_or(if fields.reverse { 3 } else { 0 }, |d| fields.turn(d));
            fields.add(
                "facing",
                side.map_or("unmarked", |d| FACING[d as usize]).into(),
                Some(self.turn_to((usize::from(next) + 2) % 4)),
            );
        } else if self.is_lit_redstone_ore() || self.light_redstone_ore().is_some() {
            let lit = self.is_lit_redstone_ore();
            let next = if lit {
                Some(self.mining_state())
            } else {
                self.light_redstone_ore()
            };
            fields.add("lit", lit.to_string(), next);
        }
    }
}

#[test]
fn debug_stick_edits_keep_one_material_and_do_not_invent_a_fluid() {
    for &b in Block::ALL {
        let edits = b.property_edits(false);
        if b.control_turn().is_some() {
            assert!(
                edits
                    .iter()
                    .map(|e| e.key)
                    .eq(["face", "facing", "powered"])
            );
        } else if b.mushroom_pores().is_some() {
            assert_eq!(edits.len(), 6, "{b:?}");
        } else if b.moss_fringe_mask() != 0 {
            assert_eq!(edits.len(), 4, "{b:?}");
        }
        if edits.is_empty() {
            continue;
        }
        assert!(
            edits.len() <= 8 && edits.windows(2).all(|pair| pair[0].key < pair[1].key),
            "{b:?}"
        );
        for (i, edit) in edits.iter().enumerate() {
            let Some(next) = edit.next else {
                continue;
            };
            assert_ne!(next, b, "{b:?} {edit:?}");
            assert_eq!(b.debug_material(), next.debug_material(), "{b:?} {edit:?}");
            assert_eq!(b.is_waterlogged(), next.is_waterlogged(), "{b:?} {edit:?}");
            let reversed = next.property_edits(true);
            assert_eq!(reversed.len(), edits.len(), "{b:?} {edit:?}");
            for (j, old) in edits.iter().enumerate() {
                assert_eq!(reversed[j].key, old.key, "{b:?} {edit:?}");
                assert_eq!(reversed[j].value == old.value, i != j, "{b:?} {edit:?}");
            }
            // Legacy free-standing vines, neutral portal rims and original
            // hatch encodings may resolve to a concrete pose on first use.
            if b != Block::EndPortalFrame && b != Block::Vines && !matches!(b.launch_id(), 96 | 107)
            {
                assert_eq!(reversed[i].next, Some(b), "{b:?} {edit:?}");
            }
        }
    }
}
