use super::*;
use crate::encounter::{RaidView, View};

fn meter(l: &Life, w: &World) -> RaidView {
    l.encounter_view(w, WATCH, &Explorer::default())
        .raid
        .unwrap()
}

fn fraction(view: RaidView, expected: f32) {
    assert!((view.fraction() - expected).abs() < 0.00002, "{view:?}");
}

#[test]
fn the_countdown_is_visible_only_at_the_nearby_village() {
    let (mut life, mut world) = start(Difficulty::Easy, 1);
    advance(&mut life, &mut world, 150);
    let mut player = Explorer {
        mode: crate::progress::Mode::Creative,
        ..Default::default()
    };
    let visible = |feet| life.encounter_view(&world, feet, &player).raid;
    assert!(visible([96., 116., 0.]).is_none());
    assert!(visible([95., 116., 0.]).is_some());
    assert!(visible([0., 212., 0.]).is_none());
    assert!(visible([-95.1, 116., 0.]).is_none());
    let view = visible([95.9, 116., 0.]).unwrap();
    fraction(view, 0.5);
    assert_eq!(
        serde_json::to_value(view).unwrap(),
        serde_json::json!({"Ongoing":32767})
    );
    player.vitals.health = 0;
    assert!(life.encounter_view(&world, WATCH, &player).raid.is_none());
    let unloaded = World::new(world.seed());
    assert!(
        life.encounter_view(&unloaded, WATCH, &Explorer::default())
            .raid
            .is_none()
    );
    assert_eq!(unloaded.loaded_count(), 0);
    life.rules.difficulty = Difficulty::Peaceful;
    assert!(
        life.encounter_view(&world, WATCH, &Explorer::default())
            .raid
            .is_none()
    );
}

#[test]
fn progress_tracks_the_countdown_then_live_health_and_freezes_on_defeat() {
    let (mut l, mut w) = start(Difficulty::Easy, 1);
    let before = w.loaded_count();
    fraction(meter(&l, &w), 0.);
    advance(&mut l, &mut w, 1);
    fraction(meter(&l, &w), 1. / 300.);
    advance(&mut l, &mut w, 298);
    fraction(meter(&l, &w), 299. / 300.);
    advance(&mut l, &mut w, 1);
    assert_eq!(meter(&l, &w), RaidView::Ongoing(u16::MAX));
    let max = l.raids.0[0].total_health as f32;
    l.entities.truncate(3);
    l.entities[1].health = 12;
    assert!(matches!(meter(&l, &w), RaidView::TwoLeft(_)));
    fraction(meter(&l, &w), 36. / max);
    l.entities[2].health = 0;
    assert!(matches!(meter(&l, &w), RaidView::OneLeft(_)));
    fraction(meter(&l, &w), 12. / max);
    w.set(0, 116, 0, Block::Air);
    advance(&mut l, &mut w, 1);
    clear(&mut l);
    let mut l = reload(&l);
    advance(&mut l, &mut w, 599);
    let last = meter(&l, &w);
    assert!(matches!(last, RaidView::Defeat(_)));
    fraction(last, 12. / max);
    advance(&mut l, &mut w, 1);
    assert!(
        l.encounter_view(&w, WATCH, &Explorer::default())
            .raid
            .is_none()
    );
    assert_eq!(before, w.loaded_count());
}

#[test]
fn waves_restart_at_zero_and_victory_expires_even_after_reload() {
    let (mut l, mut w) = start(Difficulty::Easy, 1);
    for wave in 1..=3 {
        advance(&mut l, &mut w, 300);
        assert_eq!(l.raids.0[0].wave, wave);
        assert_eq!(meter(&l, &w), RaidView::Ongoing(u16::MAX));
        clear(&mut l);
        advance(&mut l, &mut w, 1);
        assert_eq!(meter(&l, &w), RaidView::Ongoing(0));
    }
    advance(&mut l, &mut w, 39);
    assert_eq!(meter(&l, &w), RaidView::Victory);
    let mut l = reload(&l);
    advance(&mut l, &mut w, 599);
    assert_eq!(meter(&l, &w), RaidView::Victory);
    advance(&mut l, &mut w, 1);
    assert!(
        l.encounter_view(&w, WATCH, &Explorer::default())
            .raid
            .is_none()
    );
}

#[test]
fn overlapping_events_show_the_nearest_loaded_event_and_no_roster() {
    let (mut l, mut w) = start(Difficulty::Easy, 1);
    advance(&mut l, &mut w, 150);
    l.raids.0.push(Raid {
        center: [160, 116, 0],
        cooldown: 225,
        groups: 5,
        level: 1,
        ..Default::default()
    });
    let l = reload(&l);
    let view = |w: &World, x| l.encounter_view(w, [x, 116., 0.], &Explorer::default());
    fraction(view(&w, 85.).raid.unwrap(), 0.5);
    platform(&mut w, 10, 0, Block::Stone);
    fraction(view(&w, 85.).raid.unwrap(), 0.25);
    fraction(view(&w, 75.).raid.unwrap(), 0.5);
    let mut json = serde_json::to_value(view(&w, 85.)).unwrap();
    let copy: View = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(copy.raid, view(&w, 85.).raid);
    for value in [
        serde_json::json!({"Ongoing":65536}),
        serde_json::json!({"Unknown":0}),
    ] {
        json["raid"] = value;
        assert!(serde_json::from_value::<View>(json.clone()).is_err());
    }
    json.as_object_mut().unwrap().remove("raid");
    assert!(serde_json::from_value::<View>(json).unwrap().raid.is_none());
}
