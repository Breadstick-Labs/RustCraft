//! One set of actor presets feeds both inspectors and their editable shots.
use super::*;
use rustcraft_survival::life::{ActorView, Creature};
use rustcraft_voxel::vehicles::VehicleView;

#[derive(Clone, Copy)]
enum Occupant {
    Empty,
    Player(Option<u16>, bool),
    Mob(&'static str, bool),
}
use Occupant::*;

// Keep the existing variant and equipment presets. Fill in the rest
// from the same species registry that powers the actor inspector.
static OPTIONS: std::sync::LazyLock<Vec<(&str, Occupant)>> = std::sync::LazyLock::new(|| {
    let mut options = vec![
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
        ("Charged creeper", Mob("ChargedCreeper", false)),
        ("Saddled pig", Mob("SaddledPig", false)),
    ];
    for &kind in Creature::ALL {
        let name = kind.symbol();
        if !options
            .iter()
            .any(|(_, entry)| matches!(entry, Mob(spec, false) if *spec == name))
        {
            options.push((kind.species().name, Mob(name, false)));
        }
    }
    options
});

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

pub(super) fn stage(
    subjects: &mut Vec<ActorView>,
    peers: &mut Vec<Peer>,
    kind: VehicleKind,
    controls: Controls,
) {
    let view = VehicleView {
        id: 1,
        kind,
        at: FEET.to_array(),
        yaw: 0.,
    };
    use rustcraft_voxel::vehicles::{RideState, Seats};
    let mut seats = Seats::default();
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
                let mut actor = ActorView::staged(
                    id,
                    feet,
                    mob.body(),
                    rustcraft_survival::life::Form::Natural,
                );
                mob.configure(&mut actor, 0);
                subjects.push(actor);
            }
        }
        if i == 0 {
            seats.front = true;
        } else {
            seats.rear = true;
        }
    }
    let mut hull = ActorView::staged(
        view.id,
        view.at,
        Body::Vehicle(kind, view.yaw),
        rustcraft_survival::life::Form::Natural,
    );
    hull.stage_ride(RideState::staged(kind, seats, controls.rowing));
    subjects.insert(0, hull);
}
