use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

fn request(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","id":"a","method":method,"params":params})
}

fn connect(server: &mut Server<'_>) {
    let init = request(
        "initialize",
        json!({
            "protocolVersion":CURRENT, "clientInfo":{"name":"test","version":"1"}, "capabilities":{}
        }),
    );
    let reply = server.dispatch(&init).unwrap();
    assert_eq!(reply["result"]["serverInfo"]["name"], "rustcraft-studio");
    assert_eq!(reply["result"]["protocolVersion"], CURRENT);
    assert!(
        server
            .dispatch(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .is_none()
    );
}

fn invoke(server: &mut Server<'_>, tool: &str, args: Value) -> Value {
    server
        .dispatch(&request(
            "tools/call",
            json!({"name":tool,"arguments":args}),
        ))
        .unwrap()
}

fn call(server: &mut Server<'_>, tool: &str, args: Value) -> Result<Value> {
    let reply = invoke(server, tool, args);
    ensure!(reply["result"]["isError"] == false, "{reply}");
    Ok(serde_json::from_str(
        reply["result"]["content"][0]["text"].as_str().unwrap(),
    )?)
}

#[test]
fn handshake_and_line_recovery_do_not_leak_non_protocol_output() -> Result<()> {
    let pixels = Art::default();
    let mut server = Server::new(Default::default(), &pixels, None)?;
    let init = request("initialize", json!({"protocolVersion":"2025-06-18"}));
    let mut input = vec![b' '; MAX_LINE + 5];
    input.extend_from_slice(b"\n{\n");
    for req in [
        request("tools/list", json!({})),
        init,
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","method":"notifications/cancelled"}),
        request("bad", json!({})),
        request("ping", json!({})),
        request(
            "tools/call",
            json!({"name":"check_script","arguments":{"name":"example:workshop"}}),
        ),
    ] {
        writeln!(&mut input, "{req}")?;
    }
    let mut output = Vec::new();
    server.run(input.as_slice(), &mut output)?;
    let replies: Vec<Value> = serde_json::Deserializer::from_slice(&output)
        .into_iter()
        .collect::<Result<_, _>>()?;
    assert_eq!(output.iter().filter(|&&b| b == b'\n').count(), 7);
    assert_eq!(replies[0]["error"]["code"], -32600);
    assert_eq!(replies[1]["error"]["code"], -32700);
    assert_eq!(replies[2]["error"]["code"], -32002);
    assert_eq!(replies[3]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[4]["error"]["code"], -32601);
    assert_eq!(replies[5]["id"], "a");
    assert_eq!(replies[5]["result"], json!({}));
    assert_eq!(replies[6]["result"]["isError"], false);
    assert!(
        replies[6]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Workshop")
    );
    assert!(server.gpu.is_none());
    Ok(())
}

#[test]
fn examples_are_read_only_and_bad_edits_are_recoverable() -> Result<()> {
    let pixels = Art::default();
    let mut server = Server::new(Default::default(), &pixels, None)?;
    connect(&mut server);
    let tools = server.dispatch(&request("tools/list", json!({}))).unwrap();
    assert!(
        tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["name"] != "save_script" && t["annotations"]["readOnlyHint"] == true)
    );
    assert_eq!(
        invoke(&mut server, "save_script", json!({}))["error"]["code"],
        -32602
    );
    let list = call(&mut server, "list_scripts", json!({}))?;
    assert_eq!(list["examples"].as_array().unwrap().len(), EXAMPLES.len());
    assert_eq!(list["can_save"], false);
    for &(key, _, source) in EXAMPLES {
        let file = call(&mut server, "read_script", json!({"name":key}))?;
        assert_eq!(file["source"], source);
        assert_eq!(file["sha256"], hash(source.as_bytes()));
    }
    let actors = call(&mut server, "list_actors", json!({}))?;
    assert_eq!(actors, actors::listing());
    let found = call(&mut server, "lookup_items", json!({"query":"#301"}))?;
    assert_eq!(found["blocks"][0]["key"], "#301");
    let guide = invoke(&mut server, "script_guide", json!({}));
    assert!(
        guide["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("recast")
    );
    for args in [
        json!({}),
        json!({"name":"example:workshop","source":"film 1"}),
        json!({"name":"example:unknown"}),
        json!({"name":"thing.shot"}),
        json!({"source":"bad syntax"}),
        json!({"name":"example:flight","edits":[{"find":"at ","replace":""}]}),
        json!({"name":"example:flight","edits":[{"find":"absent","replace":"a"}]}),
        json!({"source":"aaa","edits":[{"find":"aa","replace":"a"}]}),
        json!({"name":"example:flight","edits":[{"find":"","replace":"a"}]}),
        json!({"name":"example:flight","shell":"unexpected"}),
    ] {
        let reply = invoke(&mut server, "check_script", args);
        assert_eq!(reply["result"]["isError"], true, "{reply}");
    }
    let bad = invoke(
        &mut server,
        "preview_frame",
        json!({"name":"example:flight","frame":120}),
    );
    assert_eq!(bad["result"]["isError"], true);
    assert_eq!(
        call(&mut server, "check_script", json!({"source":STARTER}))?["frames"],
        60
    );
    assert!(server.gpu.is_none());
    Ok(())
}

#[test]
fn edits_must_rehearse_and_match_the_version_on_disk() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let pixels = Art::default();
    let mut server = Server::new(Default::default(), &pixels, Some(dir.path()))?;
    connect(&mut server);
    let name = "First Flight red.shot";
    let path = dir.path().join(name);
    let draft = json!({"name":"example:flight",
        "edits":[{"find":"mob fern Sheep dye 3","replace":"mob fern Sheep dye 14"}]});
    let check = call(&mut server, "check_script", draft.clone())?;
    assert!(!path.exists());
    assert_eq!(check["frames"], 120);
    let mut save = draft;
    save["destination"] = json!(name);
    let first = call(&mut server, "save_script", save.clone())?;
    assert_eq!(check["sha256"], first["sha256"]);
    assert_eq!(
        invoke(&mut server, "save_script", save)["result"]["isError"],
        true
    );
    let updated = FLIGHT.replace("mob fern Sheep dye 3", "mob fern Sheep dye 14");
    let read = call(&mut server, "read_script", json!({"name":name}))?;
    assert_eq!(read["source"], updated);
    assert_eq!(read["sha256"], first["sha256"]);
    let stale = json!({"source":WORKSHOP,"destination":name,"expected_sha256":first["sha256"]});
    let broken = json!({"source":format!("{STARTER}at 33 expect 0 0 0 Log\n"),"destination":name,"expected_sha256":first["sha256"]});
    let reply = invoke(&mut server, "save_script", broken);
    assert_eq!(reply["result"]["isError"], true);
    assert!(
        reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("frame 33")
    );
    assert_eq!(fs::read_to_string(&path)?, updated);
    call(&mut server, "save_script", stale.clone())?;
    assert_eq!(
        invoke(&mut server, "save_script", stale)["result"]["isError"],
        true
    );
    assert_eq!(fs::read_to_string(&path)?, WORKSHOP);
    assert_eq!(
        call(&mut server, "list_scripts", json!({}))?["files"],
        json!([name])
    );
    Ok(())
}

#[test]
fn only_one_server_can_replace_the_same_script_version() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let name = "Shared shot.shot";
    let path = dir.path().join(name);
    fs::write(&path, FLIGHT)?;
    let expected = hash(FLIGHT.as_bytes());
    let a = Folder::new(dir.path())?;
    let b = Folder::new(dir.path())?;
    let start = std::sync::Barrier::new(2);
    let (one, two) = std::thread::scope(|scope| {
        let one = scope.spawn(|| {
            start.wait();
            a.save(name, WORKSHOP, Some(&expected))
        });
        start.wait();
        let two = b.save(name, DOORWAY, Some(&expected));
        (one.join().unwrap(), two)
    });
    assert_ne!(one.is_ok(), two.is_ok(), "{one:?}, {two:?}");
    assert_eq!(
        fs::read_to_string(&path)?,
        if one.is_ok() { WORKSHOP } else { DOORWAY }
    );
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}

#[test]
fn folder_is_flat_and_shared_files_are_regular_shot_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Shared");
    fs::create_dir(&root)?;
    let folder = Folder::new(&root)?;
    fs::create_dir(root.join("sub.shot"))?;
    fs::write(root.join("notes.txt"), "other")?;
    fs::write(root.join(".hidden.shot"), "other")?;
    fs::write(dir.path().join("outside.shot"), "private")?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path().join("outside.shot"), root.join("link.shot"))?;
        fs::hard_link(dir.path().join("outside.shot"), root.join("hard.shot"))?;
        for name in ["link.shot", "hard.shot"] {
            assert!(folder.read(name).is_err());
            assert!(
                folder
                    .save(name, WORKSHOP, Some(&hash(b"private")))
                    .is_err()
            );
        }
    }
    for name in [
        "../outside.shot",
        "c:\\film.shot",
        "/tmp/film.shot",
        "a/b.shot",
        "a:b.shot",
        ".hidden.shot",
        "file..shot",
        "file.shot ",
        "notes.txt",
        "sub.shot",
        "CON.shot",
        "LPT1.shot",
        "aux.extra.shot",
    ] {
        assert!(folder.read(name).is_err(), "{name}");
        assert!(folder.save(name, WORKSHOP, None).is_err(), "{name}");
    }
    assert!(folder.list()?.is_empty());
    assert_eq!(
        fs::read_to_string(dir.path().join("outside.shot"))?,
        "private"
    );
    folder.save("Take (2).shot", WORKSHOP, None)?;
    assert_eq!(folder.list()?, vec!["Take (2).shot"]);
    #[cfg(unix)]
    {
        fs::rename(&root, dir.path().join("original"))?;
        fs::create_dir(&root)?;
        assert!(folder.list().is_err());
        assert!(folder.save("Take (3).shot", WORKSHOP, None).is_err());
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn mcp_preview_matches_the_film_at_the_hatch() -> Result<()> {
    let pixels = Art::default();
    let mut server = Server::new(Default::default(), &pixels, None)?;
    connect(&mut server);
    let mut previews = vec![];
    for n in [53, 54, 53] {
        let reply = invoke(
            &mut server,
            "preview_frame",
            json!({"name":"example:flight","frame":n}),
        );
        ensure!(reply["result"]["isError"] == false, "{reply}");
        let content = &reply["result"]["content"];
        let details: Value = serde_json::from_str(content[0]["text"].as_str().unwrap())?;
        assert_eq!(details["frame"], n);
        assert_eq!(content[1]["mimeType"], "image/png");
        let bytes = STANDARD.decode(content[1]["data"].as_str().unwrap())?;
        let rgba = image::load_from_memory(&bytes)?.into_rgba8();
        assert_eq!(rgba.dimensions(), (640, 360));
        previews.push((details["scene_sha256"].clone(), hash(rgba.as_raw())));
    }
    assert_eq!(previews[0], previews[2]);
    assert_ne!(previews[0].1, previews[1].1);
    let rows = shoot(
        server.gpu.unwrap(),
        &pixels,
        &Script::parse(FLIGHT)?,
        Selection {
            preview: true,
            range: Some((53, 54)),
            ..Default::default()
        },
        |_, _| Ok(()),
        |_, _| Ok(vec![]),
    )?;
    assert_eq!(rows.count, 2);
    for (i, preview) in previews[..2].iter().enumerate() {
        let (row, _) = rows.get(i as u32)?;
        assert_eq!(preview.0, row.scene_sha256);
        assert_eq!(preview.1, row.rgba_sha256);
    }
    Ok(())
}

#[test]
fn read_and_edit_a_shared_script_larger_than_the_transport() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let art = Art::default();
    let mut server = Server::new(Default::default(), &art, Some(tmp.path()))?;
    connect(&mut server);
    let name = "Crowd.shot";
    let original = format!(
        "//{}🦊{}\n{STARTER}",
        "a".repeat(512 * 1024 - 3),
        "ø".repeat(MAX_LINE / 2)
    );
    fs::write(tmp.path().join(name), &original)?;
    let mut source = String::new();
    let hash = hash(original.as_bytes());
    loop {
        let reply = call(
            &mut server,
            "read_script",
            json!({"name":name,"offset":source.len()}),
        )?;
        assert_eq!(reply["sha256"], hash);
        source.push_str(reply["source"].as_str().unwrap());
        if reply["next_offset"].is_null() {
            break;
        }
        assert_eq!(reply["next_offset"], source.len());
    }
    assert_eq!(source, original);
    let reply = invoke(
        &mut server,
        "read_script",
        json!({"name":name,"offset":512*1024}),
    );
    assert_eq!(reply["result"]["isError"], true);
    let saved = call(
        &mut server,
        "save_script",
        json!({"name":name,"destination":name,
        "expected_sha256":hash,"edits":[{"find":"shot Bench","replace":"shot Cast"}]}),
    )?;
    assert_eq!(saved["saved"], name);
    assert_eq!(
        fs::read_to_string(tmp.path().join(name))?,
        original.replace("shot Bench", "shot Cast")
    );
    Ok(())
}

#[test]
fn agents_can_select_host_packs_but_cannot_read_paths_or_save_unbound_cues() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let pixels = Art::default();
    let mut server = Server::new(Default::default(), &pixels, Some(dir.path()))?;
    connect(&mut server);
    let path = dir.path().join("private.png");
    pixels.terrain.save(&path)?;
    let source = format!("{STARTER}at 2 pack amber right 18\n");
    for name in ["check_script", "preview_frame", "save_script"] {
        let mut args = json!({"source":source});
        if name == "preview_frame" {
            args["frame"] = json!(9);
        }
        if name == "save_script" {
            args["destination"] = json!("pending.shot");
        }
        let error = invoke(&mut server, name, args);
        assert!(
            error["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("missing texture pack 'amber'"),
            "{error}"
        );
    }
    assert!(!dir.path().join("pending.shot").exists());
    server.library.load("amber", path)?;
    let list = call(&mut server, "list_scripts", json!({}))?;
    assert_eq!(
        list["packs"],
        json!(["current", "classic", "storybook", "amber"])
    );
    assert!(!list.to_string().contains("private.png"));
    assert_eq!(
        call(&mut server, "check_script", json!({"source":source}))?["frames"],
        60
    );
    let invalid = invoke(
        &mut server,
        "check_script",
        json!({"source":format!("{STARTER}pack private.png\n")}),
    );
    assert_eq!(invalid["result"]["isError"], true);
    assert!(server.gpu.is_none());
    Ok(())
}
