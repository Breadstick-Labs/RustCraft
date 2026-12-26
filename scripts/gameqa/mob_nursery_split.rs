// A gap divides an ordered ride into separate groups. Killing the first
// passenger must not put the next one in the calf's empty seat.
fn nursery_split(attack: bool) {
    let links = |g: &Game| {
        g.life
            .jockeys()
            .iter()
            .map(|j| (j.mount, j.rider))
            .collect::<Vec<_>>()
    };
    for (index, victim) in [1, 4, 3, 2].into_iter().enumerate() {
        let mut g = hoglin_nursery(Body::Young(Creature::Hoglin), 12, false);
        g.wait(301);
        g.reload();
        assert_eq!(links(&g), [(1, 4), (1, 3), (1, 2)]);
        if attack {
            let e = g.life.entities.iter_mut().find(|e| e.id == victim).unwrap();
            e.health = 1;
            strike_nursery_seat(&mut g, index);
            if index == 0 {
                // The unarmored calf still dies from the first hit.
                assert_eq!(g.actor.journal.kills, 1);
            } else {
                assert_eq!(links(&g), [(1, 4), (1, 3), (1, 2)]);
                finish_nursery_passenger(&mut g, index, victim);
            }
        } else {
            // Exercise the tick that discovers an absent member without a hit.
            g.life.entities.retain(|e| e.id != victim);
            g.step(None);
        }
        let expected = [
            &[(4, 3), (4, 2)][..],
            &[(3, 2)],
            &[(1, 4)],
            &[(1, 4), (1, 3)],
        ];
        for restart in [false, true] {
            if restart {
                g.reload();
                g.step(None);
            }
            for id in 1..=4 {
                assert_eq!(g.life.entities.iter().any(|e| e.id == id), id != victim);
            }
            assert_eq!(
                links(&g),
                expected[index],
                "removed {victim}, restart {restart}"
            );
            assert!(g.life.valid_horses());
            for (i, &(base, id)) in expected[index].iter().enumerate() {
                let at = |id| g.life.entities.iter().find(|e| e.id == id).unwrap().at;
                let [x, y, z] = at(base);
                let height = if base == 1 {
                    [0.6875, 1.48]
                } else {
                    [0.7925, 1.585]
                };
                assert_eq!(at(id), [x, y + height[i], z]);
            }
        }
    }
}

#[test]
fn nursery_survivors_stay_together_after_a_fatal_hit() {
    nursery_split(true);
}

#[test]
fn nursery_missing_member_does_not_reseat_the_survivors() {
    nursery_split(false);
}
