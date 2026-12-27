// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

const RIGHT: &str = "012345";

fn pairing() -> Pairing {
    Pairing::new(Some(Code::of(7_012_345)))
}

fn paired(pairing: &mut Pairing, now: Instant) -> Token {
    match pairing.offer(RIGHT, now) {
        Answer::Paired(token) => token,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_code_has_six_figures_and_spaces_around_it_mean_nothing() {
    assert_eq!(Code::of(7_012_345).figures(), RIGHT);
    let mut pairing = pairing();
    let answer = pairing.offer(" 012345\n", Instant::now());
    assert!(matches!(answer, Answer::Paired(_)));
    for wrong in ["", "12345", "0123456", "012 345"] {
        assert_eq!(pairing.offer(wrong, Instant::now()), Answer::Wrong);
    }
}

#[test]
fn every_device_gets_a_token_of_its_own_and_the_code_goes_on_holding() {
    let (mut pairing, now) = (pairing(), Instant::now());
    let first = paired(&mut pairing, now);
    let second = paired(&mut pairing, now);
    assert_ne!(first, second);
    assert_eq!(first.letters().len(), 32);
    assert!(pairing.is_paired(&first.letters()) && pairing.is_paired(&second.letters()));
    assert_eq!(pairing.count(), 2);
}

#[test]
fn nothing_but_a_whole_token_lets_in() {
    let (mut pairing, now) = (pairing(), Instant::now());
    assert!(!pairing.is_paired(""));
    let token = paired(&mut pairing, now).letters();
    let longer = format!("{token}0");
    let mut other = token.clone();
    let last = if other.pop() == Some('0') { '1' } else { '0' };
    other.push(last);
    for wrong in ["", RIGHT, &token[..31], &longer, &other] {
        assert!(!pairing.is_paired(wrong), "{wrong}");
    }
}

#[test]
fn a_device_can_keep_a_token_as_letters() {
    let token = paired(&mut pairing(), Instant::now());
    assert_eq!(Token::of(&token.letters()), Some(token.clone()));
    let letters = token.letters();
    let signed = format!("+{}", &letters[1..]);
    let wide = format!("é{}", &letters[2..]);
    for wrong in ["", &letters[1..], &format!("{letters}0"), &signed, &wide] {
        assert_eq!(Token::of(wrong), None, "{wrong}");
    }
}

#[test]
fn five_wrong_codes_make_a_pause_that_the_right_one_does_not_end() {
    let (mut pairing, now) = (pairing(), Instant::now());
    for _ in 0..WRONG_CODES {
        assert_eq!(pairing.offer("000000", now), Answer::Wrong);
    }
    let minute = Duration::from_secs(60);
    assert_eq!(pairing.offer(RIGHT, now), Answer::Paused(minute));
    let last = now + PAUSE - Duration::from_millis(1);
    assert_eq!(
        pairing.offer(RIGHT, last),
        Answer::Paused(Duration::from_millis(1))
    );
    paired(&mut pairing, now + PAUSE);
}

#[test]
fn after_a_pause_there_are_five_again() {
    let (mut pairing, now) = (pairing(), Instant::now());
    for _ in 0..WRONG_CODES {
        pairing.offer("000000", now);
    }
    let later = now + PAUSE;
    for _ in 1..WRONG_CODES {
        assert_eq!(pairing.offer("000000", later), Answer::Wrong);
    }
    paired(&mut pairing, later);
}

#[test]
fn a_right_code_forgets_the_wrong_ones_before_it() {
    let (mut pairing, now) = (pairing(), Instant::now());
    for _ in 0..3 {
        for _ in 1..WRONG_CODES {
            assert_eq!(pairing.offer("000000", now), Answer::Wrong);
        }
        paired(&mut pairing, now);
    }
}

#[test]
fn a_pause_does_not_concern_who_is_paired() {
    let (mut pairing, now) = (pairing(), Instant::now());
    let token = paired(&mut pairing, now).letters();
    for _ in 0..WRONG_CODES {
        pairing.offer("000000", now);
    }
    assert!(matches!(pairing.offer(RIGHT, now), Answer::Paused(_)));
    assert!(pairing.is_paired(&token));
}

#[test]
fn the_first_of_too_many_devices_is_forgotten() {
    let (mut pairing, now) = (pairing(), Instant::now());
    let tokens: Vec<String> = (0..=MOST_PAIRED)
        .map(|_| paired(&mut pairing, now).letters())
        .collect();
    assert_eq!(pairing.count(), MOST_PAIRED);
    assert!(!pairing.is_paired(&tokens[0]));
    assert!(tokens[1..].iter().all(|token| pairing.is_paired(token)));
}

#[test]
fn without_a_code_nobody_is_let_in() {
    let mut pairing = Pairing::new(None);
    for typed in ["", "000000", RIGHT] {
        assert_eq!(pairing.offer(typed, Instant::now()), Answer::Closed);
    }
    assert_eq!(pairing.count(), 0);
}

#[test]
fn a_wish_for_the_code_is_told_once() {
    let mut pairing = pairing();
    assert!(!pairing.take_code_wanted());
    pairing.want_code();
    pairing.want_code();
    assert!(pairing.take_code_wanted());
    assert!(!pairing.take_code_wanted());
}

#[test]
fn neither_the_code_nor_a_token_is_written_in_a_log() {
    let (mut pairing, now) = (pairing(), Instant::now());
    let answer = pairing.offer(RIGHT, now);
    let Answer::Paired(token) = &answer else {
        panic!("{answer:?}")
    };
    let log = format!("{pairing:?} {answer:?} {token:?} {:?}", pairing.code());
    assert!(
        !log.contains("12345") && !log.contains(&token.letters()),
        "{log}"
    );
    // Nor its bytes as numbers.
    assert_eq!(format!("{token:?}"), "Token(..)");
}

#[test]
fn a_new_code_comes_from_the_system() {
    let codes: std::collections::BTreeSet<String> =
        (0..20).map(|_| Code::new().unwrap().figures()).collect();
    assert!(codes.len() > 15, "{codes:?}");
}
