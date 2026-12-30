use super::*;

#[tokio::test]
async fn browser_and_native_retain_single_and_mixed_books_across_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let host = start(root, None, Mode::Creative).await?;
    let (mut web, hello) = join(&host, PROTOCOL).await?;
    assert!(matches!(hello, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Scribe", root).await?;
    // Protection I, Feather Falling II and one prior visit to the anvil.
    let mixed = Stack::checked(403, (1 << 57) | (15 << 13) | 51, 1).unwrap();
    assert_eq!(mixed.spells().level(0), 1);
    assert_eq!(mixed.spells().level(2), 2);
    host.with_realm(|realm| {
        for key in realm.online.keys() {
            let items = &mut realm.explorers.get_mut(key).unwrap().pack.items;
            *items = Default::default();
            items.belt[2] = Some(Stack::one(340));
            items.belt[3] = Some(Stack::one(403));
            items.bag[4] = Some(mixed);
        }
    })
    .await;
    reply(&mut web, command(Command::Inventory)).await?;
    native.exchange(command(Command::Inventory)).await?;
    let check = |frame: &Frame, book: Stack| {
        let items = &frame.explorer.pack.items;
        assert_eq!(items.belt[0], Some(book));
        assert_eq!(items.belt[2], Some(Stack::one(340)));
        assert_eq!(items.belt[3], Some(Stack::one(403)));
        assert_eq!(items.bag[4], Some(mixed));
    };
    let mut selected = Stack::one(403);
    for key in [
        "enchanted_book_lure_3",
        "enchanted_book_sharpness_5",
        "enchanted_book_infinity_1",
    ] {
        let (slot, book, label) = creative::search(key).next().unwrap();
        assert_eq!(rustcraft_survival::labels::name(Some(book)), label);
        let pick = command(Command::CreativeSlot(slot));
        check(&reply(&mut web, pick).await?, book);
        check(&native.exchange(pick).await?, book);
        selected = book;
    }
    drop((web, native));
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    let (mut web, hello) = join(&host, PROTOCOL).await?;
    assert!(matches!(hello, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Scribe", root).await?;
    check(&reply(&mut web, Input::default()).await?, selected);
    check(&native.exchange(Input::default()).await?, selected);
    drop((web, native));
    host.shutdown().await
}

#[tokio::test]
async fn offhand_manuscripts_rehydrate_for_the_writer_without_exposing_pages_to_peers() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let host = start(root, None, Mode::Creative).await?;
    let (mut web, hello) = join(&host, PROTOCOL).await?;
    assert!(matches!(hello, Welcome::Ready(_)));
    let (mut observer, _) =
        Client::connect(Target::direct(host.address, String::new()), "Reader", root).await?;
    let guest = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        for id in realm.online.keys() {
            let actor = realm.explorers.get_mut(id).unwrap();
            actor.pack.items.belt.fill(None);
            actor.gear.offhand = (*id == guest).then_some(Stack::one(386));
        }
    })
    .await;
    let fresh = reply(&mut web, Input::default()).await?;
    let (address, stack) = fresh.explorer.book_hand(0);
    assert_eq!(stack, Some(Stack::one(386)));
    assert_ne!(address, 0);
    let slot = u8::try_from(address)?;
    let mut text = ['\0'; 32];
    text[0] = 'M';
    let write = |slot| {
        command(Command::WriteBook {
            slot,
            expected: 0,
            revision: 0,
            page: 0,
            text,
        })
    };
    let stale = reply(&mut web, write(0)).await?;
    assert_eq!(stale.explorer.gear.offhand, stack);
    let frame = reply(&mut web, write(slot)).await?;
    let draft = frame.explorer.books.held.context("missing offhand draft")?;
    assert!(draft.editable && draft.ticket != 0);
    assert_eq!(draft.pages, ["M"]);
    let check_peer = |f: Frame, id| {
        assert!(f.explorer.books.held.is_none() && f.explorer.books.visible.is_empty());
        let other = f.peers.iter().find(|peer| peer.name == "Guest").unwrap();
        assert_eq!(other.offhand.unwrap().stack, Stack::one(id));
    };
    check_peer(observer.exchange(Input::default()).await?, 386);
    let mut title = ['\0'; 15];
    title[0] = 'T';
    let signed = reply(
        &mut web,
        command(Command::SignBook {
            slot,
            expected: draft.ticket,
            revision: draft.revision,
            title,
        }),
    )
    .await?;
    let held = signed
        .explorer
        .books
        .held
        .context("missing offhand signature")?;
    assert_eq!(held.signature.as_ref().unwrap().title, "T");
    assert!(!held.editable);
    assert_eq!(held.pages, ["M"]);
    assert_eq!(held.ticket, draft.ticket);
    check_peer(observer.exchange(Input::default()).await?, 845);
    drop((observer, web));
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    let (mut web, hello) = join(&host, PROTOCOL).await?;
    assert!(matches!(hello, Welcome::Ready(_)));
    let frame = reply(&mut web, Input::default()).await?;
    assert_eq!(frame.explorer.books.held, Some(held));
    assert_eq!(
        frame.explorer.gear.offhand,
        Stack::checked(845, draft.ticket, 1)
    );
    drop(web);
    host.shutdown().await
}
