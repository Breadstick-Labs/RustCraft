//! A moving program is keyed by the vehicle ticket, never by a rail coordinate.
//! Only authenticated edits arm a cart. Saved settings cannot run on import.
use super::*;
use rustcraft_voxel::vehicles::VehicleKind;

#[derive(Clone, Copy, Debug)]
pub(super) enum CartEdit {
    Inspect,
    Clear,
    Set(Effect),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CartProgram {
    effect: Effect,
    success: bool,
    #[serde(skip)]
    armed: bool,
}

pub(super) fn restore<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<u64, CartProgram>, D::Error> {
    let mut records = BTreeMap::new();
    for (id, program) in Vec::<(u64, CartProgram)>::deserialize(d)? {
        if id == 0 || records.len() >= MAX_COMMANDS || records.insert(id, program).is_some() {
            return Err(serde::de::Error::custom("Invalid command cart record"));
        }
    }
    Ok(records)
}

/// Sent to the operator who inspected the cart. It contains no executable
/// input and cannot be used to configure a different vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartStatus {
    effect: Option<Effect>,
    armed: bool,
    success: bool,
}

impl std::fmt::Display for CartStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.effect {
            None => f.write_str("Empty command minecart"),
            Some(effect) => write!(
                f,
                "Command minecart · {effect:?} · {} · output {}",
                if self.armed { "armed" } else { "dormant" },
                u8::from(self.success)
            ),
        }
    }
}

impl Logic {
    pub(in crate::life) fn cart_status(&self, id: u64) -> CartStatus {
        let program = self.carts.get(&id);
        CartStatus {
            effect: program.map(|p| p.effect),
            armed: program.is_some_and(|p| p.armed),
            success: program.is_some_and(|p| p.success),
        }
    }

    pub(in crate::life) fn forget_cart(&mut self, id: u64) {
        self.carts.remove(&id);
    }

    pub(in crate::life) fn cart_output(&self, id: u64) -> u8 {
        u8::from(self.carts.get(&id).is_some_and(|program| program.success))
    }
}

impl Life {
    pub(super) fn edit_cart(
        &mut self,
        w: &mut World,
        player: &Player,
        edit: CartEdit,
    ) -> Result<String, &'static str> {
        let eye = player.eye().to_array();
        let look = player.forward().to_array();
        let reach = player
            .target(w)
            .and_then(|hit| {
                rustcraft_voxel::player::surface_distance(w, hit.cell.to_array(), eye, look)
            })
            .unwrap_or(5.)
            .min(5.);
        let id = self
            .fleet
            .target(eye, look, reach)
            .filter(|v| v.kind == VehicleKind::CommandCart)
            .ok_or("Aim at a command minecart")?
            .id;
        let carts = &mut self.logic.carts;
        // A partial world import may omit a vehicle while retaining its old
        // settings. Discard those records before counting controller slots.
        if !carts.is_empty() {
            let live: BTreeSet<_> = self
                .fleet
                .views()
                .filter(|v| v.kind == VehicleKind::CommandCart)
                .map(|v| v.id)
                .collect();
            carts.retain(|key, _| live.contains(key));
        }
        match edit {
            CartEdit::Clear => {
                carts.remove(&id);
                Ok("Cleared command minecart".into())
            }
            CartEdit::Set(effect) => {
                if carts.len() >= MAX_COMMANDS && !carts.contains_key(&id) {
                    return Err("Clear an existing command minecart first");
                }
                carts.insert(
                    id,
                    CartProgram {
                        effect,
                        success: false,
                        armed: true,
                    },
                );
                Ok(format!(
                    "Armed command minecart for {effect:?} on powered activator rails"
                ))
            }
            CartEdit::Inspect => Ok(self.logic.cart_status(id).to_string()),
        }
    }

    pub(in crate::life) fn step_activators(&mut self, w: &World, players: &[Point]) {
        let mut effect = None;
        self.fleet.dispatch_activators(w, players, |id| {
            if let Some(program) = self.logic.carts.get_mut(&id)
                && program.armed
            {
                program.success = true;
                effect = Some(program.effect);
            }
        });
        // Both allowed commands set the clock. When multiple carts are due on
        // the same tick, the final one in stable fleet order determines the hour.
        if let Some(effect) = effect {
            self.set_world_time(effect.hour());
        }
    }
}

#[test]
fn command_cart_programs_reject_unbounded_duplicated_or_untyped_records() {
    let record = serde_json::json!([1,{"effect":"Day","success":false}]);
    let parse = |entries: serde_json::Value| {
        serde_json::from_value::<Logic>(
            serde_json::json!({"programs":[],"piece":[],"carts":entries}),
        )
    };
    let restored = parse(serde_json::json!([record])).unwrap();
    assert!(!restored.carts[&1].armed);
    assert!(parse(serde_json::json!([record, record])).is_err());
    assert!(parse(serde_json::json!([[0,{"effect":"Day","success":false}]])).is_err());
    assert!(parse(serde_json::json!([[4,{"effect":"/give all","success":true}]])).is_err());
    assert!(
        parse(serde_json::json!([[3,{"effect":"Night","success":true,"armed":true}]])).is_err()
    );
    let too_many = (1..=MAX_COMMANDS + 1)
        .map(|i| serde_json::json!([i,{"effect":"Night","success":false}]))
        .collect();
    assert!(parse(serde_json::Value::Array(too_many)).is_err());
}
