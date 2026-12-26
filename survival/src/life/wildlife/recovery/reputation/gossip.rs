//! A resident hears a sample of a neighbor's opinions. Each retelling
//! weakens the story and never adds to a stronger firsthand impression.
use super::*;

#[derive(Clone, Copy)]
enum Topic {
    Cure,
    Trade,
    Injury,
    Death,
}

impl Recovery {
    pub(in crate::life::wildlife) fn share_news(
        &mut self,
        speaker: u64,
        listener: u64,
        now: u64,
        key: u64,
    ) {
        let Some(customers) = self.opinions.get(&speaker) else {
            return;
        };
        let mut stories = Vec::new();
        let mut weight = 0;
        for (&owner, opinion) in customers {
            let o = opinion.aged(now);
            for (topic, strength, loss, scale) in [
                (Topic::Cure, o.thanks, 5, 1),
                (Topic::Trade, o.trade, 20, 1),
                (Topic::Injury, o.hurt, 20, 1),
                (Topic::Death, o.killing, 10, 5),
            ] {
                if strength != 0 {
                    weight += u64::from(strength) * scale;
                    stories.push((weight, owner, topic, strength.saturating_sub(loss)));
                }
            }
        }
        if weight == 0 {
            return;
        }
        // Draw with replacement by absolute reputation. The permanent part
        // can be picked but it never transfers, so leave its interval empty.
        if let Some(owners) = self.grateful.get(&speaker) {
            weight += owners.len() as u64 * GRATITUDE as u64;
        }
        for i in 1..=10 {
            let draw = mix(key.wrapping_add(i)) % weight;
            let index = stories.partition_point(|s| s.0 <= draw);
            let Some(&(_, owner, topic, amount)) = stories.get(index) else {
                continue;
            };
            if amount < 2 {
                continue;
            }
            let heard = self.remember(listener, owner, now);
            let value = match topic {
                Topic::Cure => &mut heard.thanks,
                Topic::Trade => &mut heard.trade,
                Topic::Injury => &mut heard.hurt,
                Topic::Death => &mut heard.killing,
            };
            *value = (*value).max(amount);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_cure_does_not_start_a_fresh_bonus_or_survive_id_reuse() {
        let recovery = serde_json::from_value(serde_json::json!({
            "patients":{}, "grateful":{"1":[0]}, "dizzy":{}, "cages":[],
            "opinions":{"1":{"0":{"since":0,"trade":2,"hurt":0,"killing":0}}}
        }))
        .unwrap();
        let mut life = Life {
            recovery,
            ..Life::default()
        };
        life.recovery.assign_solo_owner(17);
        assert_eq!(life.recovery.reputation(1, 0, 0), 0);
        assert_eq!(life.recovery.reputation(1, 17, 0), 102);
        assert_eq!(life.recovery.reputation(1, 17, DAY), 100);
        life.entity([0.5, 116., 0.5], Body::Creature(Creature::Villager), 20);
        assert_eq!(life.recovery.reputation(1, 17, DAY), 0);
    }

    #[test]
    fn two_rescuers_keep_independent_memories_after_reinfection() {
        let mut r = Recovery::default();
        r.thank(1, 0, 20);
        r.assign_solo_owner(8);
        r.thank(1, 9, DAY + 20);
        r.thank(1, 8, 6 * DAY + 20);
        let r: Recovery = serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        assert_eq!(r.reputation(1, 8, 6 * DAY + 20), 125);
        assert_eq!(r.reputation(1, 9, 6 * DAY + 20), 120);
        assert_eq!(r.reputation(1, 0, 6 * DAY + 20), 0);
        assert_eq!(r.reputation(1, 8, 7 * DAY + 19), 125);
        assert_eq!(r.reputation(1, 8, 7 * DAY + 20), 124);
        assert_eq!(r.reputation(1, 8, 29 * DAY + 20), 102);
        assert_eq!(r.reputation(1, 8, 30 * DAY + 20), 100);
        assert_eq!(r.reputation(1, 9, 30 * DAY + 20), 100);
    }

    #[test]
    fn a_cure_can_be_missed_but_can_never_make_a_listener_permanently_grateful() {
        let mut r = Recovery::default();
        r.thank(1, 42, 0);
        let mut passed = 0;
        for key in 0..10_000 {
            r.share_news(1, 2, 0, key);
            let points = r.reputation(2, 42, 0);
            assert!(matches!(points, 0 | 20));
            passed += usize::from(points == 20);
            r.forget_customer_history(2);
        }
        // Ten draws, each with a 25/125 chance of passing the story on.
        assert!((8600..=9200).contains(&passed), "{passed}");
        for key in 0..40 {
            r.share_news(1, 2, 0, key);
            r.share_news(2, 3, 0, key);
            r.share_news(3, 1, 0, key);
        }
        assert_eq!(r.reputation(1, 42, 0), 125);
        assert_eq!(r.reputation(2, 42, 0), 20);
        assert_eq!(r.reputation(3, 42, 0), 15);
        assert_eq!(r.reputation(2, 42, DAY), 19);
        assert_eq!(r.reputation(2, 42, 19 * DAY), 0);
        assert!(!r.grateful(2, 42));
        r.share_news(1, 2, 19 * DAY, 71);
        assert_eq!(r.reputation(2, 42, 19 * DAY), 0);
    }

    #[test]
    fn reports_preserve_customer_and_topic_without_adding_or_erasing_stronger_evidence() {
        let mut r = Recovery::default();
        r.remember(1, 8, 0).trade = 25;
        r.remember(1, 9, 0).hurt = 25;
        r.remember(1, 10, 0).killing = 25;
        r.remember(1, 11, 0).hurt = 25;
        r.remember(2, 11, 0).hurt = 50;
        for key in 0..100 {
            r.share_news(1, 2, 0, key);
        }
        assert_eq!(r.reputation(2, 8, 0), 5);
        assert_eq!(r.reputation(2, 9, 0), -5);
        assert_eq!(r.reputation(2, 10, 0), -75);
        assert_eq!(r.reputation(2, 11, 0), -50);
    }
}
