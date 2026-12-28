//! Browser bindings for the same catalog, poses and rendering passes as desktop Studio.
use super::*;
use readback::Readback;
use serde_json::{Value, json};
use std::borrow::Cow;

// A worker can restart between search and draw. Give a crafted pot a stable
// u32 handle for the icon cache, details and frames without adding item rows.
const POT_INDEX: usize = 1 << 30;

pub(super) struct Catalog {
    items: Vec<Entry>,
    states: Vec<catalog::State>,
}

impl Catalog {
    pub fn new() -> Self {
        let items = catalog::items();
        Self {
            states: catalog::states(&items),
            items,
        }
    }

    pub fn search(&self, filter: &str, query: &str) -> Result<String> {
        if filter == "Structures" {
            return Ok(structures::listing(query == "pieces").to_string());
        }
        if filter == "Actors" {
            return Ok(actors::listing().to_string());
        }
        let filter: catalog::Filter = serde_json::from_value(json!(filter))?;
        let query = query.trim().to_lowercase();
        let pot = catalog::pot_preview(&self.items, &query);
        let rows: Vec<_> = if filter == catalog::Filter::States {
            self.states
                .iter()
                .enumerate()
                .filter(|(_, s)| s.matches(&query, &self.items))
                .map(|(i, s)| (i, s.list_name(&self.items), &s.caption))
                .collect()
        } else if let Some((_, e)) = &pot {
            filter
                .includes(e)
                .then_some((POT_INDEX + e.stack.meta as usize, e.list_name(), &e.key))
                .into_iter()
                .collect()
        } else {
            self.items
                .iter()
                .enumerate()
                .filter(|(_, e)| filter.includes(e) && e.matches(&query))
                .map(|(i, e)| (i, e.list_name(), &e.key))
                .collect()
        };
        Ok(serde_json::to_string(&rows)?)
    }

    fn resolve(
        &self,
        states: bool,
        index: usize,
    ) -> Result<(Option<Cow<'_, Entry>>, Option<Block>)> {
        if states {
            let s = self
                .states
                .get(index)
                .filter(|s| !s.block.is_legacy_millwater())
                .context("Unknown block state")?;
            Ok((s.item.map(|i| Cow::Borrowed(&self.items[i])), Some(s.block)))
        } else if let Some(meta) = index.checked_sub(POT_INDEX) {
            let (_, entry) = catalog::pot_preview(&self.items, &format!("4328:{meta}"))
                .context("Unknown item")?;
            Ok((Some(Cow::Owned(entry)), None))
        } else {
            let entry = self.items.get(index).context("Unknown item")?;
            Ok((Some(Cow::Borrowed(entry)), None))
        }
    }

    pub fn detail(&self, states: bool, index: usize) -> Result<Value> {
        let (selection, state) = self.resolve(states, index)?;
        let entry = selection.as_deref();
        let placed = state.or_else(|| entry?.placed());
        let layouts: Vec<_> = Neighbors::patterns()
            .filter(|layout| placed.is_some_and(|b| layout.supports(b)))
            .map(|layout| layout.name())
            .collect();
        let mut result = json!({
            "layouts": layouts, "block": placed.map(|b| format!("#{}", b.state_id())),
        });
        if let Some(b) = preview_chest(placed, entry.map(|e| e.stack)) {
            let pair = placed.is_some() && b.is_chest() && b.launch_id() != 240;
            result["chest"] = json!({
                "pair": pair, "large": pair && b.chest_side() != 0,
                "duration": chest::duration(b),
            });
        }
        if let Some(e) = entry {
            let stack = e.stack;
            let data = e.stack_data();
            result["item"] = json!({
                "name":e.name, "key":e.key, "creative":e.creative, "armor":e.has_set(),
                "limit":data.limit, "durability":stack.durability().map_or(0, |d| d.total),
                "fuel":data.fuel, "effectTicks":data.effect_ticks,
                "meal":consumable_stack(stack).then(|| meal_ticks(stack.id)),
                "pose": match stack.id { 261 => Some("Draw"), 267|268|272|276|283 => Some("Guard"), _=>None },
            });
            if let Some(kind) = VehicleKind::from_item(stack.id) {
                let choices: Vec<_> = seats::choices()
                    .enumerate()
                    .map(|(n, label)| {
                        (
                            label,
                            seats::actor(n, 0),
                            seats::actor(n, 1),
                            seats::allowed(kind, 0, n),
                        )
                    })
                    .collect();
                result["vehicle"] = json!({"count":kind.seat_count(), "boat":kind.boat(), "choices":choices,
                    "scripts":[seats::base(kind,false),seats::base(kind,true)]});
            }
            if stack.id == 4328 && stack.meta != 0 {
                let mut faces = String::new();
                rustcraft_survival::labels::append_pot_materials(&mut faces, stack);
                result["pot"] = json!({"plain": "4328:0", "faces": faces.trim()});
            }
            result["tiles"] = json!(if states {
                &self.states[index].tiles
            } else {
                &e.tiles
            });
        }
        Ok(result)
    }
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub(super) struct Options {
    pub(super) look: Look,
    night: bool,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    frame: u32,
    actor: Option<String>,
    structure: Option<usize>,
    layer: i32,
    args: Vec<String>,
    index: usize,
    states: bool,
    view: usize,
    ratio: usize,
    layout: String,
    pin: Option<String>,
    riders: [usize; 2],
    rowing: bool,
    grip: bool,
    underside: bool,
    armor: bool,
    pose: bool,
    meal: bool,
    lid: f32,
    large: Option<bool>,
}

pub(super) struct Bench {
    look: Look,
    stage: Stage,
    size: [u32; 2],
    surface: Readback,
    icons: Option<egui::Context>,
    site: Option<structures::Site>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.release_icons();
    }
}

impl Bench {
    pub fn prepare(slot: &mut Option<Self>, state: RenderState, look: Look) -> &mut Self {
        let bench = slot.get_or_insert_with(|| {
            let stage = Stage::scene(state, &Art::builtin(look));
            let size = [640, 480];
            let surface = Readback::new(&stage.state, size);
            Self {
                look,
                stage,
                size,
                surface,
                icons: None,
                site: None,
            }
        });
        if bench.look != look {
            // Keep pipelines, the inspection world and readback surface.
            // A page from the previous look cannot serve new thumbnails.
            bench.release_icons();
            bench
                .stage
                .gpu
                .apply_art(&bench.stage.state.queue, &Art::builtin(look));
            bench.look = look;
        }
        bench
    }

    fn release_icons(&mut self) {
        // The module worker owns one inspector context. Its shared renderer
        // outlives the inspector when playback resumes, so free the pages too.
        if let Some(ctx) = self.icons.take() {
            let mut renderer = self.stage.state.renderer.write();
            for (id, _) in ctx.tex_manager().read().allocated() {
                renderer.free_texture(id);
            }
        }
    }

    pub async fn icons(
        &mut self,
        catalog: &Catalog,
        states: bool,
        indices: Vec<u32>,
    ) -> Result<Vec<u8>> {
        ensure!((1..=40).contains(&indices.len()), "Invalid icon page");
        let stacks: Vec<_> = indices
            .iter()
            .map(|&index| {
                catalog
                    .resolve(states, index as usize)
                    .map(|(e, _)| e.map(|e| e.stack))
            })
            .collect::<Result<_>>()?;
        let ctx = self.icons.get_or_insert_with(|| {
            let ctx = egui::Context::default();
            item_art::install(&ctx, &self.look.terrain());
            ctx
        });
        let state = &self.stage.state;
        let output = Readback::new(state, [32, 32 * indices.len() as u32]);
        let image = output
            .paint_async(ctx, state, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                for (i, stack) in stacks.iter().enumerate() {
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(0., i as f32 * 32.),
                        egui::vec2(32., 32.),
                    );
                    painter.rect_filled(rect, 0., egui::Color32::from_rgb(12, 20, 33));
                    if let Some(stack) = stack {
                        item_art::icon(&painter, rect, *stack);
                    }
                }
            })
            .await?;
        Ok(image.into_raw())
    }

    pub fn location(&self) -> Option<String> {
        self.site.as_ref().map(structures::Site::description)
    }

    pub async fn render(&mut self, catalog: &Catalog, o: Options) -> Result<Vec<u8>> {
        // Actor previews validate their own period in Display::parse.
        // A guardian lock or sonic attack lasts longer than an orbit.
        if o.structure.is_some() || o.actor.is_none() {
            ensure!(o.frame < 80, "Choose a frame from 0 to 79");
        }
        let view = *VIEWS.get(o.view).context("Unknown view")?;
        let size = if o.actor.is_none() && o.structure.is_none() && view == View::Hand {
            HAND_FRAMES.get(o.ratio).context("Unknown aspect ratio")?.1
        } else {
            [640, 480]
        };
        if o.actor.is_some() || o.structure.is_some() {
            self.release_icons();
        }
        let stage = &mut self.stage;
        if self.size != size {
            self.surface = Readback::new(&stage.state, size);
            self.size = size;
        }
        let gpu = stage.state.clone();
        let zoom = o.zoom.clamp(-0.65, 0.85);
        let image = if let Some(index) = o.structure {
            let mut camera = structures::Camera::from_index(o.view)?;
            camera.yaw = o.yaw + o.frame as f32 * std::f32::consts::TAU / 80.;
            camera.pitch = o.pitch;
            camera.zoom = zoom;
            camera.night = o.night;
            camera.layer = o.layer;
            let site = structures::Site::select(&mut self.site, index)?;
            self.surface
                .scene_async(&gpu, |target| site.draw(stage, target, camera))
                .await?
        } else if let Some(key) = o.actor {
            let mut args: Vec<OsString> = o.args.into_iter().map(Into::into).collect();
            args.push("frame".into());
            args.push(o.frame.to_string().into());
            let mut display = actors::Display::parse(&key, &args)?;
            display.yaw += o.yaw;
            display.pitch = (display.pitch + o.pitch).clamp(-1.45, 1.45);
            display.zoom = zoom;
            display.night = o.night;
            let model = display.stage(stage);
            self.surface
                .scene_async(&gpu, |target| model.draw(stage, target, display))
                .await?
        } else {
            let (selection, state) = catalog.resolve(o.states, o.index)?;
            let entry = selection.as_deref();
            let block = state.or_else(|| entry?.placed());
            let neighbors = Neighbors::patterns()
                .find(|n| n.name() == o.layout && block.is_some_and(|b| n.supports(b)))
                .unwrap_or_default();
            let tick = u64::from(o.frame);
            let meal = entry
                .filter(|e| o.meal && consumable_stack(e.stack))
                .map(|e| {
                    let ticks = meal_ticks(e.stack.id);
                    (tick % ticks) as f32 / ticks as f32
                });
            if o.riders != [0; 2] {
                ensure!(
                    entry
                        .and_then(|e| VehicleKind::from_item(e.stack.id))
                        .is_some_and(|k| seats::valid(k, o.riders)),
                    "Choose a valid vehicle seat and rider"
                );
            }
            let controls = Controls {
                riders: o.riders,
                rowing: o.rowing,
                state,
                // The browser slider is a quarter turn with cubic easing.
                // Recover its time fraction for the linear shell stroke.
                lid: if block.is_some_and(|b| b.is_shulker_box()) {
                    270. * (1. - (1. - o.lid / 90.).cbrt())
                } else {
                    o.lid
                },
                large: o.large,
                neighbors,
                tick,
                zoom,
                night: o.night,
                grip: o.grip,
                underside: o.underside,
                pin: o.pin.as_deref().and_then(catalog::state_query),
                armor_set: o.armor,
                meal,
                pose: entry
                    .filter(|_| o.pose)
                    .map(|e| if e.stack.id == 261 { 21 } else { 0 }),
                swing: if meal.is_none() {
                    (o.frame % 20) as f32 / 20.
                } else {
                    0.
                },
                pitch: o.pitch.clamp(-0.45, 1.2),
                yaw: o.yaw
                    + if matches!(view, View::Model | View::Explorer) {
                        o.frame as f32 * std::f32::consts::TAU / 80.
                    } else {
                        0.
                    },
            };
            self.surface
                .scene_async(&gpu, |target| stage.render(target, entry, view, controls))
                .await?
        };
        Ok(image.into_raw())
    }
}
