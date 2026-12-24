//! One set of actor presets feeds both inspectors and their editable shots.
use super::*;
use rustcraft_survival::life::Entity;
use rustcraft_voxel::vehicles::VehicleView;

#[derive(Clone, Copy)]
enum Occupant {
    Empty,
    Player(Option<u16>, bool),
    Mob(&'static str, bool),
}
use Occupant::*;

const OPTIONS: &[(&str, Occupant)] = &[
    ("Empty", Empty),
    ("Player", Player(None, false)),
    ("Player with stick", Player(Some(280), false)),
    ("Player with iron pickaxe", Player(Some(257), false)),
    ("Player in iron armor", Player(None, true)),
    ("Armored player with pickaxe", Player(Some(257), true)),
    ("Chicken", Mob("Chicken", false)),
    ("Chick", Mob("Chicken", true)),
    ("Pig", Mob("Pig", false)),
    ("Piglet", Mob("Pig", true)),
    ("Wolf", Mob("Wolf", false)),
    ("Wolf pup", Mob("Wolf", true)),
    ("Calf", Mob("Cow", true)),
    ("Cow", Mob("Cow", false)),
    ("Sheep", Mob("Sheep", false)),
    ("Lamb", Mob("Sheep", true)),
    ("Blue sheep", Mob("Sheep dye 11", false)),
    ("Shorn sheep", Mob("Sheep shorn", false)),
    ("Mooshroom calf", Mob("Mooshroom", true)),
    ("Mooshroom", Mob("Mooshroom", false)),
    ("Villager", Mob("Villager", false)),
    (
        "Librarian",
        Mob("Villager biome Taiga job Librarian", false),
    ),
    ("Village child", Mob("Villager biome Snowy", true)),
    ("Zombie", Mob("Zombie", false)),
    ("Skeleton", Mob("Skeleton", false)),
    ("Bee", Mob("Bee", false)),
    ("Blaze", Mob("Blaze", false)),
    ("Bogged", Mob("Bogged", false)),
    ("Breeze", Mob("Breeze", false)),
    ("Cave spider", Mob("CaveSpider", false)),
    ("Cod", Mob("Cod", false)),
    ("Creeper", Mob("Creeper", false)),
    ("Enderman", Mob("Enderman", false)),
    ("Frog", Mob("Frog", false)),
    ("Ghast", Mob("Ghast", false)),
    ("Glow squid", Mob("GlowSquid", false)),
    ("Happy ghast", Mob("HappyGhast", false)),
    ("Horse", Mob("Horse", false)),
    ("Husk", Mob("Husk", false)),
    ("Magma cube", Mob("MagmaCube", false)),
    ("Pigman", Mob("Pigman", false)),
    ("Pufferfish", Mob("Pufferfish", false)),
    ("Salmon", Mob("Salmon", false)),
    ("Shulker", Mob("Shulker", false)),
    ("Silverfish", Mob("Silverfish", false)),
    ("Slime", Mob("Slime", false)),
    ("Sniffer", Mob("Sniffer", false)),
    ("Snow golem", Mob("SnowGolem", false)),
    ("Spider", Mob("Spider", false)),
    ("Squid", Mob("Squid", false)),
    ("Stray", Mob("Stray", false)),
    ("Tropical fish", Mob("TropicalFish", false)),
    ("Turtle", Mob("Turtle", false)),
    ("Charged creeper", Mob("ChargedCreeper", false)),
    ("Saddled pig", Mob("SaddledPig", false)),
];

pub(super) fn choices() -> impl Iterator<Item = &'static str> {
    OPTIONS.iter().map(|(label, _)| *label)
}

pub(super) fn allowed(kind: VehicleKind, seat: usize, choice: usize) -> bool {
    match OPTIONS.get(choice).map(|o| o.1) {
        Some(Empty) => true,
        Some(Player(..)) => seat < kind.seat_count(),
        Some(Mob(spec, young)) => {
            seat < kind.seat_count()
                && actors::Mob::parse(spec, young).is_ok_and(|m| m.body().can_ride_in(kind))
        }
        None => false,
    }
}

pub(super) fn valid(kind: VehicleKind, riders: [usize; 2]) -> bool {
    riders
        .iter()
        .enumerate()
        .all(|(i, &choice)| allowed(kind, i, choice))
}

pub(super) fn base(kind: VehicleKind, moving: bool) -> String {
    let (terrain, height) = if kind.boat() {
        ("fill -3 -1 -7 3 -1 7 Water", "-0.1")
    } else {
        ("fill 0 0 -7 0 0 7 Rail", "0.14")
    };
    let z = if moving { "-2+4*u" } else { "0" };
    format!(
        "film 1\nsize 960 540\nfps 30\nshot Passengers 100\nworld 16427 805 69 -660 2\nstage meadow 10 10\n{terrain}\nvehicle ride {}\npose ride 0,{height},{z} | 0,0\ncamera 3,2,4 | 0,0.65,{z} | 45\n",
        kind.item()
    )
}

pub(super) fn actor(choice: usize, seat: usize) -> String {
    let name = format!("rider{seat}");
    let line = match OPTIONS[choice].1 {
        Empty => return String::new(),
        Player(held, armored) => {
            let mut line = format!("player {name} keeper");
            if armored {
                line.push_str(&format!("\nwear {name} 306 307 308 309"));
            }
            if let Some(id) = held {
                line.push_str(&format!("\nhold {name} {id}"));
            }
            line
        }
        Mob(spec, young) => format!("{} {name} {spec}", if young { "young" } else { "mob" }),
    };
    format!("{line}\nboard {name} ride {seat}\n")
}

pub(super) fn stage(life: &mut Life, peers: &mut Vec<Peer>, kind: VehicleKind, controls: Controls) {
    let view = VehicleView {
        id: 1,
        kind,
        at: FEET.to_array(),
        yaw: 0.,
    };
    let mut state = 0x40;
    for (i, &choice) in controls.riders.iter().enumerate() {
        if !allowed(kind, i, choice) {
            continue;
        }
        let Some(feet) = view.seat(i) else { continue };
        let id = i as u64 + 2;
        match OPTIONS[choice].1 {
            Empty => continue,
            Player(item, armored) => {
                let mut peer = explorer(Stack::one(item.unwrap_or(280)), Controls::default());
                peer.held = item.map(Stack::one);
                if armored {
                    peer.armor = [306, 307, 308, 309];
                }
                peer.feet = feet;
                peer.yaw = std::f32::consts::PI;
                peer.name = format!("rider{i}");
                peers.push(peer);
            }
            Mob(spec, young) => {
                let mob = actors::Mob::parse(spec, young).expect("tested rider preset");
                life.entities
                    .push(Entity::staged(id, feet, mob.body(), mob.fleece()));
            }
        }
        state = if i == 0 {
            0x41
        } else if state == 0x41 {
            0x42
        } else {
            0x43
        };
    }
    if controls.rowing && kind.boat() && matches!(state, 0x41 | 0x42) {
        state |= 0x30;
    }
    life.entities.insert(
        0,
        Entity::staged(
            view.id,
            view.at,
            Body::Vehicle(kind, view.yaw),
            state | 0x80,
        ),
    );
}
