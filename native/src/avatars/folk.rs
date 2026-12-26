//! Two-legged characters and the snow porter. Draw at the origin,
//! facing -Z, then anchor the feet. Storybook uses 32 units per block
//! and Classic uses the same pixel grid as the player, except the watcher
//! and trial variants.
mod archer;
mod cargo;
mod classic;
mod combat;
pub(super) use combat::{grip, guard, shell};
mod equipment;
pub(super) use equipment::equipment;
mod foundry;
mod lantern;
mod patterns;
mod trials;
mod village;

use super::{
    Vertex, cuboid,
    paint::{self, Face},
};
use glam::{EulerRot, Quat, Vec3};
pub(super) use patterns::CLOTH;
use patterns::Design;
use rustcraft_survival::life::{Creature, Point};

type Grid = [i16; 3];

// Joint numbers and pivots mirror the creature vertex shader. The two
// members in each pair swing in opposite directions. A reaching arm uses
// the shoulder pivot with a smaller arc so the hands stay in front.
const HIP: u32 = 2;
const HIGH_HIP: u32 = 4;
const SHOULDER: u32 = 6;
const HIGH_SHOULDER: u32 = 8;
const REACH: u32 = 10;
const SNOW_BODY: u32 = 175;
const SNOW_HEAD: u32 = 176;
const SNOW_EYES: u32 = 177;
const SNOW_BRANCH: u32 = 178;
const SNOW_MITTEN: u32 = 179;

pub(super) fn draw(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,
    ornate: bool,
    appearance: u8,
    young: bool,
    helmeted: bool,
) {
    let start = vertices.len();
    let mut model = Model { vertices, seam: 0. };
    let infected = kind == Creature::Zombie && appearance != 0;
    let trial = matches!(
        kind,
        Creature::Husk
            | Creature::Stray
            | Creature::Bogged
            | Creature::Frostbite
            | Creature::Drowned
            | Creature::WitherSkeleton
            | Creature::Parched
    );
    let scale = if trial
        || infected
        || ornate
        || matches!(
            kind,
            Creature::Enderman | Creature::Villager | Creature::Skeleton
        ) {
        1. / 32.
    } else {
        1.8 / 32.
    };
    if trial {
        trials::draw(&mut model, kind, ornate, appearance & 2 != 0);
    } else if kind == Creature::Villager || infected {
        village::resident(&mut model, appearance, young, ornate, infected, helmeted);
    } else if !ornate {
        classic::draw(&mut model, kind, appearance);
    } else {
        match kind {
            Creature::Zombie => foundry::miner(&mut model),
            Creature::Pigman => foundry::boar(&mut model),
            Creature::Skeleton => foundry::scout(&mut model),
            Creature::Enderman => lantern::watcher(&mut model),
            Creature::SnowGolem => lantern::porter(&mut model, appearance == 1),
            _ => unreachable!("unexpected biped {kind:?}"),
        }
    }
    if matches!(
        kind,
        Creature::Skeleton
            | Creature::Stray
            | Creature::Bogged
            | Creature::Parched
            | Creature::WitherSkeleton
    ) {
        // Lengthen the shins to put the eye sockets near the gaze
        // origin. The soles stay planted and the hips meet the pelvis.
        for v in &mut model.vertices[start..] {
            if matches!(v.tile & 255, HIP | 3) {
                v.tile = (v.tile & !255) | (78 + (v.tile & 1));
                v.pos[1] *= 1.2;
            } else {
                v.pos[1] += 4.;
            }
        }
        let bow = kind != Creature::WitherSkeleton && appearance & 1 == 0;
        archer::equip(&mut model, kind, ornate, bow);
        if !bow {
            combat::swordsman(&mut model, start, kind == Creature::WitherSkeleton);
        }
    } else if matches!(
        kind,
        Creature::Zombie
            | Creature::Husk
            | Creature::Frostbite
            | Creature::Drowned
            | Creature::Pigman
    ) {
        combat::reaching(
            &mut model.vertices[start..],
            scale,
            infected,
            kind == Creature::Pigman,
        );
    }
    if let Some(block) = kind.held_block(appearance) {
        cargo::carry(&mut model, start, block);
    }
    for v in &mut vertices[start..] {
        v.pos = (Vec3::from(at) + Vec3::from(v.pos) * scale).to_array();
        if infected {
            v.pos[1] = v.pos[1].max(at[1]);
        }
    }
    if young && kind == Creature::Pigman && appearance & 4 != 0 {
        combat::ingot(vertices, at, appearance & 8 != 0, ornate);
    }
}

/// Robed casters use the same hand solver as bow-wielding skeletons.
/// Keep the bow in the off hand during spells, including the mirror images.
pub(super) fn sleeves(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,
    ornate: bool,
    armed: bool,
) {
    let start = vertices.len();
    let mut model = Model { vertices, seam: 0. };
    archer::equip(
        &mut model,
        kind,
        ornate,
        armed && kind == Creature::Illusioner,
    );
    for v in &mut vertices[start..] {
        v.pos = (Vec3::from(at) + Vec3::from(v.pos) / 32.).to_array();
    }
}

struct Model<'a> {
    vertices: &'a mut Vec<Vertex>,
    seam: f32,
}

impl Model<'_> {
    fn part(&mut self, center: Grid, size: Grid, color: u32) -> &mut Self {
        let [_, r, g, b] = color.to_be_bytes();
        // Give overlapping cloth layers a small, stable separation in
        // model space. Independent worn pieces start above the tunic.
        let seam = self.seam;
        if seam > 0. {
            self.seam += 0.003;
        }
        cuboid(
            self.vertices,
            [0.; 3],
            0.,
            center.map(f32::from),
            size.map(|d| f32::from(d) * 0.5 + seam),
            [r, g, b].map(|c| f32::from(c) / 255.),
        );
        self
    }

    /// Inlay is authored on the player grid. Keep the same line weight
    /// and joint when moving it to this rig's twice-finer grid.
    fn inlay(
        &mut self,
        style: rustcraft_survival::trim::Trim,
        center: Grid,
        half: Grid,
        finish: super::worn::Finish,
        tag: u32,
    ) {
        let start = self.mark();
        super::worn::inlay(
            self.vertices,
            style,
            center.map(|v| f32::from(v) * 0.5),
            half.map(|v| f32::from(v) * 0.5),
            finish,
        );
        for v in &mut self.vertices[start..] {
            v.pos = v.pos.map(|x| x * 2.);
        }
        self.joint(start, tag);
    }

    fn art(&mut self, face: Face, pattern: Design) -> &mut Self {
        paint::cloth(self.vertices, face, pattern as usize);
        self
    }

    fn glow(&mut self) -> &mut Self {
        let start = self.mark() - 36;
        self.joint(start, paint::GLOW);
        self
    }

    fn mark(&self) -> usize {
        self.vertices.len()
    }

    fn joint(&mut self, start: usize, tag: u32) {
        for v in &mut self.vertices[start..] {
            v.tile = if v.tile == u32::MAX {
                tag
            } else {
                (v.tile & !255) | tag
            };
        }
    }

    /// Pose a complete limb, including its painted details, at one pivot.
    fn pose(&mut self, start: usize, pivot: Grid, degrees: Grid) {
        let [x, y, z] = degrees.map(|n| f32::from(n).to_radians());
        let q = Quat::from_euler(EulerRot::YXZ, y, x, z);
        let p = Vec3::from(pivot.map(f32::from));
        for v in &mut self.vertices[start..] {
            v.pos = (p + q * (Vec3::from(v.pos) - p)).to_array();
        }
    }
}

fn boot(m: &mut Model<'_>, x: i16, leather: u32) {
    use Face::*;
    m.part([x, 2, -1], [7, 4, 10], leather)
        .art(Front, Design::Boot);
    m.part([x, 1, -1], [8, 2, 11], 0x352933);
    m.part([x, 5, 0], [7, 4, 8], leather)
        .art(Front, Design::Laces);
}
