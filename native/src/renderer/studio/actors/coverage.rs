//! Reconcile gameplay selectors and Studio recipes with actual baked
//! box addresses. Verification of rendered frames is reported separately.
use super::*;
use crate::avatars::{
    CreatureModel as Model,
    rig::{self, BoxKey, joints, uv},
};
use crate::renderer::actors::preview_model;
use rustcraft_survival::eggs;
use rustcraft_voxel::Block;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};

// Include every renderer cache key even when two bodies have identical art.
pub(super) fn variants() -> Vec<Actor> {
    let mut actors = Vec::new();
    for actor in Actor::all() {
        let Actor::Mob(Mob::Creature { kind, look, .. }) = actor else {
            actors.push(actor);
            continue;
        };
        for young in [false, true] {
            if young && (look.adult_only() || !young_form(kind)) {
                continue;
            }
            let mut add = |look| actors.push(Actor::Mob(Mob::Creature { kind, young, look }));
            if forms::applies(kind) {
                for coat in 0..kind.coats_at(young).len().max(1) as u8 {
                    if !young {
                        for i in 0..forms::carrying(kind).len() {
                            add(Appearance::choose(
                                kind,
                                young,
                                coat,
                                0,
                                Some(i as u8),
                                false,
                            ));
                        }
                    }
                    for bonded in [false, true] {
                        if bonded && !kind.bondable_at(young) {
                            continue;
                        }
                        let mut choice = Appearance::choose(kind, young, coat, 0, None, bonded);
                        if look.adult_only() {
                            choice.preset = look.preset;
                        }
                        add(choice);
                    }
                }
                continue;
            }
            match kind {
                Creature::Shulker => {
                    for dye in std::iter::once(None).chain((0..16).map(Some)) {
                        for face in 0..6 {
                            for open in [false, true] {
                                add(Appearance::single(Form::Shulker(ShulkerShell {
                                    face,
                                    open,
                                    dye,
                                })));
                            }
                        }
                    }
                }
                Creature::Sheep => {
                    for shorn in [false, true] {
                        add(Appearance {
                            form: Form::Wool { dye: 0, shorn },
                            preset: Preset::Rainbow,
                        });
                        for dye in 0..16 {
                            add(Appearance::single(Form::Wool { dye, shorn }));
                        }
                    }
                }
                Creature::Bee => {
                    for (angry, spent) in [(false, false), (true, false), (false, true)] {
                        for nectar in [false, true] {
                            add(Appearance::single(Form::Bee(form::Bee {
                                nectar,
                                angry,
                                spent,
                                foraging: false,
                            })));
                        }
                    }
                }
                Creature::Horse => {
                    for i in 0..35 {
                        let coat = rustcraft_survival::life::horses::Coat::from_code(i).unwrap();
                        add(Appearance::single(Form::Horse(coat)));
                    }
                }
                Creature::Villager | Creature::Zombie
                    if kind == Creature::Villager || actor.infected() =>
                {
                    for i in 1..=if young { 7 } else { 105 } {
                        let outfit = Outfit::from_code(i, young);
                        add(Appearance::single(if actor.infected() {
                            Form::Infected(outfit)
                        } else {
                            Form::Villager {
                                outfit,
                                exhausted: false,
                            }
                        }));
                    }
                }
                _ => add(look),
            }
        }
    }
    actors
}

pub(in crate::renderer::studio) fn report() -> Result<Value> {
    let game = Creature::ALL
        .iter()
        .map(|kind| kind.symbol())
        .collect::<BTreeSet<_>>();
    ensure!(game.len() == Creature::ALL.len(), "ambiguous game symbols");
    let mut expected = game.clone();
    expected.extend(["SaddledPig", "ChargedCreeper", "ZombieVillager", "Dragon"]);
    let mut studio = BTreeSet::new();
    let mut young = BTreeSet::new();
    for actor in Actor::all().filter(|a| a.is_mob()) {
        ensure!(studio.insert(actor.name()), "duplicate {}", actor.key());
        if let Actor::Mob(Mob::Creature { kind, look, .. }) = actor
            && young_form(kind)
            && !look.adult_only()
        {
            young.insert(actor.name());
        }
    }
    ensure!(
        expected == studio,
        "game/Studio roster mismatch: {:?}",
        expected.symmetric_difference(&studio).collect::<Vec<_>>()
    );
    let mut models = rig::roster::inventory();
    let mut live = BTreeMap::new();
    let mut young_views = BTreeSet::new();
    for actor in variants().into_iter().filter(|a| a.is_mob()) {
        let (life, encounter) = actor.at_origin(73, 0);
        let name = actor.name();
        if matches!(actor, Actor::Dragon) {
            ensure!(encounter.dragon.is_some(), "missing encounter dragon");
        } else {
            let view = life.entities.first().context("missing staged actor")?;
            ensure!(view.valid_pose(), "invalid public pose for {actor:?}");
            if matches!(view.body, Body::Young(_)) {
                young_views.insert(name);
            }
            let body = Model::of(view).context("missing live model")?;
            ensure!(body.skin() == name, "{} resolved to {}", name, body.skin());
            models.push(body);
        }
        *live.entry(name).or_insert(0u32) += 1;
    }
    ensure!(
        studio.iter().copied().eq(live.keys().copied()),
        "live selector inventory differs"
    );
    ensure!(
        young_views == young,
        "young views differ from Studio choices"
    );
    let mut eggs = Vec::new();
    for egg in eggs::all() {
        let model = preview_model(*egg);
        let expected = if egg.infected() {
            "ZombieVillager"
        } else {
            egg.kind.symbol()
        };
        ensure!(
            model.skin() == expected && matches!(model, Model::Young(..)) == egg.tadpole(),
            "wrong preview for egg {}",
            egg.meta
        );
        models.push(model);
        eggs.push(json!({"id":egg.meta,"skin":model.skin(),"young":egg.tadpole(),"command":eggs::command_only(egg.meta.into())}));
    }
    eggs.push(json!({"id":eggs::DRAGON,"skin":"Dragon","young":false,"command":eggs::command_only(eggs::DRAGON.into())}));
    let mut cages = BTreeMap::new();
    for &block in Block::ALL {
        if let Some(config) = eggs::configured(block) {
            let model = preview_model(config);
            let preset = config
                .preset
                .context("configured cage missing its terrain preset")?;
            cages.insert(format!("{preset:?}"), model.skin());
            models.push(model);
        }
    }
    let mut looks = BTreeMap::new();
    for look in Look::ALL {
        looks.insert(
            look.name().to_ascii_lowercase(),
            measure(&models, look, &studio)?,
        );
    }
    Ok(
        json!({"format":1,"game":game,"young":young,"live":live,"eggs":eggs,"cages":cages,"looks":looks}),
    )
}

// Check actual panel membership independently of the skin alpha. A
// transparent point may be an intentional cutout, but a sample in the
// gutter or a neighboring face is always wrong.
fn contains(uv::Rect([x, y, w, h]): uv::Rect, [u, v]: [u16; 2]) -> bool {
    (x..x + w).contains(&u) && (y..y + h).contains(&v)
}

// Read final endpoints after attachment UVs and per-face reflections.
// Rounding away the 1/16-texel guard recovers each integer panel edge.
fn directed_panels(gpu: &[rig::SkinVertex; 36], origin: [u16; 2]) -> [[u16; 4]; 6] {
    uv::Face::ALL.map(|face| {
        let corner = |edge| {
            let index = (0..6).find(|&i| face.corner(i) == [edge; 2]).unwrap();
            let texel = gpu[face as usize * 6 + index].uv;
            let [u, v] = texel.map(|n| ((u32::from(n) + 8) / 16) as u16);
            [u - origin[0], v - origin[1]]
        };
        let [a, b] = corner(0);
        let [c, d] = corner(1);
        [a, b, c, d]
    })
}

fn measure(models: &[Model], look: Look, studio: &BTreeSet<&str>) -> Result<Value> {
    let ornate = look == Look::Storybook;
    let catalog = textures::mob::catalog(ornate);
    let page = textures::mob::builtin(look);
    let mut unique = HashSet::new();
    let mut seen = BTreeMap::new();
    let mut directed = BTreeMap::new();
    let mut source = Vec::new();
    let mut vertex_count = 0u64;
    for &model in models {
        let (model, _) = model.batch(ornate);
        if !unique.insert(model) {
            continue;
        }
        source.clear();
        model.build(&mut source, [0.; 3], ornate);
        let vertices = rig::bake(model, ornate, &source);
        vertex_count += vertices.len() as u64;
        let mut rest = source.as_slice();
        let mut painted = vertices.as_slice();
        let name = model.skin();
        while let Some(first) = rest.first() {
            if first.projectile {
                rest = &rest[1..];
                painted = &painted[1..];
                continue;
            }
            let (part, tail) = rest.split_first_chunk::<36>().context("incomplete box")?;
            let (gpu, remaining) = painted
                .split_first_chunk::<36>()
                .context("incomplete UV box")?;
            rest = tail;
            painted = remaining;
            let key = BoxKey::of(part).bytes();
            let extent = uv::extent(part).map(|v| (v * 32000.).round() as u32);
            ensure!(!extent.contains(&0), "{name}: degenerate physical box");
            let slots = catalog.boxes(name);
            let slot = slots
                .binary_search_by(|s| s[..16].cmp(&key))
                .ok()
                .context("missing panel")?;
            let (origin, size) = uv::unpack(&slots[slot]);
            for (i, (vertex, ink)) in part.iter().zip(gpu).enumerate() {
                ensure!(
                    vertex.tile == ink.motion && vertex.pos == ink.pos,
                    "{name}: UV disturbed motion"
                );
                let point = ink.uv.map(|v| v / 16);
                let face = uv::Face::ALL[i / 6];
                ensure!(
                    ink.color[3] >> 3 == face as u8 && contains(uv::net(origin, size, face), point),
                    "{name}: wrong panel for {face:?} at {point:?}"
                );
                let [u, v] = point.map(u32::from);
                ensure!(
                    page.get_pixel_checked(u, v)
                        .is_some_and(|p| catalog.cutouts || p[3] != 0),
                    "{name}: bad UV {u},{v}"
                );
            }
            let panels = (first.imported.is_some() || part.iter().any(|point| point.mirror))
                .then(|| directed_panels(gpu, origin));
            if let Some(previous) = directed.insert((name, key), panels) {
                ensure!(panels == previous, "{name}: inconsistent panel orientation");
            }
            let samples = seen.entry((name, key)).or_insert((extent, BTreeSet::new()));
            samples.1.insert(part[0].tile);
        }
    }

    let (_, view) = Actor::Dragon.at_origin(73, 0);
    let mut dragon = Vec::new();
    crate::ending::mesh_with_style(&mut dragon, &view, 73, ornate);
    let mut preview = Vec::new();
    crate::ending::cage_dragon(&mut preview, Vec3::ZERO, 63, ornate);
    let mut rest = dragon.as_slice();
    for slot in catalog.boxes("Dragon") {
        let n = if slot[2] == 2 { 6 } else { 36 };
        let (points, tail) = rest.split_at_checked(n).context("missing dragon surface")?;
        rest = tail;
        let (origin, size) = uv::unpack(slot);
        for vertex in points {
            let [u, v, shade] = vertex.color;
            ensure!(
                shade < 0.
                    && uv::Face::ALL.into_iter().any(|face| {
                        (slot[2] != 2 || face == uv::Face::Front)
                            && contains(uv::net(origin, size, face), [u as u16, v as u16])
                    }),
                "dragon sampled outside a mapped face"
            );
        }
        let point = |i: usize| Vec3::from(points[i].pos);
        let span = |i, j| point(i).distance(point(j));
        let extent = match slot[2] {
            0 => [span(1, 6), span(0, 1), span(5, 0)],
            1 => {
                let width = (span(0, 1) + span(2, 5)) * 0.5;
                [
                    width,
                    point(0)
                        .midpoint(point(13))
                        .distance(point(5).midpoint(point(14))),
                    width,
                ]
            }
            _ => {
                let width = span(1, 2);
                let area = (point(1) - point(0)).cross(point(2) - point(0)).length();
                [width, area / width, 1. / 32.]
            }
        };
        ensure!(
            extent.iter().all(|s| s.is_finite() && *s > 0.),
            "degenerate dragon part"
        );
        seen.insert(
            ("Dragon", slot[..16].try_into().unwrap()),
            (extent.map(|v| (v * 32000.).round() as u32), BTreeSet::new()),
        );
    }
    ensure!(
        dragon.len() - rest.len() == preview.len(),
        "dragon preview topology differs"
    );
    let mut skins = BTreeMap::new();
    for skin in catalog.skins {
        let [x, y] = skin.origin;
        let mut boxes = Vec::new();
        for slot in catalog.boxes(skin.name) {
            let (origin, size) = uv::unpack(slot);
            let key: [u8; 16] = slot[..16].try_into().unwrap();
            let (extent, motions) = seen
                .remove(&(skin.name, key))
                .with_context(|| format!("{}: unused box {key:?}", skin.name))?;
            let (family, sockets) = if skin.name == "Dragon" {
                ("DRAGON", "chain / wing / sail")
            } else {
                let band = joints::family(key[9]).context("unassigned motion")?;
                (band.name, band.sockets)
            };
            // Packed hinge pivots are in the same 1/32 grid as the part
            // dimensions. Keep every observed socket if variants share ink.
            let pivots = motions
                .iter()
                .filter_map(|motion| {
                    let [joint, x, y, z] = motion.to_le_bytes();
                    matches!(joint, 96..=119 | 182..=221 | 253).then_some([
                        i16::from(x as i8),
                        i16::from(y) * 2,
                        i16::from(z as i8),
                    ])
                })
                .collect::<Vec<_>>();
            boxes.push(json!([
                u32::from(origin[0]) - x,
                u32::from(origin[1]) - y,
                size,
                extent,
                family,
                sockets,
                pivots,
                motions,
                directed.get(&(skin.name, key))
            ]));
        }
        ensure!(!boxes.is_empty(), "{} has no mapped parts", skin.name);
        skins.insert(skin.name, boxes);
    }
    ensure!(seen.is_empty(), "live parts missing from catalog");
    for &key in studio {
        ensure!(skins.contains_key(key), "{key}: missing skin");
    }
    let extra = skins
        .keys()
        .copied()
        .filter(|k| !studio.contains(k))
        .collect::<BTreeSet<_>>();
    ensure!(
        extra
            == BTreeSet::from([
                "Armor",
                "Equipment",
                "Tack",
                "TraderDrink",
                "Weapons",
                "WolfArmor"
            ]),
        "unexpected gear inventory {extra:?}"
    );
    Ok(
        json!({"status":"converted","atlas":[page.width(),page.height()],"shapes":unique.len(),"vertices":vertex_count,
        "encounterVertices":preview.len(),"gear":extra,"skins":skins}),
    )
}

#[test]
fn all_baked_regions_have_an_independent_render_consumer() -> Result<()> {
    let report = report()?;
    let mut expected = Creature::ALL
        .iter()
        .copied()
        .filter(|&kind| young_form(kind) && fish::standard(kind).is_none())
        .map(|kind| kind.symbol())
        .collect::<BTreeSet<_>>();
    if young_form(Creature::Zombie) {
        expected.insert("ZombieVillager");
    }
    ensure!(
        report["game"].as_array().unwrap().len() == Creature::ALL.len(),
        "check game inventory"
    );
    ensure!(
        report["live"].as_object().unwrap().len() == Creature::ALL.len() + 4,
        "check Studio inventory"
    );
    ensure!(report["young"] == json!(expected), "check young forms");
    // The Classic east flank and Storybook west cheek have independent
    // mirrored panels. The opposite side still reads from left to right.
    for (look, side) in [("classic", 1), ("storybook", 0)] {
        let cow = report["looks"][look]["skins"]["Cow"].as_array().unwrap();
        assert!(cow.iter().any(|row| {
            let faces = &row[8];
            let flipped = |i: usize| {
                let edge = &faces[i];
                edge[0]
                    .as_u64()
                    .zip(edge[2].as_u64())
                    .is_some_and(|(a, b)| a > b)
            };
            flipped(side) && !flipped(1 - side)
        }));
    }
    Ok(())
}
