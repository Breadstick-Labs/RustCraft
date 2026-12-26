use super::*;

#[test]
fn protected_sheep_do_not_start_a_spell_or_inherit_another_sheeps_cast() {
    let (mut l, mut w) = arena();
    let caster = add(&mut l, Evoker, 0, 0);
    let first = add(&mut l, Sheep, 1, 0);
    let next = add(&mut l, Sheep, 5, 0);
    for sheep in &mut l.entities[1..] {
        sheep.fleece = 11;
    }
    l.rules.mob_griefing = false;
    let distant = point(22, 0);
    ticks(&mut l, &mut w, distant, 1);
    assert!(!matches!(pose(&l, caster), MobSignal::Draw(_)));
    l.rules.mob_griefing = true;
    ticks(&mut l, &mut w, distant, 1);
    assert!(matches!(pose(&l, caster), MobSignal::Draw(_)));
    l.rules.mob_griefing = false;
    l.entities.retain(|e| e.id != first);
    reload(&mut l);
    ticks(&mut l, &mut w, distant, 1);
    assert!(!matches!(pose(&l, caster), MobSignal::Draw(_)));
    ticks(&mut l, &mut w, distant, 40);
    assert_eq!(mob(&l, next).fleece & 15, 11);
}
