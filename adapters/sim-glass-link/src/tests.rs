// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Hosts and stations over real connections on this machine.

mod letting_in;

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use glass_pairing::Code;
use serde::{Deserialize, Serialize};

use crate::greeting::Greeting;
use crate::search::neighbours;
use crate::station::answer;
use crate::wire::{self, Kind, TO_HOST, TO_STATION, Wanted};
use crate::{FileHead, Heard, Host, LinkError, Pass, Protocol, Reach, Station, search};

/// Far longer than anything here takes.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
struct Clock {
    seconds: u32,
    label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Turn {
    Forward(u8),
    Hold,
}

type ClockStation = Station<Clock, Turn>;

const CLOCK: Protocol = Protocol::new("clock", 3);

fn host() -> Host<Turn> {
    Host::listen(
        "127.0.0.1:0".parse().unwrap(),
        "a clock",
        CLOCK,
        Code::new().ok(),
    )
    .unwrap()
}

/// What a station that has read the code of `host` gives.
fn code(host: &Host<Turn>) -> Pass {
    Pass::Code(host.code().unwrap().figures())
}

fn station(host: &Host<Turn>) -> ClockStation {
    let station = Station::connect_blocking(host.address(), CLOCK, &code(host), PATIENCE).unwrap();
    assert!(matches!(
        host.next_blocking(PATIENCE),
        Some(Heard::Joined(_))
    ));
    station
}

/// Greets as a station that shows the panel of `protocol`.
fn say_hello(stream: &mut TcpStream, protocol: Protocol, pass: &Pass) {
    let hello = Greeting::shows(protocol, pass).unwrap().bytes();
    wire::write(stream, Kind::Hello, &[&hello]).unwrap();
}

fn at(seconds: u32) -> Clock {
    Clock {
        seconds,
        label: "noon".to_owned(),
    }
}

#[test]
fn what_the_host_shows_arrives_and_what_the_crew_does_comes_back() {
    let host = host();
    let station = station(&host);
    assert_eq!(station.host(), "a clock");
    host.publish(&at(7)).unwrap();
    assert_eq!(station.latest_blocking(PATIENCE), Some(at(7)));
    assert_eq!(station.latest(), None, "each state is shown once");
    station.send(&Turn::Forward(3)).unwrap();
    station.send(&Turn::Hold).unwrap();
    for expected in [Turn::Forward(3), Turn::Hold] {
        assert!(
            matches!(host.next_blocking(PATIENCE), Some(Heard::Action(_, turn)) if turn == expected)
        );
    }
}

#[test]
fn a_station_that_leaves_is_said_to_have_left_and_the_others_go_on() {
    let host = host();
    let (first, second) = (station(&host), station(&host));
    assert_eq!(host.stations(), 2);
    drop(first);
    assert_eq!(host.next_blocking(PATIENCE), Some(Heard::Left(1)));
    assert_eq!(host.stations(), 1);
    host.publish(&at(1)).unwrap();
    assert_eq!(second.latest_blocking(PATIENCE), Some(at(1)));
}

#[test]
fn a_state_for_others_does_not_reach_a_station_on_this_computer() {
    let host = host();
    let station = station(&host);
    host.publish_to(Reach::Far, &at(1)).unwrap();
    host.publish_to(Reach::Near, &at(2)).unwrap();
    assert_eq!(station.latest_blocking(PATIENCE), Some(at(2)));
    host.publish_to(Reach::Far, &at(3)).unwrap();
    host.publish_to(Reach::All, &at(4)).unwrap();
    assert_eq!(station.latest_blocking(PATIENCE), Some(at(4)));
}

#[test]
fn a_station_knows_when_the_host_is_gone() {
    let host = host();
    let station = station(&host);
    assert!(station.ended().is_none());
    drop(host);
    assert_eq!(station.latest_blocking(PATIENCE), None);
    assert!(station.ended().is_some());
    let address = station.address();
    let again =
        ClockStation::connect_blocking(address, CLOCK, &Pass::Nothing, Duration::from_millis(500));
    assert!(matches!(again, Err(LinkError::Connect { .. })));
}

#[test]
fn a_slow_station_gets_the_newest_state_and_no_queue_of_old_ones() {
    let host = host();
    let station = station(&host);
    for seconds in 0..=5_000 {
        host.publish(&at(seconds)).unwrap();
    }
    let mut shown = 0_u32;
    let mut last = None;
    while last != Some(at(5_000)) {
        last = station.latest_blocking(PATIENCE);
        assert!(last.is_some());
        shown = shown.wrapping_add(1);
    }
    assert!(shown <= 5_001);
    assert_eq!(station.latest(), None);
}

#[test]
fn ends_of_different_versions_or_panels_do_not_talk() {
    let host = host();
    let connect =
        |other| ClockStation::connect_blocking(host.address(), other, &code(&host), PATIENCE);
    let older = connect(Protocol::new("clock", 2));
    let other_version = LinkError::OtherVersion { own: 2, other: 3 };
    assert_eq!(older.unwrap_err().to_string(), other_version.to_string());
    let sextant = connect(Protocol::new("sextant", 3));
    assert!(matches!(sextant, Err(LinkError::OtherPanel { panel }) if panel == "clock"));

    // The host turns away one that would go on all the same.
    let mut liar = TcpStream::connect(host.address()).unwrap();
    say_hello(&mut liar, Protocol::new("clock", 2), &code(&host));
    assert!(wire::read(&mut liar, TO_HOST).is_ok(), "the welcome");
    assert!(wire::read(&mut liar, TO_HOST).is_err(), "it is cut off");
    assert_eq!(host.stations(), 0);
}

/// The bytes are those of the versions before: a station that shows the panel in form 9, and
/// one that only looks. Each reads the name of the host, of the panel, and the number 0.
#[test]
fn a_station_of_an_older_version_is_told_that_the_versions_differ() {
    let host = host();
    let hellos: [&[u8]; 2] = [
        b"\x10\0\0\0\x01GLASSLK1\x01\x05clock\x09",
        b"\x09\0\0\0\x01GLASSLK1\0",
    ];
    for hello in hellos {
        let mut older = TcpStream::connect(host.address()).unwrap();
        older.write_all(hello).unwrap();
        let mut answer = Vec::new();
        older.read_to_end(&mut answer).unwrap();
        assert_eq!(answer, b"\x0f\0\0\0\x02\x07a clock\x05clock\0");
    }
    assert_eq!(host.stations(), 0);
}

/// What a station makes of a host that reads its greeting, sends `answer` and hangs up.
fn met(answer: &'static [u8]) -> LinkError {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let other = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        wire::read(&mut stream, TO_HOST).unwrap();
        stream.write_all(answer).unwrap();
    });
    let met = ClockStation::connect_blocking(address, CLOCK, &Pass::Nothing, PATIENCE);
    other.join().unwrap();
    met.unwrap_err()
}

#[test]
fn a_host_that_greets_in_the_form_before_is_older() {
    let met = met(b"\x0f\0\0\0\x02\x07a clock\x05clock\x03");
    assert!(matches!(met, LinkError::Older), "{met:?}");
}

/// Hosts of the versions before do, since they cannot read the greeting.
#[test]
fn a_host_that_hangs_up_without_an_answer_is_said_to_have_done_so() {
    let met = met(b"");
    assert!(matches!(met, LinkError::HungUp), "{met:?}");
}

#[test]
fn an_answer_that_breaks_off_is_a_broken_connection() {
    let met = met(b"\x0f\0");
    assert!(matches!(met, LinkError::Broken(_)), "{met:?}");
}

#[test]
fn a_host_that_takes_no_more_stations_hangs_up() {
    let host = host();
    let stations = [(); 4].map(|()| station(&host));
    let met = ClockStation::connect_blocking(host.address(), CLOCK, &code(&host), PATIENCE);
    assert!(matches!(met, Err(LinkError::HungUp)), "{met:?}");
    assert_eq!(host.stations(), stations.len());
}

/// The connection is made, and nobody has time for it yet.
#[test]
fn a_host_that_is_only_busy_is_not_said_to_be_of_an_older_version() {
    let busy = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut stream = TcpStream::connect(busy.local_addr().unwrap()).unwrap();
    let soon = Duration::from_millis(50);
    stream.set_read_timeout(Some(soon)).unwrap();
    let met = answer(&mut stream, &Greeting::looks()).unwrap_err();
    assert!(matches!(met, LinkError::Broken(_)), "{met:?}");
}

/// The computer takes the connection for a program that never looks at it.
#[test]
fn a_host_that_takes_the_connection_and_says_nothing_has_no_more_than_the_patience() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = silent.local_addr().unwrap();
    let began = Instant::now();
    let met =
        ClockStation::connect_blocking(address, CLOCK, &Pass::Nothing, Duration::from_millis(100));
    let waited = began.elapsed();
    assert!(matches!(met, Err(LinkError::Broken(_))), "{met:?}");
    assert!(waited < Duration::from_secs(5), "{waited:?}");
}

/// The versions are compared first: the tail of another version may be of another form.
#[test]
fn a_damaged_tail_does_not_hide_that_the_versions_differ() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let other = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        wire::read(&mut stream, TO_HOST).unwrap();
        let welcome = b"GLASSLK2\x02\x04\0\0\0\x05clock\x01\0\0\0?";
        wire::write(&mut stream, Kind::Welcome, &[welcome]).unwrap();
    });
    let met = ClockStation::connect_blocking(address, CLOCK, &Pass::Nothing, PATIENCE);
    let differ = matches!(met, Err(LinkError::OtherVersion { own: 3, other: 4 }));
    assert!(differ, "{met:?}");
    other.join().unwrap();
}

fn written(folder: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn fetch(host: &Host<Turn>, folder: &Path, names: &[&str]) -> (ClockStation, u64) {
    let station = station(host);
    let names = names.iter().map(|name| (*name).to_owned()).collect();
    station.fetch(folder.to_owned(), names).unwrap();
    // States go on while files are sent; each is a chance to look how far they are.
    let mut seconds = 0;
    while !station.fetched().complete {
        host.publish(&at(seconds)).unwrap();
        assert!(station.latest_blocking(PATIENCE).is_some());
        seconds = seconds.wrapping_add(1);
    }
    let of = station.fetched().of;
    (station, of)
}

#[test]
fn files_are_fetched_once_and_again_when_they_change() {
    let (there, here) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let long: Vec<u8> = (0..700_000_u32).map(|n| (n % 251) as u8).collect();
    let paths = [
        written(there.path(), "airspace.bin", &long),
        written(there.path(), "secret.txt", b"not asked for"),
        written(there.path(), "points.bin", b"KDOV"),
        there.path().join("missing.bin"),
    ];
    let host = host();
    host.offer(&paths);
    let names = ["airspace.bin", "points.bin", "missing.bin"];
    let (first, of) = fetch(&host, here.path(), &names);
    assert_eq!(of, 700_004);
    drop(first);
    assert!(matches!(host.next_blocking(PATIENCE), Some(Heard::Left(_))));
    let read = |name: &str| std::fs::read(here.path().join(name)).unwrap();
    assert_eq!(read("airspace.bin"), long);
    assert_eq!(read("points.bin"), b"KDOV");
    assert!(!here.path().join("secret.txt").exists());

    // What was kept is not sent again, so a mark made in it stays.
    let kept = written(here.path(), "airspace.bin", &vec![9; 700_000]);
    written(there.path(), "points.bin", b"KPHL and KILG");
    host.offer(&paths);
    let (_second, of) = fetch(&host, here.path(), &names);
    assert_eq!(of, 700_013);
    assert_eq!(std::fs::read(kept).unwrap(), vec![9; 700_000]);
    assert_eq!(read("points.bin"), b"KPHL and KILG");
}

#[test]
fn a_file_the_host_loses_costs_that_file_and_not_the_link() {
    let (there, here) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let paths = [
        written(there.path(), "chart.bin", b"a chart"),
        written(there.path(), "points.bin", b"KDOV"),
    ];
    let host = host();
    host.offer(&paths);
    std::fs::remove_file(there.path().join("chart.bin")).unwrap();
    let (station, _) = fetch(&host, here.path(), &["chart.bin", "points.bin"]);
    assert!(!here.path().join("chart.bin").exists());
    assert_eq!(
        std::fs::read(here.path().join("points.bin")).unwrap(),
        b"KDOV"
    );
    assert!(station.ended().is_none());
}

/// What a station has not taken yet is in the network, and a state waits behind it.
#[test]
fn a_station_is_sent_no_more_of_a_file_than_it_asked_for() {
    let there = tempfile::tempdir().unwrap();
    let host = host();
    host.offer(&[written(
        there.path(),
        "chart.bin",
        &vec![7; 3 * wire::PIECE],
    )]);
    let mut stream = TcpStream::connect(host.address()).unwrap();
    say_hello(&mut stream, CLOCK, &code(&host));
    let mut next = || wire::read(&mut stream, TO_STATION).unwrap();
    assert_eq!(next().0, Kind::Welcome);
    let (kind, list) = next();
    assert_eq!(kind, Kind::Files);
    let offered: Vec<FileHead> = wire::value(&list).unwrap();
    let wanted = Wanted {
        number: 0,
        stamp: offered[0].stamp,
        place: 2 * wire::PIECE as u64,
    };
    wire::write_value(&mut &stream, Kind::Want, &wanted).unwrap();
    let mut next = || wire::read(&mut stream, TO_STATION).unwrap();
    let (kind, piece) = next();
    assert_eq!((kind, piece.len()), (Kind::Piece, 12 + wire::PIECE));
    host.publish(&at(1)).unwrap();
    assert_eq!(next().0, Kind::State, "and nothing between them");
}

#[test]
fn a_stranger_and_a_message_too_long_are_shown_out() {
    let host = host();
    let mut stranger = TcpStream::connect(host.address()).unwrap();
    stranger.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
    assert!(wire::read(&mut stranger, TO_HOST).is_err(), "it is cut off");

    let mut liar = TcpStream::connect(host.address()).unwrap();
    say_hello(&mut liar, CLOCK, &code(&host));
    assert!(matches!(
        host.next_blocking(PATIENCE),
        Some(Heard::Joined(_))
    ));
    liar.write_all(&u32::MAX.to_le_bytes()).unwrap();
    liar.write_all(&[Kind::Action as u8]).unwrap();
    assert!(matches!(host.next_blocking(PATIENCE), Some(Heard::Left(_))));
}

#[test]
fn searching_finds_the_host_on_this_machine() {
    let host = host();
    let found = search(host.address().port());
    let here = found.recv_timeout(PATIENCE).unwrap();
    assert_eq!(here.address, host.address());
    assert_eq!(
        (here.name.as_str(), here.panel.as_str()),
        ("a clock", "clock")
    );
    assert!(here.speaks(CLOCK) && !here.speaks(Protocol::new("clock", 2)));
    assert_eq!(host.stations(), 0, "looking is not joining");
}

#[test]
fn only_a_private_network_is_searched_and_the_nearest_first() {
    let own = Ipv4Addr::new(192, 168, 1, 40);
    let near = neighbours(own);
    assert_eq!(near.len(), 253);
    assert!(!near.contains(&own));
    assert!(
        near.first()
            .is_some_and(|ip| ip.octets()[3].abs_diff(40) == 1)
    );
    assert!(neighbours(Ipv4Addr::new(8, 8, 8, 8)).is_empty());
}

/// Whoever waits for more than one thing does not have to look again and again.
#[test]
fn a_bell_rings_when_a_state_has_come_and_when_the_link_ends() {
    let host = host();
    let station = station(&host);
    let (ring, rung) = std::sync::mpsc::channel();
    station.ring_with(move || ring.send(()).unwrap());
    host.publish(&at(4)).unwrap();
    rung.recv_timeout(PATIENCE).unwrap();
    assert_eq!(station.latest(), Some(at(4)));
    drop(host);
    rung.recv_timeout(PATIENCE).unwrap();
    assert!(station.ended().is_some());
}
