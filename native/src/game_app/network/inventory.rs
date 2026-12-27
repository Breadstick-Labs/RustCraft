//! Personal windows use the same ordered input watermark as world previews.
//! An old snapshot can update the underlying pack without closing a newer UI.
use rustcraft_survival::{
    Pack,
    encounter::Ending,
    life::{Command, Explorer, Station},
    progress::Mode,
};
use std::collections::VecDeque;

#[derive(Default)]
pub(in crate::game_app) struct Personal {
    // Ordinary gestures can change the cursor in ways we do not project.
    // Preserve the original ordered click path until those replies arrive.
    unprojected: u64,
    window: Option<(u64, bool)>,
    clicks: VecDeque<(u64, Command)>,
}

fn personal(actor: &Explorer) -> bool {
    actor.vitals.health > 0
        && actor.journey.ending != Ending::Reading
        && actor.mount.is_none()
        && !actor.interaction.resting()
        && matches!(actor.station, Station::Closed | Station::Pack)
}

fn station(open: bool) -> Station {
    if open { Station::Pack } else { Station::Closed }
}

impl Personal {
    pub(super) fn waiting(&self) -> bool {
        self.window.is_some() || !self.clicks.is_empty()
    }

    pub(in crate::game_app) fn guard(&self, actor: &Explorer, cmd: Command) -> Command {
        if let Command::Click(slot, right) = cmd
            && self.unprojected == 0
            && actor.mode != Mode::Creative
            && personal(actor)
            && actor.station == Station::Pack
            && let Some(guarded) = actor.pack.guarded_click(slot, right)
        {
            return guarded;
        }
        cmd
    }

    pub(in crate::game_app) fn preview(&self, actor: &Explorer) -> Option<Pack> {
        if self.clicks.is_empty() || actor.station != Station::Pack || actor.mode == Mode::Creative
        {
            return None;
        }
        let mut shown = actor.pack.clone();
        for &(_, click) in &self.clicks {
            // Changes to either endpoint invalidate that speculative transfer.
            // The host checks the identical preconditions on the live stacks.
            shown.apply_guarded_click(click);
        }
        Some(shown)
    }

    /// The pending window belongs to the draw. The local slot, save and
    /// LAN visitors must still see the station at the last committed tick.
    pub(in crate::game_app) fn intent(
        &mut self,
        actor: &Explorer,
        command: Option<Command>,
        seq: u64,
    ) -> Option<bool> {
        if seq == 0 || !personal(actor) {
            return None;
        }
        let shown = self
            .window
            .map_or(actor.station == Station::Pack, |(_, open)| open);
        let open = match command {
            Some(Command::Inventory) if !shown => true,
            Some(Command::Close) if shown => {
                self.unprojected = seq;
                false
            }
            Some(click @ Command::PackClick { .. }) if shown => {
                // At capacity the host still receives the action. Let the
                // replicated pack catch up before showing more guesses.
                if self.clicks.len() < 16 {
                    self.clicks.push_back((seq, click));
                } else {
                    self.unprojected = seq;
                }
                return None;
            }
            Some(_) if shown => {
                self.unprojected = seq;
                return None;
            }
            _ => return None,
        };
        self.clicks.clear();
        self.window = Some((seq, open));
        #[cfg(feature = "interaction-trace")]
        crate::interaction::mark("predict", if open { 3 } else { 4 }, seq);
        Some(open)
    }

    pub(in crate::game_app) fn projected_station(&self, actor: &Explorer) -> Option<Station> {
        self.window
            .filter(|_| personal(actor))
            .map(|(_, open)| station(open))
    }

    /// Return whether the mouse and keyboard should change owners now.
    pub(super) fn submit(
        &mut self,
        actor: &mut Explorer,
        command: Option<Command>,
        seq: u64,
    ) -> bool {
        if let Some(open) = self.intent(actor, command, seq) {
            actor.station = station(open);
            return true;
        }
        false
    }

    /// Return true to discard queued gestures when the personal window
    /// was refused or replaced by a different interaction.
    pub(super) fn reconcile(&mut self, actor: &mut Explorer, through: u64) -> bool {
        let rejected = self.retire(actor, through);
        if let Some(shown) = self.projected_station(actor) {
            actor.station = shown;
        }
        rejected
    }

    pub(in crate::game_app) fn retire(&mut self, actor: &Explorer, through: u64) -> bool {
        if through >= self.unprojected {
            self.unprojected = 0;
        }
        if !self.waiting() {
            return false;
        }
        let eligible = personal(actor);
        if let Some((seq, open)) = self.window {
            if eligible && through < seq {
                return false;
            }
            self.window = None;
            let accepted = eligible && actor.station == station(open);
            #[cfg(feature = "interaction-trace")]
            crate::interaction::mark(
                if accepted { "confirm" } else { "rollback" },
                if open { 3 } else { 4 },
                seq,
            );
            if !accepted {
                self.clicks.clear();
                return true;
            }
        }
        if !self.clicks.is_empty()
            && (!eligible || actor.station != Station::Pack || actor.mode == Mode::Creative)
        {
            self.clicks.clear();
            return true;
        }
        // The last consumed gesture owns this snapshot's cursor. If the host
        // rejected it, never reinterpret a queued craft, drag or equipment
        // action using the new cursor.
        let mut last = None;
        while self.clicks.front().is_some_and(|&(seq, _)| seq <= through) {
            last = self.clicks.pop_front();
        }
        if let Some((
            _,
            Command::PackClick {
                slot,
                right,
                mut expected,
                mut cursor,
            },
        )) = last
        {
            Pack::transfer(&mut cursor, &mut expected, right);
            return !matches!(actor.pack.guarded_click(slot, right),
                Some(Command::PackClick { expected: got, cursor: carried, .. })
                    if got == expected && cursor == carried);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{Slot, Stack};

    #[test]
    fn private_window_never_changes_the_station_and_survives_a_delayed_older_tick() {
        let mut actor = Explorer::default();
        let mut pack = Personal::default();
        assert_eq!(pack.intent(&actor, Some(Command::Inventory), 1), Some(true));
        assert_eq!(pack.projected_station(&actor), Some(Station::Pack));
        assert_eq!(actor.station, Station::Closed);
        assert_eq!(pack.intent(&actor, Some(Command::Close), 2), Some(false));
        actor.station = Station::Pack;
        assert!(!pack.retire(&actor, 1));
        assert_eq!(pack.projected_station(&actor), Some(Station::Closed));
        assert_eq!(actor.station, Station::Pack);
        actor.station = Station::Closed;
        assert!(!pack.retire(&actor, 2));
        assert!(!pack.waiting());
        assert_eq!(pack.intent(&actor, Some(Command::Inventory), 3), Some(true));
        actor.vitals.health = 0;
        assert!(pack.retire(&actor, 3));
        assert!(pack.projected_station(&actor).is_none());
    }

    #[test]
    fn a_guarded_owner_click_can_follow_an_uncommitted_open() {
        let mut projection = Personal::default();
        let mut actor = Explorer::default();
        let item = Some(Stack::one(3));
        actor.pack.items.belt[1] = item;
        projection.intent(&actor, Some(Command::Inventory), 1);
        let take = actor.pack.guarded_click(Slot::Belt(1), false).unwrap();
        projection.intent(&actor, Some(take), 2);
        assert_eq!(actor.station, Station::Closed);
        assert_eq!(actor.pack.cursor, None);

        actor.station = Station::Pack;
        assert!(!projection.retire(&actor, 1));
        assert_eq!(projection.preview(&actor).unwrap().cursor, item);
        assert_eq!(actor.pack.items.belt[1], item);
        assert!(actor.pack.apply_guarded_click(take));
        assert!(!projection.retire(&actor, 2));
        assert_eq!(actor.pack.cursor, item);
        assert!(projection.preview(&actor).is_none());
    }

    #[test]
    fn newer_window_wins_until_its_own_ack() {
        let mut p = Personal::default();
        let mut actor = Explorer::default();
        assert!(p.submit(&mut actor, Some(Command::Inventory), 10));
        assert_eq!(actor.station, Station::Pack);
        assert!(p.submit(&mut actor, Some(Command::Close), 11));
        assert_eq!(actor.station, Station::Closed);
        actor.station = Station::Pack;
        assert!(!p.reconcile(&mut actor, 10));
        assert_eq!(actor.station, Station::Closed);
        assert!(p.submit(&mut actor, Some(Command::Inventory), 12));
        actor.station = Station::Closed;
        assert!(!p.reconcile(&mut actor, 11));
        assert_eq!(actor.station, Station::Pack);
        actor.station = Station::Closed;
        assert!(p.reconcile(&mut actor, 12));
        assert_eq!(actor.station, Station::Closed);
        assert!(!p.waiting());
    }

    #[test]
    fn shared_station_and_death_override_window_and_cancel_gestures() {
        let mut p = Personal::default();
        let mut actor = Explorer::default();
        assert!(!p.submit(&mut actor, Some(Command::Inventory), 0));
        assert!(p.submit(&mut actor, Some(Command::Inventory), 1));
        actor.station = Station::Chest([1, 2, 3]);
        assert!(p.reconcile(&mut actor, 0));
        assert!(!p.submit(&mut actor, Some(Command::Close), 2));
        assert_eq!(actor.station, Station::Chest([1, 2, 3]));
        let cmd = p.guard(&actor, Command::Click(Slot::Bag(0), false));
        assert!(matches!(cmd, Command::Click(..)));
        actor.station = Station::Closed;
        assert!(p.submit(&mut actor, Some(Command::Inventory), 3));
        actor.vitals.health = 0;
        actor.station = Station::Closed;
        assert!(p.reconcile(&mut actor, 2));
        assert!(!p.waiting());
    }

    #[test]
    fn dependent_clicks_are_render_only_and_retire_on_rejection() {
        let mut p = Personal::default();
        let mut actor = Explorer::default();
        actor.station = Station::Pack;
        let item = Some(Stack::one(3));
        actor.pack.items.belt[1] = item;
        actor.pack.items.bag[0] = None;
        let first = p.guard(&actor, Command::Click(Slot::Belt(1), false));
        p.submit(&mut actor, Some(first), 10);
        let shown = p.preview(&actor).unwrap();
        assert_eq!(shown.cursor, item);
        assert_eq!(actor.pack.cursor, None);
        let second = shown.guarded_click(Slot::Bag(0), false).unwrap();
        p.submit(&mut actor, Some(second), 11);
        let shown = p.preview(&actor).unwrap();
        assert_eq!(shown.items.bag[0], item);
        assert_eq!(shown.cursor, None);
        assert_eq!(actor.pack.items.belt[1], item);
        assert_eq!(actor.pack.items.bag[0], None);
        // The host rejected the first click. The second no longer has
        // a matching cursor and cannot create a second copy locally.
        assert!(p.reconcile(&mut actor, 10));
        assert_eq!(p.preview(&actor).unwrap().items.bag[0], None);
        assert!(p.reconcile(&mut actor, 11));
        assert!(p.preview(&actor).is_none());
    }

    #[test]
    fn failed_pickup_cancels_deferred_grid_click_but_keeps_close() {
        let mut input = super::super::input::PlayInput::default();
        let mut actor = Explorer::default();
        let mut p = Personal::default();
        actor.station = Station::Pack;
        actor.pack.items.belt[0] = Some(Stack::one(3));
        let take = p.guard(&actor, Command::Click(Slot::Belt(0), false));
        p.submit(&mut actor, Some(take), 10);
        input.inventory_action(Command::Click(Slot::Grid(0), false));
        input.inventory_action(Command::Close);
        assert!(p.waiting() && input.needs_inventory_ack());
        assert!(p.reconcile(&mut actor, 10));
        input.discard_gestures(true);
        assert!(matches!(input.next_command(), Some(Command::Close)));
        assert!(!input.inventory_pending());
    }

    #[test]
    fn grid_pickup_and_rapid_reopen_preserve_order_without_stale_guards() {
        let mut p = Personal::default();
        let mut actor = Explorer::default();
        actor.station = Station::Pack;
        let deposit = Command::Click(Slot::Belt(0), false);
        p.submit(&mut actor, Some(Command::Click(Slot::Grid(0), false)), 1);
        assert!(matches!(p.guard(&actor, deposit), Command::Click(..)));
        p.submit(&mut actor, Some(deposit), 2);
        assert!(!p.reconcile(&mut actor, 1));
        assert!(matches!(p.guard(&actor, deposit), Command::Click(..)));
        assert!(!p.reconcile(&mut actor, 2));
        assert!(matches!(
            p.guard(&actor, deposit),
            Command::PackClick { .. }
        ));
        assert!(p.submit(&mut actor, Some(Command::Close), 3));
        assert!(p.submit(&mut actor, Some(Command::Inventory), 4));
        assert!(matches!(p.guard(&actor, deposit), Command::Click(..)));
        assert!(!p.reconcile(&mut actor, 4));
        assert!(matches!(
            p.guard(&actor, deposit),
            Command::PackClick { .. }
        ));
    }

    #[test]
    fn accepted_clicks_rebase_and_scene_reset_drops_the_projection() {
        let mut p = Personal::default();
        let mut actor = Explorer::default();
        actor.station = Station::Pack;
        actor.pack.items.belt[0] = Some(Stack::one(3));
        actor.pack.items.bag[1] = None;
        let take = p.guard(&actor, Command::Click(Slot::Belt(0), false));
        p.submit(&mut actor, Some(take), 1);
        let place = p
            .preview(&actor)
            .unwrap()
            .guarded_click(Slot::Bag(1), false)
            .unwrap();
        p.submit(&mut actor, Some(place), 2);
        assert!(actor.pack.apply_guarded_click(take));
        assert!(!p.reconcile(&mut actor, 1));
        assert_eq!(p.preview(&actor).unwrap().items.bag[1], Some(Stack::one(3)));
        assert_eq!(actor.pack.items.bag[1], None);
        let old = std::mem::take(&mut p);
        assert!(old.waiting());
        assert!(!p.waiting());
        assert!(p.preview(&actor).is_none());
    }
}
