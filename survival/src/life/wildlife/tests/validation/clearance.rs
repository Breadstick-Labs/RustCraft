//! Use the complete body when a creature is displaced horizontally.
//! The feet travel through a single obstacle in both directions. Each
//! starting point has a full block of shoulder clearance.
use super::*;

#[test]
fn every_body_checks_the_path_and_the_available_clearance() {
    let (_, mut world) = arena();
    for kind in body_kinds() {
        for young in [false, true] {
            if young && !has_young_body(kind) {
                continue;
            }
            let body = if young {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            };
            let low = (young && kind != Horse)
                || matches!(
                    kind,
                    Chicken
                        | Pig
                        | Wolf
                        | Squid
                        | TropicalFish
                        | Cod
                        | Salmon
                        | Pufferfish
                        | GlowSquid
                        | Bee
                        | Slime
                        | MagmaCube
                        | Spider
                        | CaveSpider
                        | Silverfish
                        | Frog
                        | Turtle
                        | Shulker
                );
            let tall = !young && matches!(kind, Enderman | HappyGhast);
            let wide = matches!(kind, Horse | HappyGhast | Sniffer)
                || (!young
                    && matches!(
                        kind,
                        Ghast
                            | Spider
                            | CaveSpider
                            | Slime
                            | MagmaCube
                            | GlowSquid
                            | Turtle
                            | Shulker
                            | Pig
                            | Sheep
                            | Cow
                            | Mooshroom
                            | Squid
                            | SnowGolem
                    ));
            let mut results = serde_json::Map::new();
            for (name, dx, dy, block, clear) in [
                ("open", 0, 0, Block::Air, true),
                ("wall", 0, 0, Block::Stone, false),
                ("fence", 0, -1, Block::Fence, false),
                ("one_high", 0, 1, Block::Stone, low),
                ("two_high", 0, 2, Block::Stone, !tall),
                ("side", 1, 0, Block::Stone, !wide),
                ("water", 0, 0, Block::Water, true),
            ] {
                world.set(1, Y + dy, dx, block);
                let runs = if kind == HappyGhast && !young {
                    // Start the four-block-wide adult clear of the obstacle
                    // and sweep the same 2.4 blocks as the other species.
                    [(-2., 0.4), (5., 2.6)]
                } else {
                    [(0., 2.4), (3., 0.6)]
                };
                let moved = runs.map(|(from, to)| {
                    let path = |x| [x, Y as f32, if name == "side" { 0.7 } else { 0.5 }];
                    body_motion::moved(&mut world, body, path(from), path(to), false)
                });
                assert_eq!(moved, [clear; 2], "{kind:?} / young {young} / {name}");
                results.insert(name.into(), json!(moved));
                world.set(
                    1,
                    Y + dy,
                    dx,
                    if dy < 0 { Block::Stone } else { Block::Air },
                );
            }
            let form = if young { "young" } else { "adult" };
            record("body_path", format!("{kind:?}/{form}"), results);
        }
    }
}
