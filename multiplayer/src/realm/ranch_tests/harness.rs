use super::*;

pub(super) fn harness(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(708)
    }
}

#[test]
fn harness_survives_a_second_equip_and_restart_but_never_opens_a_station() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut observers = join(&mut game)?;
    let id = pen(&mut game, Creature::HappyGhast, Block::Air);
    for (who, color) in [(FIRST, 14), (SECOND, 9)] {
        let p = &mut game.online.get_mut(&who).unwrap().player;
        p.relocate([0.5, 116., 1.5]);
        game.explorers.get_mut(&who).unwrap().pack.items.belt[0] = Some(harness(color));
    }
    for id in [FIRST, SECOND] {
        press(&mut game, &id, Command::Use)?;
        game.step();
    }
    for (viewer, base) in &mut observers {
        let frame = game.frame(viewer, base)?;
        let shown = Frame::from_scene(frame.decode_scene()?).unwrap();
        assert_eq!(
            shown.explorer.pack.items.belt[0],
            (*viewer == SECOND).then_some(harness(9))
        );
        assert_eq!(
            shown.horses.animal(id).unwrap().tack.armor,
            Some(harness(14))
        );
        let mut forged = frame.decode_scene()?;
        forged.frame.explorer.station = rustcraft_survival::life::Station::Horse(id);
        assert!(Frame::from_scene(forged).is_none());
        for invalid in [Stack::one(417), Stack::one(171), harness(16)] {
            let mut forged = frame.decode_scene()?;
            forged
                .frame
                .horses
                .animals
                .iter_mut()
                .find(|h| h.id == id)
                .unwrap()
                .tack
                .armor = Some(invalid);
            assert!(Frame::from_scene(forged).is_none());
        }
    }
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "restored", None)?;
    for (viewer, mut base) in join(&mut game)? {
        let f = Frame::from_scene(game.frame(&viewer, &mut base)?.decode_scene()?).unwrap();
        assert_eq!(f.horses.animal(id).unwrap().tack.armor, Some(harness(14)));
        assert_eq!(
            f.explorer.pack.items.belt[0],
            (viewer == SECOND).then_some(harness(9))
        );
    }
    Ok(())
}
