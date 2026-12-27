// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

const PLACE: Place = Place::LEFT;

fn shows(number: u64, steps: u64, paused: bool) -> Option<Shows<'static>> {
    Some(Shows {
        number,
        rgba: &[0; 4],
        steps,
        paused,
    })
}

/// A board with one page, and the time at its begin.
fn board() -> (Board, u8, Instant) {
    let mut board = Board::default();
    let seat = board.sit(PLACE).unwrap();
    (board, seat, Instant::now())
}

/// What a page has that was sent the picture that is the newest now.
fn has_newest(board: &Board, link: u64, at: Instant) -> Sent {
    Sent {
        link: NonZeroU64::new(link),
        picture: board.newest.get(&PLACE).cloned(),
        at,
    }
}

const fn has_nothing(at: Instant) -> Sent {
    Sent {
        link: None,
        picture: None,
        at,
    }
}

/// The deck's number of the picture that is to be sent, and whether all of it.
fn picture(next: Option<Next>) -> (u64, bool) {
    match next {
        Some(Next::Picture { newest, is_whole }) => (newest.number, is_whole),
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_the_newest_picture_is_sent() {
    let (mut board, seat, now) = board();
    for number in 1..=9 {
        board.show(PLACE, shows(number, number, false), now);
    }
    assert_eq!(picture(board.next(seat, &has_nothing(now), now)), (9, true));
    assert_eq!(board.newest.len(), 1);
}

#[test]
fn a_page_that_does_not_keep_up_is_sent_no_third_picture() {
    let (mut board, seat, now) = board();
    let mut sent = has_nothing(now);
    for number in 1..=2 {
        board.show(PLACE, shows(number, number, false), now);
        assert_eq!(picture(board.next(seat, &sent, now)).0, number);
        board.goes(seat, NonZeroU64::new(number).unwrap());
        sent = has_newest(&board, number, now);
    }
    for number in 3..=7 {
        board.show(PLACE, shows(number, number, false), now);
        assert!(board.next(seat, &sent, now).is_none());
    }
    // It has shown the first, so there is room for one, which is the newest.
    board.shown(seat, NonZeroU64::MIN);
    assert_eq!(picture(board.next(seat, &sent, now)), (7, false));
    // A word on the last tells of those before it too.
    board.goes(seat, NonZeroU64::new(3).unwrap());
    board.shown(seat, NonZeroU64::new(3).unwrap());
    assert!(board.seats[&seat].on_the_way.is_empty());
}

#[test]
fn a_picture_is_vouched_for_only_while_the_unit_goes_on() {
    let (mut board, seat, now) = board();
    board.show(PLACE, shows(1, 1, false), now);
    let sent = has_newest(&board, 1, now);
    let later = now + VOUCH;
    assert!(board.next(seat, &sent, later).is_none());
    board.show(PLACE, shows(1, 2, false), later);
    assert!(board.next(seat, &sent, now + VOUCH / 2).is_none());
    let still = board.next(seat, &sent, later);
    let is_right = matches!(
        &still,
        Some(Next::Still {
            is_paused: false,
            ..
        })
    );
    assert!(is_right, "{still:?}");
}

#[test]
fn a_picture_stays_while_the_simulator_is_paused() {
    let (mut board, seat, now) = board();
    board.show(PLACE, shows(1, 1, false), now);
    let sent = has_newest(&board, 1, now);
    let later = now + 10 * STALE;
    board.show(PLACE, shows(1, 1, true), later);
    let still = board.next(seat, &sent, later);
    let is_right = matches!(
        &still,
        Some(Next::Still {
            is_paused: true,
            ..
        })
    );
    assert!(is_right, "{still:?}");
}

#[test]
fn a_picture_that_nobody_vouches_for_goes_dark() {
    let (mut board, seat, now) = board();
    board.show(PLACE, shows(1, 1, false), now);
    let sent = has_newest(&board, 1, now);
    // The deck goes on showing the same step.
    board.show(PLACE, shows(1, 1, false), now + STALE);
    assert!(board.next(seat, &sent, now + STALE).is_none());
    let late = now + STALE + Duration::from_millis(1);
    assert!(matches!(board.next(seat, &sent, late), Some(Next::Dark)));
    // Once is enough, and another page is not sent the old picture either.
    assert!(board.next(seat, &has_nothing(now), late).is_none());
}

#[test]
fn after_a_dark_display_comes_a_whole_picture() {
    let (mut board, seat, now) = board();
    board.show(PLACE, shows(1, 1, false), now);
    let sent = has_newest(&board, 1, now);
    board.show(PLACE, None, now);
    assert!(matches!(board.next(seat, &sent, now), Some(Next::Dark)));
    board.show(PLACE, shows(2, 2, false), now);
    let dark = Sent {
        picture: None,
        ..sent
    };
    assert_eq!(picture(board.next(seat, &dark, now)), (2, true));
}

#[test]
fn a_page_that_asks_gets_a_whole_picture_at_once() {
    let (mut board, seat, now) = board();
    board.show(PLACE, shows(1, 1, false), now);
    let sent = has_newest(&board, 1, now);
    board.goes(seat, NonZeroU64::MIN);
    board.goes(seat, NonZeroU64::new(2).unwrap());
    assert!(board.next(seat, &sent, now).is_none());
    board.want_whole(seat);
    assert_eq!(picture(board.next(seat, &sent, now)), (1, true));
    assert!(board.next(seat, &sent, now).is_none(), "it asked once");
}

#[test]
fn pixels_are_kept_only_for_a_display_that_somebody_sees() {
    let (mut board, seat, now) = board();
    board.show(Place::RIGHT, shows(1, 1, false), now);
    assert!(board.newest.is_empty());
    board.show(PLACE, shows(1, 1, false), now);
    assert_eq!((board.newest.len(), board.lookers(PLACE)), (1, 1));
    board.leave(seat);
    board.show(PLACE, shows(2, 2, false), now);
    assert!(board.newest.is_empty() && board.is_empty());
}

#[test]
fn there_are_so_many_seats_and_one_that_is_left_is_free_again() {
    let mut board = Board::default();
    for seat in 0..SEATS {
        assert_eq!(board.sit(PLACE), Some(seat));
    }
    assert_eq!(board.sit(PLACE), None);
    board.leave(3);
    assert_eq!(board.sit(Place::RIGHT), Some(3));
}

#[test]
fn a_page_that_is_sent_away_hears_the_first_reason() {
    let (mut board, seat, now) = board();
    board.end(seat, Reason::Fault);
    board.end(seat, Reason::Ends);
    let next = board.next(seat, &has_nothing(now), now);
    assert!(matches!(next, Some(Next::Close(Reason::Fault))), "{next:?}");
}
