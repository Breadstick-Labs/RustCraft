//! Everything needed to build a shared model is part of its cache key.
use super::{Vertex, animals, folk, wild};
use rustcraft_survival::life::{Body, Creature, Entity, Point};

/// Creature shape and base colors are shared across positions, light levels,
/// and damage flashes. Vehicles and projectiles have per-instance orientations.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureModel {
    Adult(Creature, u8),
    Young(Creature, u8),
    SaddledPig,
    ChargedCreeper,
}

impl CreatureModel {
    pub fn of(entity: &Entity) -> Option<Self> {
        let fleece = |kind| match kind {
            Creature::Sheep => entity.fleece & 31,
            Creature::Villager => entity.villager().expect("villager body").code(),
            _ => 0,
        };
        Some(match entity.body {
            Body::Creature(kind) => Self::Adult(kind, fleece(kind)),
            Body::Young(kind) => Self::Young(kind, fleece(kind)),
            Body::SaddledPig => Self::SaddledPig,
            Body::ChargedCreeper => Self::ChargedCreeper,
            _ => return None,
        })
    }

    #[cfg(test)]
    pub fn append(self, vertices: &mut Vec<Vertex>, at: Point) {
        self.append_with_style(vertices, at, false);
    }

    pub fn append_with_style(self, vertices: &mut Vec<Vertex>, at: Point, ornate: bool) {
        use Creature::*;
        let (kind, fleece, young) = match self {
            Self::Adult(kind, fleece) => (kind, fleece, false),
            Self::Young(kind, fleece) => (kind, fleece, true),
            Self::ChargedCreeper => (Creeper, 0, false),
            Self::SaddledPig => return animals::saddled_pig(vertices, at, ornate),
        };
        let start = vertices.len();
        match kind {
            Chicken | Cow | Mooshroom | Pig | Sheep | Wolf => {
                animals::draw(vertices, at, kind, fleece, young, ornate);
            }
            Enderman | Pigman | Skeleton | SnowGolem | Villager | Zombie => {
                folk::draw(vertices, at, kind, ornate, fleece, young);
            }
            Blaze | CaveSpider | Creeper | Ghast | MagmaCube | Silverfish | Slime | Spider
            | Squid => {
                wild::draw(vertices, at, kind, self == Self::ChargedCreeper, ornate);
            }
        }
        if young {
            // Keep the feet at their anchor, including on the smaller
            // split bodies. Scale after applying the calf/chick markings.
            let scale = match kind {
                Slime | MagmaCube | Villager => 0.5,
                _ => 0.58,
            };
            for vertex in &mut vertices[start..] {
                for (value, origin) in vertex.pos.iter_mut().zip(at) {
                    *value = origin + (*value - origin) * scale;
                }
            }
        }
    }
}
