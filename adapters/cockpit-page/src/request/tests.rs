// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

const HERE: &str = "127.0.0.1:4680";

fn at(address: &str) -> SocketAddr {
    address.parse().unwrap()
}

/// The call of a page for its socket, with the key of the example in RFC 6455.
fn call(host: &str, origin: &str) -> String {
    format!(
        "GET /link HTTP/1.1\r\nHost: {host}\r\nUpgrade: WebSocket\r\nConnection: Upgrade\r\n\
         Origin: {origin}\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
         Sec-WebSocket-Version: 13\r\n\r\n"
    )
}

fn refused() -> Given {
    Given::Nothing("403 Forbidden")
}

#[test]
fn a_page_of_ours_gets_the_word_of_the_standard() {
    let accept = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=".to_owned();
    let given = answer(&call(HERE, "http://127.0.0.1:4680"), at(HERE));
    assert_eq!(given, Given::Socket { accept });
}

#[test]
fn a_page_from_elsewhere_gets_no_socket() {
    let others = [
        "https://127.0.0.1:4680",
        "http://127.0.0.1:4681",
        "http://127.0.0.1",
        "http://localhost:4680",
        "http://example.com",
        "http://127.0.0.1:4680.example.com",
        "null",
        "",
    ];
    for origin in others {
        assert_eq!(answer(&call(HERE, origin), at(HERE)), refused(), "{origin}");
    }
    let without = call(HERE, "x").replace("Origin: x\r\n", "");
    assert_eq!(answer(&without, at(HERE)), refused());
    let twice = "http://127.0.0.1:4680\r\nOrigin: http://127.0.0.1:4680";
    assert_eq!(answer(&call(HERE, twice), at(HERE)), refused());
}

#[test]
fn a_foreign_name_for_this_address_does_not_get_in() {
    for host in [
        "example.com:4680",
        "localhost.example.com:4680",
        "127.0.0.1.example.com:4680",
        "127.0.0.1:4681",
        "127.0.0.1",
        "127.0.0.2:4680",
        "localhost",
        "[::1]:4680",
        "",
        ":4680",
    ] {
        let page = format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n");
        assert_eq!(answer(&page, at(HERE)), refused(), "{host}");
        let own = format!("http://{host}");
        assert_eq!(answer(&call(host, &own), at(HERE)), refused(), "{host}");
    }
    assert_eq!(answer("GET / HTTP/1.1\r\n\r\n", at(HERE)), refused());
}

#[test]
fn the_address_that_was_called_and_the_name_of_this_computer_are_taken() {
    for (host, address) in [
        ("127.0.0.1:4680", HERE),
        ("localhost:4680", HERE),
        ("LocalHost:4680", "[::1]:4680"),
        ("[::1]:4680", "[::1]:4680"),
        ("192.168.7.2:4680", "192.168.7.2:4680"),
        ("192.168.7.2:4680", "[::ffff:192.168.7.2]:4680"),
        ("127.0.0.1", "127.0.0.1:80"),
        ("[::1]", "[::1]:80"),
        ("localhost", "127.0.0.1:80"),
    ] {
        assert!(is_here(host, at(address)), "{host} at {address}");
    }
    // On the network this name is another computer's.
    assert!(!is_here("localhost:4680", at("192.168.7.2:4680")));
}

#[test]
fn there_is_the_page_and_nothing_else() {
    let ask = |line: &str| answer(&format!("{line}\r\nHost: {HERE}\r\n\r\n"), at(HERE));
    for path in ["/", "/page.css", "/page.js"] {
        let given = ask(&format!("GET {path} HTTP/1.1"));
        assert!(matches!(given, Given::Sheet { .. }), "{path}");
    }
    for path in ["/index.html", "/../page.js", "/?token=1", "", "/pairing"] {
        let given = ask(&format!("GET {path} HTTP/1.1"));
        assert_eq!(given, Given::Nothing("404 Not Found"), "{path}");
    }
    let given = ask("POST / HTTP/1.1");
    assert_eq!(given, Given::Nothing("405 Method Not Allowed"));
}

#[test]
fn a_page_may_run_only_its_own_script_and_call_only_here() {
    let page = format!("GET / HTTP/1.1\r\nHost: {HERE}\r\n\r\n");
    let mut written = Vec::new();
    answer(&page, at(HERE)).write(&mut written).unwrap();
    let written = String::from_utf8(written).unwrap();
    let (head, body) = written.split_once("\r\n\r\n").unwrap();
    for rule in [
        "default-src 'none'; script-src 'self';",
        // The empty sign of the page, without which a browser asks for one.
        "img-src data:;",
        "connect-src ws://127.0.0.1:4680;",
        "frame-ancestors 'none'",
        "Cache-Control: no-store",
        &format!("Content-Length: {}", body.len()),
    ] {
        assert!(head.contains(rule), "{rule} is not in {head}");
    }
    assert!(!body.contains("<script>") && !body.contains("style="));
}

#[test]
fn a_request_without_an_end_is_not_read_on() {
    let endless = std::io::repeat(b'a');
    let mut counted = endless.take(1 << 20);
    assert!(matches!(read(&mut counted), Err(End::Foreign(_))));
    assert_eq!(counted.limit(), (1 << 20) - LONGEST as u64);
}
