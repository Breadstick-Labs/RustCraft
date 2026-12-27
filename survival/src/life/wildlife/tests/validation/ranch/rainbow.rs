use super::*;

#[test]
fn exact_name_animates_both_ages_without_editing_the_real_coat() {
    let (empty, mut w) = arena();
    for body in [
        Body::Creature(Sheep),
        Body::Young(Sheep),
        Body::Creature(Pig),
    ] {
        let mut life = empty.clone();
        let (mut a, mut p) = farmer(Survival);
        p.pitch = -0.58;
        life.entity(point(0, -2), body, 8);
        let id = life.next_id;
        life.entities[0].age = 384;
        for name in ["Jeb_", "jeb_", "jeb", "jeb_"] {
            life.entities[0].at = point(0, -2);
            a.pack.items.belt[0] = life.library.engrave(
                &w,
                Stack::one(421),
                crate::life::TagName::new(name).unwrap(),
            );
            press(&mut life, &mut w, &mut a, &p, Use);
            life = reload(&life);
            assert_eq!(life.name_for(id), Some(name));
            let animated = name == "jeb_" && !matches!(body, Body::Creature(Pig));
            for t in 0..=9 {
                let e = &life.visible(p.feet)[0];
                assert_eq!(
                    e.rainbow_wool_tick(),
                    animated.then_some(life.entities[0].age % 400)
                );
                assert_eq!(e.form.coat(), 0);
                assert_eq!(u32::from(life.entities[0].kit), 0);
                if t != 9 {
                    life.tick(&mut w, &[point(9, 0)]);
                }
            }
        }
    }
}

#[test]
fn rainbow_wool_harvest_regrowth_drops_and_lamb_use_the_actual_dye() {
    let (mut life, mut w) = arena();
    w.set(0, Y - 1, -2, Block::Grass);
    let (mut a, p) = farmer(Survival);
    let id = add(&mut life, Sheep, 0, -2);
    life.names.insert(id, "jeb_".into());
    a.pack.items.belt[0] = Some(Stack {
        meta: 1,
        ..Stack::one(351)
    });
    press(&mut life, &mut w, &mut a, &p, Use);
    life = reload(&life);
    assert_eq!(life.visible(p.feet)[0].form.coat(), 14);
    for fire in [false, true] {
        let mut lost = life.clone();
        if fire {
            lost.burning.insert(id, 120);
        }
        lost.entities[0].health = 0;
        lost.tick(&mut w, &[]);
        let goods = drops(&lost);
        assert!(goods.iter().any(|s| s.id == 35 && s.meta == 14));
        assert!(goods.iter().any(|s| s.id == if fire { 424 } else { 423 }));
    }
    let mut family = life.clone();
    let other = add(&mut family, Sheep, 1, -2);
    family.entities[1].paint(11);
    family.environment.love.extend([(id, 600), (other, 600)]);
    ticks(&mut family, &mut w, point(9, 0), 50);
    let lamb = family
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Young(Sheep)))
        .unwrap();
    assert_eq!(lamb.form.coat(), 10);
    assert_eq!(family.name_for(lamb.id), None);
    a.pack.items.belt[0] = Some(Stack::one(359));
    press(&mut life, &mut w, &mut a, &p, Use);
    life = reload(&life);
    assert_eq!(
        life.visible(p.feet)[0].form,
        Form::Wool {
            dye: 14,
            shorn: true
        }
    );
    assert_eq!(drops(&life).len(), 1);
    assert_eq!(drops(&life)[0].meta, 14);
    assert!(life.visible(p.feet)[0].rainbow_wool_tick().is_some());
    ticks(&mut life, &mut w, point(9, 0), 67);
    let life = reload(&life);
    assert_eq!(life.visible(p.feet)[0].form.coat(), 14);
    assert!(life.visible(p.feet)[0].rainbow_wool_tick().is_some());
}
