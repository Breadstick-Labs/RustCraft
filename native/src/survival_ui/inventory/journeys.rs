//! Open the actual block, send pointer events through the shared native/web
//! panel, then apply its commands to a live world. No synthetic slot commands.
use super::*;
use egui::{Event, Modifiers, Pos2, Rect, vec2};
use rustcraft_survival::life::{Aim, Life};
use rustcraft_voxel::World;

const SITE: [i32; 3] = [0, 110, 0];
const AIM: Aim = Aim {
    feet: [0.5, 110., 2.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((SITE, [0, 110, 1])),
    can_place: true,
};

struct Game {
    ctx: egui::Context,
    wardrobe: crate::skin::Wardrobe,
    panel: Panel,
    actor: Explorer,
    world: World,
    life: Life,
    block: Block,
}

impl Game {
    fn open(block: Block) -> Self {
        let ctx = egui::Context::default();
        crate::game_app::theme::configure_theme(&ctx);
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut world = World::new(64);
        let mut actor = Explorer::default();
        let mut life = Life::default();
        world.set(0, 110, 0, block);
        world.set(0, 111, 0, Block::Air);
        let command = if block == Block::Air {
            Command::Inventory
        } else {
            Command::Use
        };
        life.act(&mut world, &mut actor, AIM, false, Some(command));
        assert_ne!(actor.station, Station::Closed, "{block:?}");
        let mut game = Self {
            ctx,
            wardrobe,
            panel: Panel::default(),
            actor,
            life,
            world,
            block,
        };
        for _ in 0..3 {
            game.frame(vec![], Modifiers::NONE);
        }
        game
    }

    fn frame(
        &mut self,
        events: Vec<Event>,
        modifiers: Modifiers,
    ) -> (egui::FullOutput, Option<Command>) {
        let mut command = None;
        let storage = self.life.viewer_storage(&self.actor);
        let furnace = self.life.furnace_at(SITE).map(|f| (self.block, f));
        let out = self.ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                events,
                modifiers,
                ..Default::default()
            },
            |ctx| {
                command = panel(
                    ctx,
                    &self.actor,
                    &self.wardrobe,
                    0,
                    furnace,
                    storage.as_deref(),
                    &mut self.panel,
                );
            },
        );
        (out, command)
    }

    fn slots(&mut self) -> Vec<Rect> {
        self.frame(vec![], Modifiers::NONE)
            .0
            .shapes
            .into_iter()
            .filter_map(|shape| {
                if let egui::Shape::Rect(r) = shape.shape
                    && classic::is_slot(&self.ctx, &r)
                {
                    assert!(
                        shape.clip_rect.contains_rect(r.rect),
                        "{:?} {:?}",
                        self.block,
                        r.rect
                    );
                    return Some(r.rect);
                }
                None
            })
            .collect()
    }

    fn click(&mut self, pos: Pos2, quick: bool) {
        self.pointer_click(pos, quick, egui::PointerButton::Primary);
    }

    fn pointer_click(&mut self, pos: Pos2, quick: bool, button: egui::PointerButton) {
        let mods = if quick {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        let events = |pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: mods,
                },
            ]
        };
        assert!(self.frame(events(true), mods).1.is_none());
        let cmd = self
            .frame(events(false), mods)
            .1
            .expect("release on an address");
        self.life
            .act(&mut self.world, &mut self.actor, AIM, false, Some(cmd));
    }

    fn quick(&mut self, i: usize, id: u16) {
        self.actor.pack.items.belt[i] = Some(Stack::one(id));
        let slots = self.slots();
        self.click(slots[slots.len() - 9 + i].center(), true);
        assert_eq!(
            self.actor.pack.items.belt[i], None,
            "{:?} item {id}",
            self.block
        );
    }
}

#[test]
fn rendered_kilns_route_fuel_animate_and_deliver_the_product_once() {
    for (block, input, product, ticks) in [
        (Block::Furnace, 15, 265, 200),
        (Block::BlastFurnace, 15, 265, 100),
        (Block::Smoker, 365, 366, 100),
    ] {
        let mut game = Game::open(block);
        let slots = game.slots();
        assert_eq!(slots.len(), 39);
        assert_eq!(slots[0].min.x, 541.);
        assert_eq!(slots[1].min - slots[0].min, vec2(0., 108.));
        assert_eq!(slots[2].min - slots[0].min, vec2(168., 42.));
        assert_eq!(slots[2].size(), vec2(78., 78.));
        let start = slots[0].min;
        let fire_and_arrow = |g: &mut Game| {
            let mut pixels = [0., 0., 0.];
            for s in g.frame(vec![], Modifiers::NONE).0.shapes {
                if let egui::Shape::Rect(r) = s.shape {
                    let p = r.rect.center() - start;
                    if (0.0..54.).contains(&p.x)
                        && (54.0..108.).contains(&p.y)
                        && r.fill == Color32::from_rgb(239, 88, 12)
                    {
                        pixels[0] += r.rect.area();
                        pixels[2] = f32::max(pixels[2], start.y + 99. - r.rect.top());
                    }
                    if (75.0..141.).contains(&p.x)
                        && (54.0..102.).contains(&p.y)
                        && r.fill == Color32::WHITE
                    {
                        pixels[1] += r.rect.area();
                    }
                }
            }
            pixels
        };
        assert_eq!(fire_and_arrow(&mut game), [0., 0., 0.]);
        game.quick(1, input);
        game.quick(2, 263);
        game.life.tick(&mut game.world, &[AIM.feet]);
        assert_eq!(fire_and_arrow(&mut game)[2], 42.);
        let mut last = 0.;
        for quarter in 0..3 {
            for _ in usize::from(quarter == 0)..ticks / 4 {
                game.life.tick(&mut game.world, &[AIM.feet]);
            }
            let [fire, arrow, _] = fire_and_arrow(&mut game);
            assert!(fire > 0. && arrow > last);
            last = arrow;
            assert_eq!(game.slots(), slots);
        }
        // The flame keeps moving at a fixed simulation snapshot, while
        // the recipe indicator can advance only with actual host ticks.
        let [fire, arrow, _] = fire_and_arrow(&mut game);
        assert!((0..12).any(|_| {
            let [next, still, _] = fire_and_arrow(&mut game);
            assert_eq!(still, arrow);
            next != fire
        }));
        for _ in 0..ticks / 4 {
            game.life.tick(&mut game.world, &[AIM.feet]);
        }
        assert_eq!(fire_and_arrow(&mut game)[1], 0.);
        // Click in the extra border outside an ordinary 18-pixel cell.
        let edge = slots[2].min + vec2(7., 7.);
        game.click(edge, false);
        assert_eq!(game.actor.pack.cursor, Some(Stack::one(product)));
        assert!(game.life.furnace_at(SITE).unwrap().output.is_none());
        // The heat must keep falling with no input and no fuel left in the slot.
        let left = game.life.furnace_at(SITE).unwrap().burn_left;
        let half = game.life.furnace_at(SITE).unwrap().burn_total / 2;
        for _ in half..left {
            game.life.tick(&mut game.world, &[AIM.feet]);
        }
        assert_eq!(fire_and_arrow(&mut game)[2], 24.);
        for _ in 1..half {
            game.life.tick(&mut game.world, &[AIM.feet]);
        }
        assert_eq!(fire_and_arrow(&mut game)[2], 6.);
        game.life.tick(&mut game.world, &[AIM.feet]);
        assert_eq!(fire_and_arrow(&mut game)[2], 0.);
        game.click(edge, false);
        assert_eq!(game.actor.pack.cursor, Some(Stack::one(product)));
    }
}

#[test]
fn every_storage_row_and_the_belt_address_the_same_live_inventory() {
    for (block, n) in [
        (Block::Chest, 27),
        (Block::Hopper, 5),
        (Block::Crafter, 9),
        (Block::Dropper, 9),
    ] {
        let mut game = Game::open(block);
        let slots = game.slots();
        assert_eq!(slots.len(), n + 36 + usize::from(block == Block::Crafter));
        let columns = if n == 9 { 3 } else { n.min(9) };
        assert_eq!(
            slots[0].left(),
            match block {
                Block::Hopper => 505.,
                Block::Crafter => 451.,
                Block::Dropper => 559.,
                _ => 397.,
            }
        );
        for i in 0..n {
            assert_eq!(
                slots[i].min - slots[0].min,
                vec2((i % columns) as f32, (i / columns) as f32) * 54.
            );
            let item = Stack::one(if i % 2 == 0 { 4 } else { 5 });
            game.actor.pack.cursor = Some(item);
            game.click(slots[i].center(), false);
            assert!(game.actor.pack.cursor.is_none());
            assert_eq!(
                game.life.viewer_storage(&game.actor).unwrap()[i],
                Some(item)
            );
        }
        for i in (0..n).rev() {
            game.click(slots[i].center(), true);
        }
        assert!(
            game.life
                .viewer_storage(&game.actor)
                .unwrap()
                .iter()
                .all(Option::is_none)
        );
        assert_eq!(
            game.actor
                .pack
                .items
                .belt
                .iter()
                .flatten()
                .map(|s| s.count as usize)
                .sum::<usize>(),
            n
        );
    }
}

#[test]
fn crafting_grid_and_large_output_work_from_the_edges() {
    let mut game = Game::open(Block::CraftingTable);
    let slots = game.slots();
    assert_eq!(slots.len(), 46);
    assert_eq!(slots[0].left(), 463.);
    assert_eq!(slots[9].min - slots[0].min, vec2(270., 42.));
    for (i, slot) in slots[..9].iter().enumerate() {
        assert_eq!(
            slot.min - slots[0].min,
            vec2((i % 3) as f32, (i / 3) as f32) * 54.
        );
    }
    for i in [4, 5, 7, 8] {
        game.actor.pack.cursor = Some(Stack::one(5));
        game.click(slots[i].center(), false);
        assert_eq!(game.actor.pack.grid.slots[i], Some(Stack::one(5)));
    }
    game.click(slots[9].max - vec2(6., 6.), false);
    assert_eq!(game.actor.pack.cursor, Some(Stack::one(58)));
    assert_eq!(game.actor.pack.grid.slots, [None; 9]);
}

#[test]
fn brewing_conduits_lead_to_three_distinct_bottles_and_consume_one_charge() {
    let mut game = Game::open(Block::BrewingStand);
    let slots = game.slots();
    assert_eq!(slots.len(), 41);
    assert!(slots[0].right() < slots[1].left());
    for i in 2..5 {
        assert!(slots[i].top() > slots[1].bottom());
        game.quick(i, 373);
    }
    game.quick(5, 372);
    game.quick(6, 377);
    for _ in 0..401 {
        game.life.tick(&mut game.world, &[AIM.feet]);
    }
    assert!(
        game.life
            .validate_station(&mut game.world, &mut game.actor, AIM.feet)
    );
    assert_eq!(game.slots(), slots);
    for i in 0..3 {
        game.click(slots[i + 2].center(), false);
        assert_eq!(game.actor.pack.cursor.unwrap().meta, 16);
        assert!(game.life.brewing[0].1.bottles[i].is_none());
        game.click(slots[5 + i].center(), false);
    }
    let stand = &game.life.brewing[0].1;
    assert_eq!(stand.fuel.charges, 19);
    assert_eq!(stand.ingredient, None);
}

#[test]
fn workshop_and_map_inputs_reject_the_wrong_item_before_the_next_drop() {
    for (block, good, wrong) in [
        (Block::Anvil, 421, 4),
        (Block::SmithingTable, 662, 276),
        (Block::Grindstone, 276, 5),
        (Block::Loom, 4257, 351),
        (Block::Beacon, 265, 331),
        (Block::CartographyTable, 339, 265),
    ] {
        let mut game = Game::open(block);
        let index = usize::from(block == Block::CartographyTable);
        let pos = game.slots()[index].center();
        game.actor.pack.cursor = Some(Stack::one(wrong));
        game.click(pos, false);
        assert_eq!(
            game.actor.pack.cursor.take(),
            Some(Stack::one(wrong)),
            "{block:?}"
        );
        assert!(game.actor.pack.grid.slots[index].is_none());
        game.actor.pack.cursor = Some(Stack::one(good));
        game.click(pos, false);
        assert_eq!(
            game.actor.pack.grid.slots[index],
            Some(Stack::one(good)),
            "{block:?}"
        );
        assert!(game.actor.pack.cursor.is_none());
        game.click(pos, false);
        assert_eq!(game.actor.pack.cursor.take(), Some(Stack::one(good)));
        assert!(game.actor.pack.grid.slots.iter().all(Option::is_none));
    }
}

#[test]
fn scrollable_large_chest_keeps_last_row_and_all_personal_cells_accessible() {
    let mut game = Game::open(Block::Chest);
    game.life.act(
        &mut game.world,
        &mut game.actor,
        AIM,
        false,
        Some(Command::Close),
    );
    game.world.set(1, 110, 0, Block::Chest);
    game.world.set(1, 111, 0, Block::Air);
    game.life.act(
        &mut game.world,
        &mut game.actor,
        AIM,
        false,
        Some(Command::Use),
    );
    assert_eq!(game.life.viewer_storage(&game.actor).unwrap().len(), 54);
    game.panel.touch = true;
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(480., 340.));
    let mut frame = |events| {
        let storage = game.life.viewer_storage(&game.actor);
        let mut command = None;
        let output = game.ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                command = panel(
                    ctx,
                    &game.actor,
                    &game.wardrobe,
                    0,
                    None,
                    storage.as_deref(),
                    &mut game.panel,
                );
            },
        );
        let slots = output
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Rect(r) = &s.shape
                    && classic::is_slot(&game.ctx, r)
                    && s.clip_rect.intersect(screen).contains_rect(r.rect)
                {
                    Some(r.rect)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        (slots, command)
    };
    for _ in 0..4 {
        frame(vec![]);
    }
    let (start, _) = frame(vec![]);
    assert!((45..90).contains(&start.len()));
    frame(vec![
        Event::PointerMoved(start[0].center()),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -300.),
            modifiers: Modifiers::NONE,
        },
    ]);
    for _ in 0..20 {
        frame(vec![]);
    }
    let (end, _) = frame(vec![]);
    assert_eq!(start[start.len() - 36..], end[end.len() - 36..]);
    let pos = end[end.len() - 37].center();
    let events = |pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    assert!(frame(events(true)).1.is_none());
    assert!(matches!(
        frame(events(false)).1,
        Some(Command::Click(Slot::Chest(53), false))
    ));
}

#[test]
fn pack_keeps_the_portrait_crafting_grid_and_hotbar_aligned_on_rotation() {
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    crate::item_art::install(&ctx, &crate::textures::original());
    let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
    let mut actor = Explorer::default();
    actor.station = Station::Pack;
    actor.pack.items.belt[0] = Some(Stack::one(1));
    let mut state = Panel::default();
    for (width, height, touch) in [
        (1280., 720., false),
        (390., 700., true),
        (1024., 768., true),
        (810., 304., true),
        (320., 568., true),
    ] {
        state.touch = touch;
        state.guide = None;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
        let mut frame = |events| {
            let mut cmd = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    cmd = panel(ctx, &actor, &wardrobe, 0, None, None, &mut state);
                },
            );
            (output, cmd, state.guide.is_some())
        };
        for _ in 0..3 {
            frame(vec![]);
        }
        let (output, cmd, guide) = frame(vec![]);
        assert!(cmd.is_none() && !guide);
        let slots = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if classic::is_slot(&ctx, r) => Some(r.rect),
                _ => None,
            })
            .collect::<Vec<_>>();
        let text_pos = |name: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == name => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let title = text_pos("Crafting");
        for s in &output.shapes {
            if let egui::Shape::Text(t) = &s.shape {
                assert!(!matches!(
                    t.galley.text(),
                    "Done" | "Recipes" | "Inventory" | "Pack"
                ));
            }
        }
        assert_eq!(slots.len(), 46);
        let step = slots[0].width();
        assert!(
            slots.iter().all(|&r| screen.contains_rect(r)),
            "{screen:?} {:?}",
            slots.last()
        );
        assert!(title.y < slots[5].top() && title.x >= slots[5].left());
        assert_eq!(slots[3].min - slots[0].min, vec2(0., 3. * step));
        assert_eq!(slots[4].bottom(), slots[3].bottom());
        assert_eq!(slots[8].min - slots[5].min, vec2(step, step));
        assert!(slots[9].left() > slots[6].right());
        assert_eq!(slots[37].left(), slots[0].left());
        assert_eq!(slots[45].right(), slots[36].right());
        assert!(slots[37].top() > slots[36].bottom());
        let book = slots[5].left_top() + vec2(17., 53.) * (step / 18.);
        let close = slots[9].center() + vec2(-3., 34.) * (step / 18.);
        let mut click = |pos| {
            let events = |pressed| {
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]
            };
            assert!(frame(events(true)).1.is_none());
            let (_, cmd, guide) = frame(events(false));
            (cmd, guide)
        };
        let (cmd, guide) = click(close);
        assert_eq!(matches!(cmd, Some(Command::Close)), touch);
        assert!(!guide);
        let (cmd, guide) = click(book);
        assert!(cmd.is_none() && guide, "book at {book:?} on {screen:?}");
    }
}

#[test]
fn workshop_outputs_spend_only_the_displayed_inputs_and_levels() {
    for (block, ids, product, levels) in [
        (Block::Anvil, &[276, 264][..], 276, 1),
        (Block::Grindstone, &[276, 276], 276, 0),
        (Block::SmithingTable, &[662, 276, 644], 663, 0),
    ] {
        let mut game = Game::open(block);
        game.actor.gear.levels = 3;
        for (i, &id) in ids.iter().enumerate() {
            let stack = Stack {
                meta: if id == 276 { 100 } else { 0 },
                ..Stack::one(id)
            };
            game.actor.pack.cursor = Some(stack);
            let cell = game.slots()[i];
            game.click(cell.center(), false);
            assert_eq!(game.actor.pack.grid.slots[i], Some(stack));
            assert!(game.actor.pack.cursor.is_none());
        }
        let quote = game.actor.workshop().unwrap();
        assert_eq!(quote.result.id, product);
        assert_eq!(quote.levels, levels);
        let output = game.slots()[ids.len()];
        game.click(output.center(), false);
        assert_eq!(game.actor.pack.cursor, Some(quote.result));
        assert_eq!(game.actor.gear.levels, 3 - u32::from(levels));
        assert_eq!(game.actor.pack.grid.slots, [None; 9]);
        assert!(game.actor.workshop().is_none());
    }
}

#[test]
fn rendered_pack_offhand_equips_and_returns_the_held_stack() {
    let mut game = Game::open(Block::Air);
    let shield = Stack::one(700);
    game.actor.pack.items.belt[1] = Some(shield);
    let slots = game.slots();
    assert_eq!(slots.len(), 46);
    let offhand = slots[4].center();
    let belt = slots[slots.len() - 8].center();
    game.click(belt, false);
    game.click(offhand, false);
    assert_eq!(game.actor.pack.cursor, None);
    assert_eq!(game.actor.gear.offhand, Some(shield));
    assert_eq!(game.actor.pack.items.belt[1], None);
    assert_eq!(game.actor.offhand_view().unwrap().stack, shield);
    game.click(offhand, false);
    game.click(belt, false);
    assert_eq!(game.actor.pack.cursor, None);
    assert_eq!(game.actor.pack.items.belt[1], Some(shield));
    assert!(game.actor.offhand_view().is_none());
}

#[test]
fn a_secondary_click_with_a_carried_bundle_unpacks_the_latest_stack() {
    let mut game = Game::open(Block::Air);
    let bundle = Stack::one(780);
    let stones = Stack {
        count: 15,
        ..Stack::one(4)
    };
    let fruit = Stack {
        count: 2,
        ..Stack::one(260)
    };
    let belt = &mut game.actor.pack.items.belt;
    belt[1] = Some(bundle);
    belt[2] = Some(stones);
    belt[3] = Some(fruit);
    let slots = game.slots();
    let pos = |index: usize| slots[slots.len() - 9 + index].center();
    for index in 1..=3 {
        game.click(pos(index), false);
        assert!(game.actor.pack.items.belt[index].is_none());
    }
    assert_eq!(
        game.actor.pack.cursor.and_then(Stack::bundle_weight),
        Some(17)
    );
    game.pointer_click(pos(1), false, egui::PointerButton::Secondary);
    assert_eq!(game.actor.pack.items.belt[1], Some(fruit));
    assert_eq!(
        game.actor.pack.cursor.and_then(Stack::bundle_weight),
        Some(15)
    );
    game.pointer_click(pos(2), false, egui::PointerButton::Secondary);
    assert_eq!(game.actor.pack.items.belt[2], Some(stones));
    assert_eq!(game.actor.pack.cursor, Some(bundle));
    game.click(pos(3), false);
    assert_eq!(game.actor.pack.items.belt[3], Some(bundle));
    assert!(game.actor.pack.cursor.is_none());
}
