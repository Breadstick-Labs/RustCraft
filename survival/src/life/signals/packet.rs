//! Postcard carries the core body followed only by the facts on display.
//! The tags live at this boundary. No hidden age bits, equipment flags
//! or out-of-band baseline are needed to interpret the next snapshot.
use super::{ActorView, Body, Detail, Form, Heading, MobKit, MobSignal, Point, Posture};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, SeqAccess, Visitor},
    ser::SerializeSeq,
};
use std::fmt;

#[derive(Serialize, Deserialize)]
enum Field {
    Form(Form),
    Equipment(MobKit),
    Signal(MobSignal),
    Posture(Posture),
    Detail(Detail),
    Heading(Heading),
    Bonded,
    Burning,
    Flight(u32),
}

impl Serialize for ActorView {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        if out.is_human_readable() {
            return Self::serialize(self, out);
        }
        let pose = self.pose;
        let fields = [
            (self.form != Form::Natural).then_some(Field::Form(self.form)),
            (self.kit != MobKit::default()).then_some(Field::Equipment(self.kit)),
            (pose.signal != MobSignal::Rest).then_some(Field::Signal(pose.signal)),
            (pose.posture != Posture::Normal).then_some(Field::Posture(pose.posture)),
            (pose.detail != Detail::None).then_some(Field::Detail(pose.detail)),
            pose.heading.map(Field::Heading),
            pose.bonded.then_some(Field::Bonded),
            pose.burning.then_some(Field::Burning),
            (self.flight != 0).then_some(Field::Flight(self.flight)),
        ];
        let mut seq = out.serialize_seq(Some(1 + fields.iter().flatten().count()))?;
        seq.serialize_element(&(self.id, self.at, self.body, self.health))?;
        for field in fields.iter().flatten() {
            seq.serialize_element(field)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for ActorView {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if d.is_human_readable() {
            return Self::deserialize(d);
        }
        d.deserialize_seq(Snapshot)
    }
}

struct Snapshot;

impl<'de> Visitor<'de> for Snapshot {
    type Value = ActorView;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an actor body and its visible attributes")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<ActorView, A::Error> {
        let (id, at, body, health) = seq
            .next_element::<(u64, Point, Body, u16)>()?
            .ok_or_else(|| A::Error::custom("missing visible actor"))?;
        let mut view = ActorView::staged(id, at, body, Form::Natural);
        view.health = health;
        // No allocation from the incoming length. Each accepted tag fills
        // one empty field, bounding both the input and the cost of decoding.
        while let Some(field) = seq.next_element()? {
            let unique = match field {
                Field::Form(v) => assign(&mut view.actor.form, v),
                Field::Equipment(v) => assign(&mut view.actor.kit, v),
                Field::Signal(v) => assign(&mut view.pose.signal, v),
                Field::Posture(v) => assign(&mut view.pose.posture, v),
                Field::Detail(v) => assign(&mut view.pose.detail, v),
                Field::Heading(v) => assign(&mut view.pose.heading, Some(v)),
                Field::Bonded => assign(&mut view.pose.bonded, true),
                Field::Burning => assign(&mut view.pose.burning, true),
                Field::Flight(v) => assign(&mut view.flight, v),
            };
            if !unique {
                return Err(A::Error::custom("ambiguous visible actor attribute"));
            }
        }
        Ok(view)
    }
}

fn assign<T: Default + PartialEq>(field: &mut T, value: T) -> bool {
    if *field != T::default() || value == T::default() {
        return false;
    }
    *field = value;
    true
}
