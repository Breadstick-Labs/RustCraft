// Exercise the WebAssembly transport policy in ordinary desktop CI.
#[path = "../src/web/online/address.rs"]
mod address;

#[test]
fn only_http_loopback_pages_can_open_plain_lan_links() {
    for (scheme, host, permitted) in [
        ("http:", "127.0.0.1", true),
        ("http:", "localhost", true),
        ("http:", "[::1]", true),
        ("https:", "rustcraft.breadsticklabs.com", false),
        ("https:", "localhost", false),
        ("http:", "localhost.example.org", false),
        ("http:", "192.168.1.25", false),
        ("file:", "", false),
    ] {
        let local = address::local_page(scheme, host);
        assert_eq!(local, permitted);
        for ip in ["10.0.0.1", "172.16.0.1", "172.31.255.254", "192.168.1.2"] {
            assert_eq!(
                address::check("ws:", ip, "45211", local, None).is_ok(),
                permitted
            );
        }
        assert!(address::check("wss:", "game.example.org", "45211", local, None).is_ok());
        assert!(address::check("ws:", "127.0.0.1", "45211", local, None).is_ok());
        assert!(address::check("ws:", "localhost", "45211", local, None).is_ok());
        assert!(address::check("http:", "192.168.1.2", "45211", local, None).is_err());
    }
}

#[test]
fn local_page_cannot_send_plain_invites_to_public_or_ambiguous_hosts() {
    for host in [
        "0.0.0.0",
        "172.15.255.255",
        "172.32.0.1",
        "192.169.1.2",
        "100.64.0.1",
        "169.254.1.2",
        "203.0.113.1",
        "[::ffff:192.168.1.2]",
        "game.local",
        "192.168.1.2.example.org",
        "localhost.example.org",
    ] {
        assert!(
            address::check("ws:", host, "45211", true, None).is_err(),
            "{host}"
        );
    }
}

#[test]
fn launcher_matches_the_private_endpoint_including_implicit_ws_port() {
    let preset = Some("ws://192.168.1.2:45211");
    let check = |host, port| address::check("ws:", host, port, true, preset);
    assert!(check("192.168.1.2", "45211").is_ok());
    assert!(check("192.168.1.2", "0").is_err());
    assert!(check("192.168.1.2", "").is_err());
    assert!(check("192.168.1.3", "45211").is_err());
    let error = check("192.168.1.2", "45212").unwrap_err().to_string();
    assert!(error.contains("Restart scripts/lan-browser.py with 192.168.1.2:45212"));
    assert!(address::check("ws:", "10.0.0.1", "", true, Some("ws://10.0.0.1:80")).is_ok());
    assert!(check("localhost", "45211").is_ok());
    assert!(address::check("wss:", "game.example.org", "", true, preset).is_ok());
}

#[test]
fn published_page_explains_the_local_route_and_keeps_tls_separate() {
    let error = address::check("ws:", "10.0.0.1", "", false, None)
        .unwrap_err()
        .to_string();
    for hint in [
        "wss://",
        "docs/server.md",
        "scripts/lan-browser.py",
        "10.0.0.1:80",
    ] {
        assert!(error.contains(hint));
    }
    let tls = address::open_failure("wss://game.example.org/");
    assert!(tls.contains("trusted TLS certificate"));
    assert!(!tls.contains("ws://"));
    let plain = address::open_failure("ws://localhost:45211/");
    assert!(plain.contains("TCP web port"));
    assert!(plain.contains("local network permission"));
}
