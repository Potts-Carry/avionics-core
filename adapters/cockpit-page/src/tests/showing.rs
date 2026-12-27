// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo

use cockpit_link::{FromCockpit, FromDeck, Picture, Reason};

use super::browser::{Browser, Said};
use super::*;

fn picture(browser: &mut Browser) -> (Picture, Vec<u8>) {
    match browser.word() {
        Some((FromDeck::Picture(picture), file)) => (picture, file),
        other => panic!("{other:?}"),
    }
}

/// The colour of the only pixel that a part has, or of its first.
fn colour(file: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    pixels[..3].to_vec()
}

#[test]
fn a_page_shows_what_the_deck_shows() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    pages.show(LEFT, shows(&[7; BYTES], 5));
    let (first, file) = picture(&mut browser);
    assert_eq!(
        (first.size(), first.part(), first.builds_on()),
        (SIZE, SIZE, None)
    );
    assert_eq!(colour(&file), [7; 3]);
    // Then only what is different.
    let mut next = [7; BYTES];
    next[40 * 4 * 2 + 4..][..3].copy_from_slice(&[1, 2, 3]);
    pages.show(LEFT, shows(&next, 6));
    let (second, file) = picture(&mut browser);
    assert_eq!(second.builds_on(), Some(first.number()));
    assert_eq!((second.at(), second.part()), ([1, 2], [1, 1]));
    assert_eq!(colour(&file), [1, 2, 3]);
}

#[test]
fn each_page_shows_its_own_display() {
    let pages = pages();
    let mut left = Browser::looking(&pages, LEFT);
    let mut right = Browser::looking(&pages, RIGHT);
    pages.show(LEFT, shows(&[1; BYTES], 1));
    pages.show(RIGHT, shows(&[2; BYTES], 1));
    assert_eq!(colour(&picture(&mut left).1), [1; 3]);
    assert_eq!(colour(&picture(&mut right).1), [2; 3]);
}

#[test]
fn a_page_that_does_not_keep_up_gets_the_newest_picture() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    let show = |number: u8| pages.show(LEFT, shows(&[number; BYTES], number.into()));
    show(1);
    let first = picture(&mut browser).0;
    show(2);
    let second = picture(&mut browser).0;
    for number in 3..=200 {
        show(number);
    }
    // It has shown the first two only now.
    browser.say(FromCockpit::Shown(first.number()));
    browser.say(FromCockpit::Shown(second.number()));
    let (third, file) = picture(&mut browser);
    assert_eq!(colour(&file), [200; 3]);
    assert_eq!(third.number().get(), 3);
}

#[test]
fn a_page_that_has_lost_its_picture_gets_a_whole_one() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    pages.show(LEFT, shows(&[1; BYTES], 1));
    picture(&mut browser);
    browser.say(FromCockpit::WantsWhole);
    let (again, file) = picture(&mut browser);
    assert_eq!((again.builds_on(), again.part()), (None, SIZE));
    assert_eq!(colour(&file), [1; 3]);
}

#[test]
fn a_picture_is_vouched_for_as_long_as_the_unit_goes_on() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    pages.show(LEFT, shows(&[1; BYTES], 1));
    let number = picture(&mut browser).0.number();
    let same = Shows {
        number: 1,
        rgba: &[1; BYTES],
        steps: 2,
        paused: false,
    };
    pages.show(LEFT, Some(same));
    assert_eq!(browser.word().unwrap().0, FromDeck::Same(number));
    let paused = Shows {
        paused: true,
        ..same
    };
    pages.show(LEFT, Some(paused));
    assert_eq!(browser.word().unwrap().0, FromDeck::Paused(number));
    // The deck hangs: nobody asks it to show anything any more.
    let mut last = browser.word().unwrap().0;
    while last == FromDeck::Paused(number) {
        last = browser.word().unwrap().0;
    }
    assert_eq!(last, FromDeck::Dark);
}

#[test]
fn another_picture_that_looks_the_same_is_not_sent_again() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    pages.show(LEFT, shows(&[1; BYTES], 1));
    let number = picture(&mut browser).0.number();
    pages.show(LEFT, shows(&[1; BYTES], 2));
    assert_eq!(browser.word().unwrap().0, FromDeck::Same(number));
}

#[test]
fn a_picture_of_another_size_is_not_sent() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    pages.show(Place::THIRD, shows(&[1; BYTES], 1));
    for wrong in [&[1; BYTES - 4][..], &[1; BYTES + 4]] {
        pages.show(LEFT, shows(wrong, 1));
        // Long enough that it would be on its way.
        std::thread::sleep(Duration::from_millis(200));
    }
    pages.show(LEFT, shows(&[2; BYTES], 2));
    assert_eq!(colour(&picture(&mut browser).1), [2; 3]);
}

#[test]
fn every_page_is_told_that_the_deck_ends() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    drop(pages);
    let end = FromDeck::Closing(Reason::Ends);
    assert_eq!(browser.word(), Some((end, Vec::new())));
    assert_eq!(browser.hear(), Said::End);
}

#[test]
fn a_page_that_takes_nothing_holds_up_nobody() {
    let pages = pages();
    let mut stuck = Browser::looking(&pages, LEFT);
    let mut other = Browser::looking(&pages, LEFT);
    until("two seats", || pages.lookers(LEFT) == 2);
    let begun = Instant::now();
    // Whatever is asked for goes into the pipe of the one that does not read.
    for number in 1..=50 {
        stuck.say(FromCockpit::WantsWhole);
        pages.show(LEFT, shows(&[number; BYTES], number.into()));
        let (picture, file) = picture(&mut other);
        assert_eq!(colour(&file), [number; 3]);
        other.say(FromCockpit::Shown(picture.number()));
    }
    assert!(
        begun.elapsed() < Duration::from_secs(5),
        "{:?}",
        begun.elapsed()
    );
}
