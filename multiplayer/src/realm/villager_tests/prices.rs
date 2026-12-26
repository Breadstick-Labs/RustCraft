use super::*;

#[tokio::test]
async fn demand_survives_restart_but_a_regulars_discount_stays_private() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let flesh = |count| {
        Some(Stack {
            count,
            ..Stack::one(367)
        })
    };
    let id = host
        .with_realm(|realm| {
            let id = merchant_counter(realm, Creature::Villager);
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.world.set(1, 116, -2, Block::BrewingStand);
            layer.life.rules.advance_time = false;
            for (key, user) in &realm.online {
                let items = &mut realm.explorers.get_mut(key).unwrap().pack.items;
                *items = Default::default();
                if user.name == "Buyer" {
                    items.belt[..8].fill(flesh(64));
                }
                items.belt[8] = flesh(56);
            }
            id
        })
        .await;
    let quote = |frame: &Frame| {
        let e = frame.entities.iter().find(|e| e.id == id).unwrap();
        let q = frame.village.market_offer(e, 8, flesh(56)).unwrap();
        (q.cost.count, q.sold_out)
    };
    let initial = buyer.exchange(Input::default()).await?;
    assert_eq!(quote(&initial), (32, false));
    for (index, value) in [(0, 0), (0, 66), (0, -64), (2, 1)] {
        let mut bad = initial.decode_scene()?;
        let mut stock = serde_json::to_value(bad.frame.village.farmers[0])?;
        let mut prices = [0; 10];
        prices[index] = value;
        stock["prices"] = serde_json::to_value(prices)?;
        bad.frame.village.farmers[0] = serde_json::from_value(stock)?;
        assert!(Frame::from_scene(bad).is_none());
    }
    let buy = Input {
        command: Some(Command::Use),
        pitch: -0.22,
        slot: 8,
        ..Default::default()
    };
    for n in 1..=16 {
        let f = buyer
            .exchange(Input {
                slot: (n - 1) / 2,
                ..buy
            })
            .await?;
        assert_eq!(quote(&f), (if n < 10 { 32 } else { 31 }, n == 16));
    }
    assert_eq!(
        quote(&browser_frame(&mut visitor, false).await?),
        (32, true)
    );
    host.with_realm(|realm| {
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .set_world_time(5600);
    })
    .await;
    for _ in 0..21 {
        if !quote(&buyer.exchange(Input::default()).await?).1 {
            break;
        }
    }
    assert_eq!(quote(&buyer.exchange(Input::default()).await?), (56, false));
    assert_eq!(
        quote(&browser_frame(&mut visitor, false).await?),
        (57, false)
    );
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let web = browser::exchange(
        &mut visitor,
        Request {
            input: buy,
            chat: None,
        },
    )
    .await?;
    assert_eq!(quote(&web), (57, false));
    assert_eq!(web.explorer.pack.items.belt[8], flesh(56));
    assert!(
        !web.explorer
            .pack
            .items
            .belt
            .iter()
            .chain(&web.explorer.pack.items.bag)
            .flatten()
            .any(|s| s.id == 388)
    );
    assert_eq!(quote(&buyer.exchange(Input::default()).await?), (56, false));
    let paid = buyer.exchange(buy).await?;
    assert!(paid.explorer.pack.items.belt[8].is_none_or(|s| s.id == 388));
    assert_eq!(
        paid.explorer
            .pack
            .items
            .belt
            .iter()
            .chain(&paid.explorer.pack.items.bag)
            .flatten()
            .filter(|s| s.id == 388)
            .map(|s| u16::from(s.count))
            .sum::<u16>(),
        17
    );
    drop((buyer, visitor));
    host.shutdown().await
}
