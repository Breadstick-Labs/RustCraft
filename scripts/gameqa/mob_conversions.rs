#[test]
fn conversion_keeps_the_named_carrier_through_two_changes() {
    use rustcraft_survival::life::{Creature::*, Weapon};
    for (parent, draw, hand, bucket, final_kind, shake) in [
        (Drowned, 296, Weapon::Trident, 652, Frostbite, 141),
        (Husk, 3, Weapon::IronShovel, 326, Drowned, 601),
    ] {
        let mut g = Game::new(73);
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
        g.life.set_world_time(17999);
        g.life.entity([8.5, 116., 6.5], Body::Creature(parent), 7);
        g.life.equip_raider(draw, parent);
        // The back wall takes the bucket. Keep the upper face accessible
        // and wait behind the side wall out of sight of the trident.
        for (x, z) in [(8, 5), (7, 6), (9, 6), (8, 7)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        for z in 5..=10 {
            g.world.set(7, 117, z, Block::Stone);
        }
        // The open gate stops water spreading across the bucket's sightline.
        g.world.set(8, 117, 7, Block::OpenGate);
        g.world.set(9, 117, 6, Block::Stone);
        g.world.set(8, 117, 5, Block::Stone);
        g.world.set(8, 118, 6, Block::Stone);
        g.actor.pack.items.belt[1] = stack(663, 1);
        g.actor.pack.items.belt[2] = stack(bucket, 1);
        let id = raid_tag(&mut g, "Sound");
        let kit = g.life.entities[0].kit;
        let check = |g: &Game, kind, shaking| {
            let visible = g.life.visible(g.player.feet);
            let e = visible.iter().find(|e| e.id == id).unwrap();
            assert!(
                matches!(e.body,Body::Creature(k) if k==kind),
                "{parent:?} t{} expected {kind:?} got {:?}",
                g.life.time,
                e.body
            );
            assert_eq!(
                e.undead_shaking(),
                shaking,
                "{parent:?} {kind:?} t{}",
                g.life.time
            );
            assert_eq!(
                e.health,
                if kind == parent {
                    7
                } else if kind == Frostbite {
                    24
                } else {
                    20
                }
            );
            assert_eq!(e.kit, kit);
            assert_eq!(e.weapon(), hand);
            assert_eq!(e.carries_shell(), parent == Drowned);
            let view = g.life.village_view(g.player.feet, g.actor.owner, &visible);
            assert_eq!(view.name_for(id), Some("Sound"));
        };
        check(&g, parent, false);
        g.player.pitch = 0.03;
        let bucket_at_eyes = |g: &mut Game| {
            assert_eq!(
                g.press(2, Command::Use).changed,
                Some([8, 117, 6]),
                "{parent:?} t{}",
                g.life.time
            );
        };
        bucket_at_eyes(&mut g);
        g.player.feet[0] = 5.5;
        g.wait(shake - 1);
        check(&g, parent, false);
        g.wait(1);
        winter_checkpoint(&mut g);
        check(&g, parent, true);
        // Remove the medium on the last tick before the change. The
        // next input first ticks the dry body, cancelling its countdown.
        g.wait(299);
        g.player.feet[0] = 8.5;
        bucket_at_eyes(&mut g);
        assert_eq!(g.actor.pack.items.belt[2], stack(bucket, 1));
        winter_checkpoint(&mut g);
        check(&g, parent, true);
        bucket_at_eyes(&mut g);
        check(&g, parent, false);
        g.player.feet[0] = 5.5;
        g.wait(shake + 300);
        winter_checkpoint(&mut g);
        check(&g, parent, true);
        g.wait(1);
        winter_checkpoint(&mut g);
        check(&g, Zombie, false);
        // The intermediate body has a fresh clock in the same medium.
        g.wait(shake + 299);
        winter_checkpoint(&mut g);
        check(&g, Zombie, true);
        g.wait(1);
        winter_checkpoint(&mut g);
        check(&g, final_kind, false);
        g.player.feet[0] = 8.5;
        bucket_at_eyes(&mut g);
        g.player.pitch = -0.1;
        for _ in 0..5 {
            g.press(1, Command::Attack);
            g.wait(14);
        }
        winter_checkpoint(&mut g);
        assert!(g.life.name_for(id).is_none());
        assert!(!g.life.entities.iter().any(|e| e.id == id));
        let shells = g
            .life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s.id==691 && s.count==1))
            .count();
        assert_eq!(shells, usize::from(parent == Drowned));
    }
}
