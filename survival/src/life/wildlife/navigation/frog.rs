//! Adult frogs can leave an idle walk for a short, dry landing.
//! Commit only after checking the entire arc in already loaded terrain.
use super::*;

impl Navigation {
    pub(super) fn frog_jump(&mut self, w: &mut World, s: &Senses, plan: Plan) {
        let me = s.me;
        if s.now < self.jump_at
            || self.leap.is_some()
            || self.impulse.is_some()
            || self.vertical != 0.0
            || s.lead.is_some()
            || !matches!(plan.goal, Goal::Roam | Goal::Rest)
        {
            return;
        }
        let draw = s.draw(w);
        let first = self.jump_at == 0;
        self.jump_at = s.now + 100 + (draw >> 1) % 41;
        if first
            || !route_loaded(w, me, me.at)
            || floor_here(w, me) != Some(me.at[1])
            || at(w, cell(me.at)).water_material().is_water()
        {
            return;
        }
        if let Some(leap) = choose(w, me, draw) {
            self.clear_route();
            self.leap = Some(leap);
            self.jump_at += u64::from(Leap::STEPS / 2);
        }
    }
}

pub(super) fn choose(w: &mut World, me: Mob, draw: u64) -> Option<Leap> {
    let [x, _, z] = cell(me.at);
    let mut options = Vec::new();
    // Half of searches give lily pads and big dripleaves priority. Keep
    // ordinary ground as a fallback when the preferred arc is obstructed.
    let prefer = draw & 1 == 0;
    for dx in -4..=4 {
        for dz in -4..=4 {
            if dx == 0 && dz == 0 {
                continue;
            }
            let dest = [(x + dx) as f32 + 0.5, me.at[1], (z + dz) as f32 + 0.5];
            if !route_loaded(w, me, dest) {
                continue;
            }
            let Some(end) = landing(w, me, dest, 2., 2.) else {
                continue;
            };
            let floor = at(w, cell(above(end, -0.01)));
            if matches!(floor, Block::MagmaBlock | Block::PowderSnow)
                || floor.water_material().is_water()
            {
                continue;
            }
            let leaf = matches!(floor.launch_id(), 111 | 201);
            let rank = mix(draw ^ ((dx + 4) * 9 + dz + 4) as u64);
            options.push((
                (prefer && leaf, rank),
                Leap {
                    start: me.at,
                    end,
                    step: 0,
                },
            ));
        }
    }
    options.sort_unstable_by_key(|(rank, _)| *rank);
    options
        .into_iter()
        .rev()
        .map(|(_, leap)| leap)
        .find(|leap| (1..=Leap::STEPS).all(|i| leap.clear(w, me, i)))
}
