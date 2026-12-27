// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which stations a host lets in.

use super::*;

fn call(host: &Host<Turn>, pass: &Pass) -> Result<ClockStation, LinkError> {
    ClockStation::connect_blocking(host.address(), CLOCK, pass, PATIENCE)
}

fn wrong(host: &Host<Turn>) -> Pass {
    let is_zeros = host.code().unwrap().figures() == "000000";
    Pass::Code(if is_zeros { "111111" } else { "000000" }.to_owned())
}

#[test]
fn a_station_without_the_code_gets_no_state_no_list_and_no_hand() {
    let host = host();
    host.publish(&at(1)).unwrap();
    assert!(!host.take_code_wanted());
    let mut stranger = TcpStream::connect(host.address()).unwrap();
    say_hello(&mut stranger, CLOCK, &Pass::Nothing);
    let (kind, welcome) = wire::read(&mut stranger, TO_STATION).unwrap();
    assert_eq!(kind, Kind::Welcome);
    let refused = Greeting::read(&welcome).unwrap().admitted();
    assert!(matches!(refused, Err(LinkError::NotPaired)), "{refused:?}");
    // It goes on as if it were let in. The host may be gone already.
    wire::write_value(&mut &stranger, Kind::Action, &Turn::Hold).ok();
    assert!(
        wire::read(&mut stranger, TO_STATION).is_err(),
        "it is cut off"
    );
    assert_eq!(host.stations(), 0);
    assert_eq!(host.next_blocking(Duration::from_millis(100)), None);
    assert!(host.take_code_wanted(), "the host is to show its code");
    assert!(!host.take_code_wanted(), "and is told so once");
}

#[test]
fn the_token_lets_a_station_in_again_and_only_at_the_host_that_gave_it() {
    let host = host();
    let first = station(&host);
    let pass = Pass::Token(first.token().clone());
    drop(first);
    let again = call(&host, &pass).unwrap();
    assert_eq!(
        Pass::Token(again.token().clone()),
        pass,
        "it stays the same"
    );
    let other = super::host();
    let met = call(&other, &pass);
    assert!(matches!(met, Err(LinkError::NotPaired)), "{met:?}");
    assert!(other.take_code_wanted());
}

/// Those that are in stay, and one that was in before comes in again.
#[test]
fn five_wrong_codes_pause_the_codes_and_nobody_else() {
    let host = host();
    let (inside, left) = (station(&host), station(&host));
    let known = Pass::Token(left.token().clone());
    drop(left);
    assert_eq!(host.next_blocking(PATIENCE), Some(Heard::Left(2)));
    for _ in 0..5 {
        let met = call(&host, &wrong(&host));
        assert!(matches!(met, Err(LinkError::WrongCode)), "{met:?}");
    }
    let met = call(&host, &code(&host));
    let is_paused = matches!(met, Err(LinkError::Paused(left)) if left.as_secs() > 30);
    assert!(is_paused, "{met:?}");

    assert_eq!(host.stations(), 1);
    host.publish(&at(3)).unwrap();
    assert_eq!(inside.latest_blocking(PATIENCE), Some(at(3)));
    inside.send(&Turn::Hold).unwrap();
    assert!(matches!(
        host.next_blocking(PATIENCE),
        Some(Heard::Action(_, Turn::Hold))
    ));
    assert!(call(&host, &known).is_ok());
}

#[test]
fn a_host_without_a_code_lets_nobody_in_and_can_be_found() {
    let here = "127.0.0.1:0".parse().unwrap();
    let host = Host::<Turn>::listen(here, "a clock", CLOCK, None).unwrap();
    assert!(host.code().is_none());
    let met = call(&host, &Pass::Code("000000".to_owned()));
    assert!(matches!(met, Err(LinkError::Closed)), "{met:?}");
    let found = search(host.address().port())
        .recv_timeout(PATIENCE)
        .unwrap();
    assert_eq!(found.name, "a clock");
    assert!(!host.take_code_wanted(), "looking needs no code");
}

/// One that has another panel is told so, and nobody has to look for a code.
#[test]
fn another_panel_is_no_reason_to_show_the_code() {
    let host = host();
    let sextant = Protocol::new("sextant", 3);
    let met = ClockStation::connect_blocking(host.address(), sextant, &Pass::Nothing, PATIENCE);
    assert!(matches!(met, Err(LinkError::OtherPanel { .. })), "{met:?}");
    assert!(!host.take_code_wanted());
}

#[test]
fn neither_the_code_nor_the_token_is_written_to_a_log() {
    let host = host();
    let station = station(&host);
    let (code, token) = (host.code().unwrap().figures(), station.token().letters());
    for pass in [
        Pass::Code(code.clone()),
        Pass::Token(station.token().clone()),
    ] {
        let hello = Greeting::shows(CLOCK, &pass).unwrap();
        let written = format!("{pass:?} {hello:?} {host:?} {station:?}");
        assert!(
            !written.contains(&code) && !written.contains(&token),
            "{written}"
        );
        // Nor as a row of the numbers of its letters.
        let numbers = format!("{:?}", &code.as_bytes()[..3]);
        assert!(
            !written.contains(numbers.trim_matches(['[', ']'])),
            "{written}"
        );
    }
}
