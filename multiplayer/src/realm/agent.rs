//! Text players send intent. The normal host tick still resolves movement,
//! reach, collisions, combat, inventory transactions, drops and world changes.
mod menu;
mod sight;
#[cfg(test)]
mod tests;

use super::{Command, Edit, Explorer, Id, Input, Life, Realm, Station};
use crate::agent::{Action, Verb};
use anyhow::{Context, Result, ensure};
use rustcraft_survival::{creative, encounter::Ending, life::combat, placement, progress::Mode};
use serde_json::{Value, json};

fn playing(actor: &Explorer) -> bool {
    actor.vitals.health > 0
        && actor.journey.ending != Ending::Reading
        && matches!(actor.station, Station::Closed)
}

fn command(
    a: &Action,
    actor: &Explorer,
    life: &Life,
    world: &super::World,
) -> Result<Option<Command>> {
    use Verb::*;
    let creative = actor.mode == Mode::Creative;
    let index = a.index.unwrap_or_default();
    if !playing(actor) {
        ensure!(
            !a.moving() && (a.slot.is_none() || menu::palette(actor)),
            "Close the current screen before moving or selecting"
        );
    }
    if actor.journey.ending == Ending::Reading {
        return match a.action {
            Dismiss => Ok(Some(Command::DismissEnding)),
            Play => Ok(None),
            _ => anyhow::bail!("Dismiss the credits first"),
        };
    }
    if actor.vitals.health == 0 {
        return match a.action {
            Respawn if actor.mode != Mode::Hardcore => Ok(Some(Command::Respawn)),
            Play => Ok(None),
            _ => anyhow::bail!("Respawn first"),
        };
    }
    Ok(match a.action {
        Play => None,
        Chat | Journal if playing(actor) && !a.moving() && a.slot.is_none() => None,
        Inventory if playing(actor) => Some(Command::Inventory),
        Close if !playing(actor) => Some(Command::Close),
        Click
            if matches!(actor.station, Station::Horse(_))
                && matches!(a.target.as_str(), "saddle" | "barding") =>
        {
            use rustcraft_survival::life::horses::TackSlot;
            let Station::Horse(id) = actor.station else {
                unreachable!()
            };
            let slot = if a.target == "saddle" {
                TackSlot::Saddle
            } else {
                TackSlot::Armor
            };
            let expected = life.horse_tack(id).and_then(|t| t.get(slot));
            Some(Command::HorseSlot { id, slot, expected })
        }
        Click => Some(Command::Click(
            menu::click(actor, life, &a.target)?,
            a.secondary,
        )),
        Search if menu::palette(actor) => None,
        Choose if matches!(actor.station, Station::Loom(_) | Station::Cartography(..)) => {
            use rustcraft_survival::{
                stations::{Finish, map_action, weave},
                stonecutting::Target,
            };
            let grid = &actor.pack.grid.slots;
            let input = [
                grid[0].context("Insert an input first")?,
                grid[1].context("Insert a material first")?,
            ];
            let (station, pattern) = match actor.station {
                Station::Loom(p) => {
                    let pattern = u8::try_from(index)?;
                    ensure!(
                        weave(input, pattern, grid[2]).is_some(),
                        "Choose a valid banner pattern"
                    );
                    (p, pattern)
                }
                Station::Cartography(p, info) => {
                    ensure!(
                        index == 1 && map_action(info, grid[0], grid[1]).is_some(),
                        "Choose a valid map operation"
                    );
                    (p, 0)
                }
                _ => unreachable!(),
            };
            Some(Command::Finish(Finish {
                station,
                input,
                pattern,
                target: Target::Cursor,
            }))
        }
        Choose if let Station::Beacon(at) = actor.station => {
            let expected = actor.pack.grid.slots[0].context("Insert a payment first")?;
            ensure!((1..=15).contains(&index), "Choose a valid power");
            let primary = (index as u8 - 1) % 5 + 1;
            let secondary = (index as u8 - 1) / 5;
            ensure!(
                rustcraft_survival::channel::beacon(world, at).permits(primary, secondary),
                "Choose an available power"
            );
            Some(Command::Beacon {
                at,
                expected,
                primary,
                secondary,
            })
        }
        Choose if matches!(actor.station, Station::Workshop(..)) => {
            ensure!(index == 1, "Choose result 1");
            let offer = actor
                .workshop()
                .context("Insert matching ingredients first")?;
            ensure!(offer.affordable, "Not enough levels or too expensive");
            Some(offer.command(rustcraft_survival::stonecutting::Target::Cursor))
        }
        Choose if matches!(actor.station, Station::Stonecutter(_)) => {
            use rustcraft_survival::stonecutting::{Cut, Target, choices};
            let Station::Stonecutter(station) = actor.station else {
                unreachable!()
            };
            let input = actor.pack.grid.slots[0].context("Insert one stone material first")?;
            let result = index
                .checked_sub(1)
                .and_then(|i| choices(input).nth(usize::from(i)))
                .context("Choose an available cutting result")?;
            Some(Command::Cut(Cut {
                station,
                input,
                result,
                target: Target::Cursor,
            }))
        }
        Choose if menu::palette(actor) => {
            ensure!(
                index > 0 && creative::stack(usize::from(index - 1)).is_some(),
                "Choose a Creative search result index"
            );
            Some(Command::CreativeSlot(index - 1))
        }
        Enchant if matches!(actor.station, Station::Enchant(_)) => {
            ensure!((1..=3).contains(&index), "Choose enchantment offer 1..3");
            ensure!(
                actor
                    .gear
                    .enchant_preview(index as u8 - 1, actor.pack.cursor)
                    .is_some(),
                "No enchantment for that item and price"
            );
            ensure!(
                actor.gear.levels >= u32::from(actor.gear.offers[index as usize - 1]),
                "Check level cost"
            );
            ensure!(
                actor.lapis_count() >= u16::from(actor.enchant_lapis_costs()[index as usize - 1]),
                "Collect enough lapis lazuli for that offer"
            );
            Some(
                actor
                    .gear
                    .enchant_command(index as u8 - 1, actor.pack.cursor),
            )
        }
        Write => {
            let Station::Sign(p) = actor.station else {
                anyhow::bail!("Open a sign first")
            };
            ensure!(
                (1..=4).contains(&index) && a.text.chars().count() <= 15,
                "Choose sign line 1..4, at most 15 characters"
            );
            let board = world
                .loaded_block(p)
                .and_then(|b| b.sign())
                .context("This sign is no longer available")?;
            ensure!(
                rustcraft_survival::furnishings::Signs::fits(&a.text, board.mount.hanging()),
                "This line is too wide for the sign. Use fewer or narrower letters."
            );
            let mut line = ['\0'; 15];
            for (out, c) in line.iter_mut().zip(a.text.chars()) {
                *out = c;
            }
            Some(Command::WriteSign(index as u8 - 1, line))
        }
        Mine | Attack if playing(actor) => Some(Command::Attack),
        Use if playing(actor) => Some(Command::Use),
        SwapHands if playing(actor) => Some(Command::SwapHands),
        Drop if playing(actor) => Some(Command::Toss),
        Pick if playing(actor) && creative => Some(Command::PickBlock),
        Fly if playing(actor) && creative => Some(Command::ToggleFlight),
        _ => anyhow::bail!("Action unavailable in this mode or screen"),
    })
}

impl Realm {
    pub(crate) fn agent_input(&mut self, id: &Id, a: &Action, n: u8) -> Result<bool> {
        let p = self.online.get_mut(id).context("Player disconnected")?;
        let actor = &self.explorers[id];
        let layer = self.layers.get_mut(&actor.journey.dimension).unwrap();
        let mut player = p.player;
        let mut cmd = None;
        if n == 0 {
            cmd = command(a, actor, &layer.life, &layer.world)?;
            player.yaw = (player.yaw + a.turn.to_radians()).rem_euclid(std::f32::consts::TAU);
            player.pitch = (player.pitch + a.tilt.to_radians()).clamp(-1.54, 1.54);
            if let Some(slot) = a.slot {
                player.slot = usize::from(slot - 1);
            }
        } else if !playing(actor) {
            // A neutral wait may span a station's work. Stop held controls as
            // soon as a menu opens, the player dies or credits begin.
            return Ok(a.action == Verb::Play
                && !a.moving()
                && n < a.ticks()
                && actor.vitals.health > 0
                && actor.journey.ending != Ending::Reading);
        } else if a.action == Verb::Mine && a.ticks.is_none() && actor.progress <= 0. {
            return Ok(false);
        }
        let held = actor.interaction_stack(player.slot);
        let release = n == a.ticks();
        if release {
            if a.action != Verb::Use {
                return Ok(false);
            }
            cmd = if actor.holding_meal() {
                Some(Command::EndMeal)
            } else if held.is_some_and(|s| combat::holdable(s.id) || s.is_bundle()) {
                Some(Command::ReleaseWeapon)
            } else {
                return Ok(false);
            };
        } else if n > 0
            && a.action == Verb::Use
            && (held.is_some_and(|s| s.id == 679 || s.is_bundle() && s.meta != 0)
                || n.is_multiple_of(4) && held.and_then(placement::block).is_some())
        {
            cmd = Some(Command::RepeatUse);
        }
        let mut input = Input {
            yaw: player.yaw,
            pitch: player.pitch,
            slot: player.slot as u8,
            command: cmd,
            ..Default::default()
        };
        if !release {
            input.movement = [a.right, a.forward];
            input.jump = a.jump;
            input.sprint = a.sprint;
            input.descend = a.sneak;
            player.sneaking = a.sneak && !actor.flying;
            if matches!(a.action, Verb::Mine | Verb::Attack) {
                input.edit = placement::target(
                    &mut layer.world,
                    &player,
                    actor.targeting_stack(player.slot),
                )
                .map(|t| Edit::Mine(t.hit.0));
            }
        }
        let inbox = p.inbox.get_mut().expect("player inbox");
        inbox.pending.pulse(input);
        inbox.input_at = self.tick;
        Ok(true)
    }

    pub(crate) fn agent_view(&mut self, id: &Id, action: &Action) -> Result<Value> {
        let player = &self.online.get(id).context("Player disconnected")?.player;
        let actor = &self.explorers[id];
        let dim = actor.journey.dimension;
        let layer = self.layers.get_mut(&dim).unwrap();
        if actor.journey.ending == Ending::Reading {
            return Ok(json!({"screen":"credits","actions":["dismiss"]}));
        }
        if actor.vitals.health == 0 {
            return Ok(json!({"screen":"dead","actions":["respawn"]}));
        }
        if action.action == Verb::Journal && playing(actor) {
            return Ok(menu::journal(actor));
        }
        let mut result = if playing(actor) {
            let peers = self
                .online
                .iter()
                .filter(|(key, _)| *key != id && self.explorers[*key].journey.dimension == dim)
                .map(|(_, p)| &p.player);
            let mut view = sight::view(layer, player, peers, actor.targeting_stack(player.slot));
            if let Some(held) = actor.navigation_stack(player.slot) {
                menu::instrument(&mut view, layer, player, actor, held);
            } else {
                let block = player
                    .target(&mut layer.world)
                    .map_or(rustcraft_voxel::Block::Air, |hit| {
                        layer.world.get(hit.cell.x, hit.cell.y, hit.cell.z)
                    });
                if let Some((title, detail)) =
                    actor.millwater_hint(&layer.world, player.feet, block)
                {
                    view["millwater"] = json!({"title":title, "detail":detail});
                }
            }
            view["screen"] = json!("play");
            let activity = actor.interaction.activity.label();
            if !activity.is_empty() {
                view["activity"] = json!(activity);
            }
            if actor.progress > 0. {
                view["mining_percent"] = json!((100. * actor.progress) as u8);
            }
            view
        } else {
            menu::panel(actor, &layer.life, &layer.world, action)
        };
        if matches!(result["screen"].as_str(), Some("play" | "creative")) {
            result["mode"] = json!(format!("{:?}", actor.mode));
            result["dimension"] = json!(format!("{dim:?}"));
            result["slot"] = json!(player.slot + 1);
            result["belt"] = json!(actor.pack.items.belt.map(menu::label));
            result["offhand"] = json!(menu::label(actor.gear.offhand));
            let mut conditions = actor.condition_label().unwrap_or_default();
            for timer in layer.life.viewer_effects(actor).timers() {
                if !conditions.is_empty() {
                    conditions.push_str(" · ");
                }
                conditions.push_str(&timer);
            }
            if !conditions.is_empty() {
                result["conditions"] = json!(conditions);
            }
            if actor.mode != Mode::Creative {
                result["health"] = json!(actor.vitals.health);
                result["food"] = json!(actor.vitals.food);
                result["level"] = json!(actor.gear.levels);
                result["armor"] = json!(actor.gear.armor.iter().flatten().count());
                if actor.vitals.air < 300 {
                    result["bubbles"] = json!((actor.vitals.air.max(0) + 29) / 30);
                }
            }
        }
        Ok(result)
    }
}
