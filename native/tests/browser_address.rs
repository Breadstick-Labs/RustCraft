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
            assert_eq!(address::check("ws:", ip, local).is_ok(), permitted);
        }
        assert!(address::check("wss:", "game.example.org", local).is_ok());
        assert!(address::check("ws:", "127.0.0.1", local).is_ok());
        assert!(address::check("ws:", "localhost", local).is_ok());
        assert!(address::check("http:", "192.168.1.2", local).is_err());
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
        assert!(address::check("ws:", host, true).is_err(), "{host}");
    }
}
