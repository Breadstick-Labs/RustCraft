//! Mining an unstable block primes it once, without creating a portable copy.
use super::*;

const P: Cell = [0, 117, -2];
const HIT: Aim = Aim {
    hit: Some((P, [0, 117, -1])),
    ..AIM
};

#[test]
fn unstable_tnt_survives_pick_and_primes_only_on_survival_break() {
    let mut w = World::new(33);
    for block in [Block::Tnt, Block::UnstableTnt] {
        assert_eq!(crate::placement::pick(block), Some(Stack::one(46)));
        for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
            let mut life = Life::default();
            let mut actor = Explorer {
                mode,
                ..Explorer::default()
            };
            assert!(life.change(&mut w, P, block));
            let out = life.act(&mut w, &mut actor, HIT, true, Some(Command::Attack));
            assert_eq!(out.mined, Some((P, block)), "{block:?} {mode:?}");
            assert_eq!(w.get(P[0], P[1], P[2]), Block::Air);
            let mut life: Life = reload(&life);
            assert!(
                life.act(&mut w, &mut actor, HIT, true, Some(Command::Attack))
                    .mined
                    .is_none()
            );
            let primed = block == Block::UnstableTnt && mode != Mode::Creative;
            assert!(
                life.machines
                    .primed(life.time)
                    .eq(primed.then_some((P, 80)))
            );
            let pickup = block == Block::Tnt && mode != Mode::Creative;
            assert!(drops(&life).into_iter().eq(pickup.then_some(46)));
        }
    }
}

#[test]
fn unstable_tnt_still_accepts_normal_ignition_without_a_second_fuse() {
    let mut w = World::new(33);
    let mut life = Life::default();
    assert!(life.change(&mut w, P, Block::UnstableTnt));
    assert!(life.machines.prime(&mut w, P, 90));
    assert!(!life.machines.prime(&mut w, P, 91));
    assert!(life.machines.primed(91).eq([(P, 79)]));
    assert!(drops(&life).is_empty());
}
