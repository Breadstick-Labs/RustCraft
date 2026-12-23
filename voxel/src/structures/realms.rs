//! Local coordinates are measured from the floor (sea level for the wreck).
//! All ornament and damage decisions depend on the site, never the visiting column.
use super::{Brush, Kind};
use crate::Block;

mod islands;
mod nether;
mod ocean;

pub(super) fn build(b: &mut Brush, kind: Kind) {
    match kind {
        Kind::BastionRemnant => nether::bastion(b),
        Kind::NetherFossil => nether::fossil(b),
        Kind::RuinedPortal | Kind::NetherRuinedPortal => {
            nether::portal(b, kind == Kind::NetherRuinedPortal)
        }
        Kind::EndCity => islands::city(b),
        Kind::EndGateway => islands::gateway(b),
        Kind::Shipwreck => ocean::wreck(b),
        Kind::OceanMonument => ocean::monument(b),
        Kind::WarmOceanRuins | Kind::ColdOceanRuins => {
            ocean::ruins(b, kind == Kind::WarmOceanRuins)
        }
        Kind::BuriedTreasure => ocean::cache(b),
        _ => unreachable!("not a realm structure"),
    }
}

#[cfg(test)]
mod tests;
