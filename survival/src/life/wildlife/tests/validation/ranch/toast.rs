use super::*;

#[test]
fn toast_is_an_exact_reversible_name_on_every_rabbit_coat_and_age() {
    let (start, mut w) = arena();
    let (mut a, mut p) = farmer(Survival);
    p.pitch = -0.64;
    for kind in [Rabbit, Chicken] {
        for body in [Body::Creature(kind), Body::Young(kind)] {
            for coat in [0, 1, 2, 3, 4, 5, 7] {
                if kind != Rabbit && coat != 0 {
                    continue;
                }
                let mut life = start.clone();
                life.entity(point(0, -2), body, kind.max_hp());
                let id = life.next_id;
                life.entities[0].paint(coat);
                for name in ["toast", "Toast", "TOAST", "Toast", "Pumpkin"] {
                    a.pack.items.belt[0] = life.library.engrave(
                        &w,
                        Stack::one(421),
                        crate::life::TagName::new(name).unwrap(),
                    );
                    press(&mut life, &mut w, &mut a, &p, Use);
                    life = reload(&life);
                    assert_eq!(life.name_for(id), Some(name), "{body:?}");
                    assert_eq!(life.entities[0].form.coat(), coat);
                    let code = life.visible(p.feet)[0].form.coat();
                    assert_eq!(
                        code,
                        if kind == Rabbit && name == "Toast" {
                            6
                        } else {
                            coat
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn two_toast_parents_pass_on_their_real_coats() {
    let (mut life, mut w) = arena();
    for x in 0..=1 {
        let id = add(&mut life, Rabbit, x, 0);
        life.entities.last_mut().unwrap().paint(4);
        life.names.insert(id, "Toast".into());
        life.environment.love.insert(id, 600);
    }
    let mut control = life.clone();
    control.names.clear();
    for (mut family, expected) in [(life, 6), (control, 4)] {
        ticks(&mut family, &mut w, point(12, 0), 50);
        let restored = reload(&family);
        let view = restored.visible(point(12, 0));
        let parents: Vec<_> = view
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Rabbit)))
            .collect();
        assert_eq!(parents.len(), 2);
        assert!(parents.iter().all(|p| p.form.coat() == expected));
        let kit = view
            .iter()
            .find(|e| matches!(e.body, Body::Young(Rabbit)))
            .unwrap();
        assert_eq!(kit.form.coat(), 4);
        assert_eq!(restored.name_for(kit.id), None);
    }
}
