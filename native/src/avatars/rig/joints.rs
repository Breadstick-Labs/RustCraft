//! Motion families share one byte across all skins. Leave 33..39 and
//! 241..252 free until a new kernel genuinely needs a new articulation.
//! A mount flag selects the equine interpretation of the shared 26/27 hips.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Band {
    pub first: u8,
    pub last: u8,
    pub name: &'static str,
    pub sockets: &'static str,
}

impl Band {
    pub(crate) const fn id(self, offset: u8) -> u8 {
        assert!(offset <= self.last - self.first);
        self.first + offset
    }
}

macro_rules! registry {
    ($($name:ident: $from:literal..=$to:literal, $sockets:literal;)+)=>{
        $(pub(crate) const $name:Band=Band{
            first:$from,last:$to,name:stringify!($name),sockets:$sockets,
        };)+
        pub(crate) const ALL:&[Band]=&[$($name,)+];
    };
}
registry! {
    STRIDE: 0..=25, "hip & shoulder";
    MOUNT: 26..=32, "front/rear hip, knee, neck, tail";
    SWIMMER: 40..=43, "body, tail hinge, west/east fin";
    GLOW_SQUID: 44..=47, "mantle & eight arm roots";
    BEE: 48..=51, "thorax & folded wing";
    BALLOON: 52..=53, "harness & tentacle plane";
    PADDLE: 54..=55, "plastron edge";
    SNIFFER: 56..=58, "tripod & snout";
    HOP: 59..=61, "frog legs";
    SHULKER: 62..=64, "base, lid, head";
    BOW: 65..=79, "bow grip & nock";
    WATCH: 80..=95, "gaze & hips";
    HINGE: 96..=119, "rigid local pivot";
    MELEE: 120..=127, "chest, grip & offhand";
    RAIDER: 128..=139, "crossbow grip & nock";
    ELEMENTAL: 140..=159, "orbit & rod";
    CUBE: 160..=167, "feet & seam";
    WOLF: 168..=174, "neck, tail & legs";
    SNOW: 175..=179, "gaze & throwing arm";
    WOLF_REST: 180..=181, "seated torso & tail";
    FELINE: 182..=192, "hip, neck & tail";
    PARROT: 193..=201, "wing & shoulder";
    IRON_GUARD: 202..=208, "wrist & poppy";
    POLAR: 209..=215, "rearing pelvis";
    GOAT: 216..=221, "chest, head & legs";
    CRAWL: 222..=224, "leg root & segmented back";
    SQUID: 225..=240, "eight arm roots per look";
    BLADE: 253..=253, "held tool on right arm";
    GLOW: 254..=254, "fixed emissive";
    FIXED: 255..=255, "fixed body";
}

pub(crate) fn family(id: u8) -> Option<Band> {
    ALL.iter()
        .copied()
        .find(|g| (g.first..=g.last).contains(&id))
}

#[test]
fn rig_ids_and_shader_profiles_agree() {
    let shader = include_str!("../../voxel.wgsl");
    let mut claimed = [false; 256];
    for &group in ALL {
        let line = format!(
            "const RIG_{} = vec2({}u, {}u);",
            group.name, group.first, group.last
        );
        assert!(shader.lines().any(|s| s == line), "missing {line}");
        assert!(!group.sockets.is_empty());
        for id in group.first..=group.last {
            assert!(!std::mem::replace(&mut claimed[id as usize], true));
        }
    }
    for ornate in [false, true] {
        let catalog = crate::textures::mob::catalog(ornate);
        for skin in catalog.skins {
            if skin.name == "Dragon" {
                continue;
            }
            for part in catalog.boxes(skin.name) {
                assert!(
                    family(part[9]).is_some(),
                    "{}: unassigned motion {}",
                    skin.name,
                    part[9]
                );
            }
        }
    }
}
