//! A viewer may inspect the next withdrawal from a visible bundle. Neither
//! the contents list nor a nested item's private identifier leaves the host.
use super::*;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct BundleView(Vec<Next>);

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Next {
    // The outer stack is already in the window. Changing the contents rotates
    // its ticket, so a late tooltip cannot follow a different stack.
    outer: u64,
    stacks: u8,
    id: u16,
    variant: u16,
    count: u8,
}

// Every direct book rank has a public selector below 2048. A mixed
// book does not have a selector. Zero denotes Frost Walker I, so a
// generic book preview needs its own value in this window only.
const MIXED_BOOK: u16 = u16::MAX;

fn preview(item: Stack) -> Option<(u16, u16)> {
    if item.id != 403 {
        return Some(crate::creative::icon(item));
    }
    let spells = item.spells();
    let grade = if spells.names().count() == 1 {
        u16::try_from(spells.book_data()?).ok()?
    } else {
        MIXED_BOOK
    };
    Some((item.id, grade))
}

fn visible<'a>(
    actor: &'a Explorer,
    storage: Option<&'a [Option<Stack>]>,
) -> impl Iterator<Item = Stack> + 'a {
    let pack = &actor.pack;
    let craft = matches!(actor.station, Station::Pack | Station::Table(_));
    pack.items
        .belt
        .iter()
        .chain(&pack.items.bag)
        .chain(std::iter::once(&pack.cursor))
        .chain(std::iter::once(&actor.gear.offhand))
        .chain(pack.grid.slots.iter().filter(move |_| craft))
        .chain(storage.unwrap_or_default())
        .flatten()
        .copied()
        .filter(|s| s.is_bundle() && s.meta != 0)
}

impl Life {
    /// Supply the same window as the inventory view. Never scan nearby or
    /// closed chests, or follow a packed bundle inside another container.
    pub fn bundle_view(&self, actor: &Explorer, storage: Option<&[Option<Stack>]>) -> BundleView {
        if self.bundles.packed.is_empty()
            || matches!(actor.station, Station::Closed | Station::Sign(_))
        {
            return BundleView::default();
        }
        BundleView(
            visible(actor, storage)
                .filter_map(|outer| {
                    let items = self.bundles.contents(outer)?;
                    let &top = items.last()?;
                    let (id, variant) = preview(top)?;
                    Some(Next {
                        outer: outer.meta,
                        stacks: items.len() as u8,
                        id,
                        variant,
                        count: top.count,
                    })
                })
                .collect(),
        )
    }
}

impl BundleView {
    pub fn valid_for(&self, actor: &Explorer, storage: Option<&[Option<Stack>]>) -> bool {
        if matches!(actor.station, Station::Closed | Station::Sign(_)) {
            return self.0.is_empty();
        }
        let mut expected = visible(actor, storage);
        self.0.iter().all(|line| {
            let Some(bundle) = expected.next() else {
                return false;
            };
            let Some(kind) = crate::item(line.id) else {
                return false;
            };
            let Some(used) = bundle.bundle_weight() else {
                return false;
            };
            line.outer == bundle.meta
                && line.stacks != 0
                && (1..=kind.limit).contains(&line.count)
                && u16::from(line.stacks) + u16::from(line.count) <= u16::from(used) + 1
                && (crate::creative::valid_icon(line.id, line.variant)
                    || (line.id == 403 && line.variant == MIXED_BOOK))
        }) && expected.next().is_none()
    }

    /// Public item name, quantity and number of stacks left under this one.
    pub fn next_out(&self, bundle: Stack) -> Option<(String, u8, u8)> {
        if !bundle.is_bundle() || bundle.meta == 0 {
            return None;
        }
        let line = self.0.iter().find(|line| line.outer == bundle.meta)?;
        let sample = (line.id != 403 || line.variant != MIXED_BOOK)
            .then(|| crate::creative::resolve(line.id, line.variant))
            .filter(|s| s.valid() && !s.has_payload());
        let name = if let Some(item) = sample {
            crate::labels::name(Some(item))
        } else {
            crate::item(line.id)?.name.to_owned()
        };
        Some((name, line.count, line.stacks.checked_sub(1)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Dimension::Overworld;

    fn pack(life: &mut Life, bundle: &mut Stack, stack: Stack) {
        let mut item = Some(stack);
        life.bundles.insert(Overworld, bundle, &mut item).unwrap();
        assert!(item.is_none());
    }

    #[test]
    fn every_egg_keeps_its_species_in_the_bundle_preview() {
        let mut life = Life::default();
        let mut actor = Explorer {
            station: Station::Pack,
            ..Default::default()
        };
        let mut bundle = Stack::one(780);
        for (code, species) in crate::eggs::all()
            .map(|egg| (egg.meta, egg.name))
            .chain([(crate::eggs::DRAGON, "Ender Dragon")])
        {
            let egg = Stack {
                id: 383,
                meta: code.into(),
                count: 2,
            };
            pack(&mut life, &mut bundle, egg);
            actor.pack.cursor = Some(bundle);
            let mut view = life.bundle_view(&actor, None);
            assert!(view.valid_for(&actor, None));
            assert_eq!(
                view.next_out(bundle),
                Some((format!("{species} Spawn Egg"), 2, 0))
            );
            for invalid in [0, 193, u16::MAX] {
                view.0[0].variant = invalid;
                assert!(!view.valid_for(&actor, None));
            }
            assert_eq!(life.bundles.pop(Overworld, &mut bundle), Some(egg));
        }
    }

    #[test]
    fn previews_follow_the_visible_stack_and_exclude_private_inner_tickets() {
        let mut life = Life::default();
        let mut actor = Explorer {
            station: Station::Pack,
            ..Default::default()
        };
        let mut inner = Stack::one(783);
        let mut outer = Stack::one(780);
        let wool = Stack {
            id: 35,
            meta: 13,
            count: 5,
        };
        pack(&mut life, &mut inner, wool);
        pack(&mut life, &mut outer, Stack::one(4));
        pack(&mut life, &mut outer, inner);
        actor.pack.items.bag[0] = Some(outer);
        let view = life.bundle_view(&actor, None);
        assert!(view.valid_for(&actor, None));
        assert_eq!(
            view.next_out(outer),
            Some((crate::labels::name(Some(Stack::one(783))), 1, 1))
        );
        assert!(view.next_out(inner).is_none());
        assert_eq!(view.0[0].variant, 0);
        assert_eq!(view.0.len(), 1);
        assert!(
            life.bundle_view(&Explorer::default(), None)
                .next_out(outer)
                .is_none()
        );
        actor.pack.items.bag[0] = None;
        assert!(!view.valid_for(&actor, None));
        let chest = [Some(outer)];
        actor.station = Station::Chest([2, 112, 4]);
        assert!(
            life.bundle_view(&actor, Some(&chest))
                .valid_for(&actor, Some(&chest))
        );
        assert!(life.bundle_view(&actor, None).next_out(outer).is_none());
        actor.station = Station::Closed;
        assert!(life.bundle_view(&actor, Some(&chest)).0.is_empty());
        actor.station = Station::Pack;
        let next = life.bundles.pop(Overworld, &mut outer);
        assert!(view.next_out(outer).is_none());
        actor.pack.cursor = next;
        actor.pack.items.belt[0] = Some(outer);
        let mut changed = life.bundle_view(&actor, None);
        assert!(changed.valid_for(&actor, None));
        assert_eq!(
            changed.next_out(inner),
            Some((crate::labels::name(Some(Stack { count: 1, ..wool })), 5, 0))
        );
        assert_eq!(changed.next_out(outer).unwrap().1, 1);
        changed.0.swap(0, 1);
        assert!(!changed.valid_for(&actor, None));
        changed.0.swap(0, 1);
        let original = changed.0[0].variant;
        changed.0[0].variant = MIXED_BOOK;
        assert!(!changed.valid_for(&actor, None));
        changed.0[0].variant = original;
        changed.0[0].stacks = u8::MAX;
        assert!(!changed.valid_for(&actor, None));
    }
}
