use super::*;
use Dimension::{Nether, Overworld};
use rustcraft_survival::{
    Stack,
    life::{Body, Creature, Manuscript},
};
use rustcraft_voxel::Block;

const AIM: Aim = Aim {
    feet: [0.5, 116., 0.5],
    direction: [0., 0., -1.],
    hit: None,
    slot: 0,
    can_place: false,
};

fn write(expected: u64, letter: char) -> Command {
    let mut text = ['\0'; 32];
    text[0] = letter;
    Command::WriteBook {
        slot: 0,
        expected,
        revision: u32::from(expected != 0),
        page: 0,
        text,
    }
}

fn draft(life: &mut Life, world: &mut World, actor: &mut Explorer) -> Stack {
    actor.pack.items.belt[0] = Some(Stack::one(386));
    life.act(world, actor, AIM, false, Some(write(0, 'A')));
    let book = actor.pack.items.belt[0].take().unwrap();
    assert_ne!(book.meta, 0);
    book
}

fn held(life: &Life, actor: &Explorer, player: &Player) -> Manuscript {
    life.book_view(actor, player).held.unwrap()
}

fn received(sim: &Simulation, id: Id) -> Result<Manuscript> {
    let frame = sim.frame(&id, &mut Baseline::default())?;
    let decoded = hopper_tests::decode(&frame)?.unwrap();
    Ok(decoded.explorer.books.held.unwrap())
}

#[test]
fn active_and_parked_drafts_follow_a_first_tame_and_an_older_save() -> Result<()> {
    for old_save in [false, true] {
        let mut slot = SlotState {
            world: &mut World::with_generator(71, Generator::CURRENT),
            life: &mut Life::default(),
            player: &mut Player::new(71),
            explorer: &mut Explorer::default(),
            parked: &mut BTreeMap::from([(
                Nether,
                World::with_generator(71, Nether.generator_for(Generator::CURRENT)),
            )]),
            other_life: &mut BTreeMap::from([(Nether, Life::default())]),
        };
        slot.player.relocate(AIM.feet);
        slot.player.yaw = 0.;
        slot.explorer.journey.dimension = Nether;
        let parked = slot.other_life.get_mut(&Nether).unwrap();
        let away = draft(parked, slot.parked.get_mut(&Nether).unwrap(), slot.explorer);
        parked.drop_stack(AIM.feet, away);
        slot.explorer.journey.dimension = Overworld;
        let home = draft(slot.life, slot.world, slot.explorer);
        slot.explorer.pack.items.belt[0] = Some(home);
        if old_save {
            // Previously the first tame changed only the player's number.
            slot.explorer.owner = 717;
            *slot.explorer = serde_json::from_slice(&serde_json::to_vec(slot.explorer)?)?;
            *slot.life = serde_json::from_slice(&serde_json::to_vec(slot.life)?)?;
            *slot.other_life = serde_json::from_slice(&serde_json::to_vec(slot.other_life)?)?;
        }
        slot.explorer.journey.set_home(Generator::CURRENT);
        let mut driver = slot.open()?;
        if !old_save {
            assert_eq!(slot.explorer.owner, 0);
            for x in -2..=2 {
                for z in -4..=1 {
                    slot.world.set(x, 115, z, Block::Stone);
                    for y in 116..=119 {
                        slot.world.set(x, y, z, Block::Air);
                    }
                }
            }
            slot.life.rules.spawn_animals = false;
            slot.life.rules.spawn_monsters = false;
            slot.life
                .entity([0.5, 116., -1.5], Body::Creature(Creature::Wolf), 8);
            slot.explorer.pack.items.belt[1] = Some(Stack::one(352));
            // The first tick and first wolf both have ID 1, a successful roll.
            driver.submit(Input {
                slot: 1,
                pitch: -0.52,
                command: Some(Command::Use),
                ..Default::default()
            })?;
            slot.advance(&mut driver);
            assert_ne!(slot.explorer.owner, 0);
        }
        slot.player.slot = 0;
        assert!(held(slot.life, slot.explorer, slot.player).editable);
        slot.life.act(
            slot.world,
            slot.explorer,
            AIM,
            false,
            Some(write(home.meta, 'B')),
        );
        assert_eq!(held(slot.life, slot.explorer, slot.player).pages, ["B"]);
        let parked = &slot.other_life[&Nether];
        assert_eq!(parked.time, 0);
        let mut reader = slot.explorer.clone();
        reader.journey.dimension = Nether;
        reader.pack.items.belt[0] = Some(away);
        assert!(held(parked, &reader, slot.player).editable);
        rustcraft_survival::migration::validate_world(
            Overworld,
            slot.life,
            slot.other_life,
            [&*slot.explorer].into_iter(),
        )?;
    }
    Ok(())
}

#[test]
fn a_guest_cannot_edit_or_sign_the_local_authors_old_draft() -> Result<()> {
    let mut slot = SlotState {
        world: &mut World::with_generator(71, Generator::CURRENT),
        life: &mut Life::default(),
        player: &mut Player::new(71),
        explorer: &mut Explorer::default(),
        parked: &mut BTreeMap::new(),
        other_life: &mut BTreeMap::new(),
    };
    let book = draft(slot.life, slot.world, slot.explorer);
    slot.explorer.owner = 717;
    slot.explorer.journey.set_home(Generator::CURRENT);
    slot.explorer.set_book_author("Host");
    let mut other = Explorer::default();
    other.owner = 1;
    let guest_book = draft(slot.life, slot.world, &mut other);
    slot.explorer.pack.items.belt[0] = Some(guest_book);
    slot.explorer.pack.items.belt[1] = Some(book);
    let mut driver = slot.open()?;
    assert!(!held(slot.life, slot.explorer, slot.player).editable);
    slot.explorer.pack.items.belt.swap(0, 1);
    let sim = &mut driver.local.simulation;
    slot.exchange(sim, Overworld);
    let guest = [5; 32];
    sim.admit_guest(guest, "Guest".into(), 2)?;
    let loan = sim.explorers.get_mut(&OWNER).unwrap().pack.items.belt[0].take();
    sim.explorers.get_mut(&guest).unwrap().pack.items.belt[0] = loan;
    let sign = Command::SignBook {
        slot: 0,
        expected: book.meta,
        revision: 1,
        title: ['X'; 15],
    };
    for command in [write(book.meta, 'X'), sign] {
        sim.input(
            &guest,
            Input {
                command: Some(command),
                ..Default::default()
            },
        )?;
        sim.advance();
    }
    let read = received(sim, guest)?;
    assert!(!read.editable);
    assert_eq!(read.pages, ["A"]);
    assert!(read.signature.is_none());
    let returned = sim.explorers.get_mut(&guest).unwrap().pack.items.belt[0].take();
    sim.explorers.get_mut(&OWNER).unwrap().pack.items.belt[0] = returned;
    assert!(received(sim, OWNER)?.editable);
    sim.input(
        &OWNER,
        Input {
            command: Some(sign),
            ..Default::default()
        },
    )?;
    sim.advance();
    let signed = received(sim, OWNER)?;
    assert_eq!(signed.signature.unwrap().author, "Host");
    assert_eq!(signed.pages, ["A"]);
    Ok(())
}
