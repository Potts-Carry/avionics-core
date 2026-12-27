// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cockpit_link::{FromCockpit, FromDeck, Hand, Movement, Phase, Reason};

use super::browser::{Browser, Said, ask};
use super::*;

/// Everything that a page can do.
fn hands() -> [FromCockpit; 3] {
    let at = [1.0, 2.0];
    [
        FromCockpit::Hand(Hand {
            place: LEFT,
            control: Control::Key(Key::Menu),
            movement: Movement::Press,
        }),
        FromCockpit::Touch {
            finger: 0,
            phase: Phase::Down,
            at,
        },
        FromCockpit::Wheel { at, rows: 1.0 },
    ]
}

/// Nothing comes but an end, and nothing was done.
fn is_shut_out(pages: &Pages, browser: &mut Browser) {
    assert_eq!(browser.hear(), Said::End);
    assert_eq!(pages.lookers(LEFT), 0);
    assert_eq!(pages.heard(), []);
}

#[test]
fn without_the_code_there_is_no_picture_and_no_hand() {
    let pages = pages();
    let first_words = [
        "token ",
        "token 0123",
        "code ",
        "code 12",
        "hello deck",
        "code",
    ];
    for word in first_words {
        let mut browser = Browser::call(pages.address());
        browser.send(1, word.as_bytes());
        // It goes on as if it had been let in.
        let greeted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            browser.greet(LEFT);
            for hand in hands() {
                browser.say(hand);
            }
        }));
        drop(greeted);
        pages.show(LEFT, shows(&[7; BYTES], 1));
        while let said @ (Said::Text(_) | Said::Bytes(_)) = browser.hear() {
            let Said::Text(answer) = said else {
                panic!("{word}: {said:?}")
            };
            assert!(
                ["unpaired", "wrong"].contains(&answer.as_str()),
                "{word}: {answer}"
            );
        }
        is_shut_out(&pages, &mut browser);
    }
}

#[test]
fn a_browser_that_greets_as_a_cockpit_does_is_shut_out() {
    let pages = pages();
    let mut browser = Browser::call(pages.address());
    browser.greet(LEFT);
    // Nor when it does so once more. The connection may be gone already.
    let again = std::panic::AssertUnwindSafe(|| browser.greet(LEFT));
    std::panic::catch_unwind(again).ok();
    is_shut_out(&pages, &mut browser);
}

#[test]
fn with_the_code_a_browser_learns_what_the_deck_has() {
    let pages = pages();
    let (_, answer) = Browser::ask(&pages, &format!("code {}", code(&pages)));
    let (token, deck) = answer.split_once('\n').unwrap();
    assert_eq!(token.len(), "token ".len() + 32);
    let expected = "deck A deck for tests\n\
        display 0 40 30 Left display\n\
        button 0 40 press 0 Menu\n\
        button 0 70 turn 0 Altitude\n\
        display 1 40 30 Right display\n";
    assert_eq!(deck, expected);
}

#[test]
fn a_paired_browser_comes_in_again_without_the_code_and_another_does_not() {
    let pages = pages();
    let (first, token) = Browser::paired(&pages);
    drop(first);
    let (_, answer) = Browser::ask(&pages, &format!("token {token}"));
    assert!(answer.starts_with(&format!("token {token}\n")), "{answer}");
    // Another run of the deck knows nobody.
    let other = super::pages();
    let (mut browser, answer) = Browser::ask(&other, &format!("token {token}"));
    assert_eq!(answer, "unpaired");
    is_shut_out(&other, &mut browser);
}

#[test]
fn five_wrong_codes_shut_new_browsers_out_and_no_paired_one() {
    let pages = pages();
    let (mut paired, token) = Browser::paired(&pages);
    paired.greet(LEFT);
    assert!(matches!(paired.hear(), Said::Bytes(_)));
    for _ in 0..glass_pairing::WRONG_CODES {
        assert_eq!(
            Browser::ask(&pages, &format!("code {}", wrong(&pages))).1,
            "wrong"
        );
    }
    let (_, answer) = Browser::ask(&pages, &format!("code {}", code(&pages)));
    assert_eq!(answer, "paused 60");
    // Who is there goes on seeing and working.
    until("a seat", || pages.lookers(LEFT) == 1);
    pages.show(LEFT, shows(&[7; BYTES], 1));
    let picture = paired.word();
    assert!(
        matches!(picture, Some((FromDeck::Picture(_), _))),
        "{picture:?}"
    );
    paired.say(hands()[0]);
    until("the hand", || !pages.heard().is_empty());
    // And it comes in again.
    drop(paired);
    let (_, answer) = Browser::ask(&pages, &format!("token {token}"));
    assert!(answer.starts_with("token "), "{answer}");
}

#[test]
fn a_deck_without_a_code_lets_nobody_in() {
    let address = "127.0.0.1:0".parse().unwrap();
    let pages = Pages::open(address, deck(), None, || ()).unwrap();
    for word in ["code 000000", "code "] {
        let (mut browser, answer) = Browser::ask(&pages, word);
        assert_eq!(answer, "closed");
        is_shut_out(&pages, &mut browser);
    }
}

#[test]
fn the_deck_is_told_when_somebody_needs_the_code() {
    let rung = Arc::new(AtomicUsize::new(0));
    let bell = Arc::clone(&rung);
    let ring = move || {
        bell.fetch_add(1, Ordering::Relaxed);
    };
    let code = Some(Code::new().unwrap());
    let pages = Pages::open("127.0.0.1:0".parse().unwrap(), deck(), code, ring).unwrap();
    assert!(!pages.take_code_wanted());
    let (_, answer) = Browser::ask(&pages, "token ");
    assert_eq!(answer, "unpaired");
    until("the bell", || rung.load(Ordering::Relaxed) > 0);
    assert!(pages.take_code_wanted());
    assert!(!pages.take_code_wanted());
}

#[test]
fn the_page_is_given_to_everybody_and_has_no_secret() {
    use std::io::Read as _;
    let pages = pages();
    let address = pages.address();
    let (_, token) = Browser::paired(&pages);
    for path in ["/", "/page.js", "/page.css"] {
        let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n\r\n");
        let (first, mut stream) = ask(address, &request);
        assert_eq!(first, "HTTP/1.1 200 OK");
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        assert!(!text.is_empty());
        assert!(
            !text.contains(&token) && !text.contains(&code(&pages)),
            "{path}"
        );
        assert!(!text.contains("A deck"), "{path}");
    }
    let foreign = "GET / HTTP/1.1\r\nHost: example.com\r\n\r\n";
    assert_eq!(ask(address, foreign).0, "HTTP/1.1 403 Forbidden");
}

#[test]
fn a_page_for_a_display_that_is_not_there_is_told_so() {
    let pages = pages();
    let mut browser = Browser::paired(&pages).0;
    browser.greet(Place::THIRD);
    assert!(matches!(browser.hear(), Said::Bytes(_)));
    let end = FromDeck::Closing(Reason::NoSuchPlace);
    assert_eq!(browser.word(), Some((end, Vec::new())));
    assert_eq!(browser.word(), None);
}

#[test]
fn there_are_no_more_pages_than_seats() {
    let pages = pages();
    let mut browsers: Vec<Browser> = Vec::new();
    for seat in 1..=usize::from(crate::board::SEATS) {
        browsers.push(Browser::looking(&pages, LEFT));
        until("a seat", || pages.lookers(LEFT) == seat);
    }
    let mut late = Browser::paired(&pages).0;
    late.greet(LEFT);
    assert!(matches!(late.hear(), Said::Bytes(_)));
    assert_eq!(late.hear(), Said::Text("full".to_owned()));
    browsers.pop();
    until("a free seat", || pages.lookers(LEFT) < browsers.len() + 1);
    Browser::looking(&pages, LEFT);
}

#[test]
fn calls_that_say_nothing_take_no_place_for_ever() {
    let pages = pages();
    let connect = || std::net::TcpStream::connect(pages.address()).unwrap();
    let silent: Vec<_> = (0..100).map(|_| connect()).collect();
    // The deck has hung up on most of them.
    let hung_up = |stream: &std::net::TcpStream| {
        stream.set_nonblocking(true).unwrap();
        let mut byte = [0];
        !matches!(stream.peek(&mut byte), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
    };
    until("the end of the calls", || {
        silent.iter().filter(|stream| hung_up(stream)).count() >= 70
    });
    drop(silent);
    // Those that are gone have left their places.
    until("a place", || {
        let mut stream = connect();
        let request = format!("GET / HTTP/1.1\r\nHost: {}\r\n\r\n", pages.address());
        let mut byte = [0];
        std::io::Write::write_all(&mut stream, request.as_bytes()).is_ok()
            && std::io::Read::read_exact(&mut stream, &mut byte).is_ok()
    });
}

#[test]
fn no_log_has_the_code() {
    let pages = pages();
    assert!(!format!("{pages:?}").contains(&code(&pages)));
}
