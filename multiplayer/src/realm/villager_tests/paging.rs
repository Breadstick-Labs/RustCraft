use super::*;

#[tokio::test]
async fn both_customers_share_the_last_slot_without_sharing_their_selection() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let id = host
        .with_realm(|realm| {
            let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
            let mut save = serde_json::to_value(&*life).unwrap();
            save["next_id"] = 18.into();
            *life = serde_json::from_value(save).unwrap();
            let id = merchant_counter(realm, Creature::Villager);
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.world.set(1, 116, -2, Block::BlastFurnaceEast);
            layer.life.rules.advance_time = false;
            id
        })
        .await;
    assert_eq!(id, 19);
    buyer.exchange(Input::default()).await?;
    host.with_realm(|realm| {
        let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let mut saved = serde_json::to_value(&*life).unwrap();
        let c = &mut saved["careers"][id.to_string()];
        c["experience"] = 250.into();
        c["traded"] = true.into();
        assert_eq!(c["produce"]["expanded"], true);
        c["produce"]["armorer"][16] = 2.into();
        c["produce"]["armorer"][17] = 2.into();
        *life = serde_json::from_value(saved).unwrap();
    })
    .await;
    let quote = |frame: &Frame, sneak| {
        let e = frame.entities.iter().find(|e| e.id == id).unwrap();
        frame
            .village
            .market_offer_with_stance(e, 8, Some(Stack::one(388)), sneak)
            .unwrap()
    };
    let native = buyer.exchange(Input::default()).await?;
    let web = browser_frame(&mut visitor, false).await?;
    let (helmet, chest) = (quote(&native, false), quote(&native, true));
    assert_eq!((helmet.goods.id, helmet.cost.count), (310, 13));
    assert_eq!((chest.goods.id, chest.cost.count), (311, 30));
    assert_eq!((quote(&web, false), quote(&web, true)), (helmet, chest));
    let mut bad = native.decode_scene()?;
    bad.frame.village.farmers[0] = serde_json::from_value(
        serde_json::json!({"id":id, "level":2, "sold_out":0, "expanded_armorer":true}),
    )?;
    assert!(Frame::from_scene(bad).is_none());
    host.with_realm(|realm| {
        for key in realm.online.keys() {
            let items = &mut realm.explorers.get_mut(key).unwrap().pack.items;
            *items = Default::default();
            items.belt[8] = Some(chest.cost);
        }
    })
    .await;
    let mut input = Input {
        command: Some(Command::Use),
        pitch: -0.22,
        slot: 8,
        descend: true,
        ..Default::default()
    };
    let native = buyer.exchange(input).await?;
    let web = browser::exchange(&mut visitor, Request { input, chat: None }).await?;
    for frame in [&native, &web] {
        assert!(quote(frame, true).sold_out);
        assert_eq!(quote(frame, false), helmet);
    }
    assert!(native.explorer.pack.items.belt.contains(&Some(chest.goods)));
    assert_eq!(web.explorer.pack.items.belt[8], Some(chest.cost));
    input.descend = false;
    let web = browser::exchange(&mut visitor, Request { input, chat: None }).await?;
    assert!(web.explorer.pack.items.belt.contains(&Some(helmet.goods)));
    assert_eq!(web.explorer.pack.items.belt[8].unwrap().count, 17);
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let native = buyer.exchange(Input::default()).await?;
    let web = browser_frame(&mut visitor, false).await?;
    for (frame, own, other) in [(&native, chest, helmet), (&web, helmet, chest)] {
        assert!(quote(frame, true).sold_out && quote(frame, false).sold_out);
        assert!(frame.explorer.pack.items.belt.contains(&Some(own.goods)));
        assert!(!frame.explorer.pack.items.belt.contains(&Some(other.goods)));
    }
    drop((buyer, visitor));
    host.shutdown().await
}
