// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the deck sends.

use avionics_base::memory::List;

use super::*;
use crate::{Form, LARGEST, Offer, Picture, Reason, Texture};

fn offer(count: u64) -> FromDeck {
    let textures: Vec<Texture> = (0..count)
        .map(|at| Texture {
            bytes: 3_276_800,
            memory: at + 1,
            semaphore: at + 2,
        })
        .collect();
    FromDeck::Offer(Offer {
        process: 77,
        textures: List::try_from(textures.as_slice()).unwrap(),
    })
}

/// The part [3, 2] at [10, 20] of a picture that builds on number 8, before 5 more.
fn part() -> Picture {
    Picture::part_of((n(9), Some(n(8))), [40, 30], ([10, 20], [3, 2]), 5).unwrap()
}

#[test]
fn each_message_keeps_its_bytes() {
    let picture = [
        &[1, 1, 55, 0, 0, 0][..],
        &[9, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0],
        &[40, 0, 30, 0, 10, 0, 20, 0, 3, 0, 2, 0, 5, 0, 0],
    ]
    .concat();
    let offered = [
        &[5, 1, 29, 0, 0, 0, 77, 0, 0, 0, 1, 0, 0, 50, 0][..],
        &[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0],
    ]
    .concat();
    let mut png = picture.clone();
    // 31 bytes and a file of 300.
    png[2..4].copy_from_slice(&[75, 1]);
    png[36] = 1;
    let number = [&[8, 0, 0, 0, 5][..], &[0; 7]].concat();
    let numbered = |kind: u8| [&[kind, 1][..], &number].concat();
    for (sent, bytes) in [
        (FromDeck::Picture(part()), picture),
        (FromDeck::Picture(part().as_png(300).unwrap()), png),
        (FromDeck::Same(n(5)), numbered(2)),
        (FromDeck::Paused(n(5)), numbered(3)),
        (FromDeck::Dark, message(4, &[])),
        (offer(1), offered),
        (
            FromDeck::Ready {
                texture: 3,
                number: n(5),
            },
            message(6, &[5, 0, 0, 0, 0, 0, 0, 0, 3]),
        ),
        (FromDeck::Closing(Reason::OtherRun), message(127, &[1])),
    ] {
        assert_eq!(sent.packet().as_bytes(), bytes, "{sent:?}");
        assert_eq!(from_deck(&bytes), Ok(Some(sent)));
    }
}

#[test]
fn the_longest_offer_and_every_reason_are_understood() {
    let longest = offer(4);
    assert_eq!(from_deck(longest.packet().as_bytes()), Ok(Some(longest)));
    for (number, reason) in [
        (0, Reason::Ends),
        (1, Reason::OtherRun),
        (2, Reason::Replaced),
        (3, Reason::NoSuchPlace),
        (4, Reason::Fault),
        (5, Reason::Other(5)),
    ] {
        let closing = message(127, &[number]);
        assert_eq!(FromDeck::Closing(reason).packet().as_bytes(), closing);
        assert_eq!(FromCockpit::Closing(reason).packet().as_bytes(), closing);
        assert_eq!(from_deck(&closing), Ok(Some(FromDeck::Closing(reason))));
        let read = from_cockpit(&closing);
        assert_eq!(read, Ok(Some(FromCockpit::Closing(reason))));
    }
}

#[test]
fn a_picture_says_how_many_bytes_follow() {
    let whole = Picture::whole(n(1), [LARGEST, LARGEST]).unwrap();
    assert_eq!((whole.builds_on(), whole.more()), (None, 0));
    assert_eq!((whole.at(), whole.part()), ([0, 0], whole.size()));
    let most = whole.bytes();
    for picture in [
        whole,
        part(),
        part().as_png(1).unwrap(),
        part().as_png(most).unwrap(),
    ] {
        let packet = FromDeck::Picture(picture).packet();
        let (head, body) = apart(packet.as_bytes(), End::Deck).unwrap();
        assert_eq!(head.fields(), body.len());
        assert_eq!(head.rest(), picture.bytes());
        let read = FromDeck::read(&head, body);
        assert_eq!(read, Ok(Some(FromDeck::Picture(picture))));
    }
    assert_eq!((part().bytes(), part().form()), (24, Form::Pixels));
    assert_eq!((part().number(), part().builds_on()), (n(9), Some(n(8))));
    assert_eq!((part().size(), part().at()), ([40, 30], [10, 20]));
    assert_eq!((part().part(), part().more()), ([3, 2], 5));
    assert_eq!(part().as_png(0), None);
    assert_eq!(part().as_png(most + 1), None);
}

#[test]
fn a_part_lies_in_the_picture_and_builds_on_an_older_one() {
    let size = [40, 30];
    let picture = |older, at, part| Picture::part_of((n(2), older), size, (at, part), 0);
    assert!(picture(Some(n(1)), [37, 28], [3, 2]).is_some());
    assert!(picture(None, [37, 28], [3, 2]).is_some());
    for (at, part) in [
        ([38, 28], [3, 2]),
        ([37, 29], [3, 2]),
        ([0, 0], [0, 2]),
        ([0, 0], [3, 0]),
        ([u16::MAX, 0], [3, 2]),
    ] {
        assert_eq!(picture(None, at, part), None);
    }
    for older in [2, 3] {
        assert_eq!(picture(Some(n(older)), [0, 0], size), None);
    }
    for size in [[0, 30], [40, 0], [LARGEST + 1, 1], [1, LARGEST + 1]] {
        assert_eq!(Picture::whole(n(1), size), None);
    }
}

#[test]
fn what_no_deck_says_is_refused() {
    let good = FromDeck::Picture(part()).packet().as_bytes().to_vec();
    let with = |at: usize, byte: u8| {
        let mut bytes = good.clone();
        bytes[at] = byte;
        bytes
    };
    let mut wrong = std::vec![
        // One pixel more, no number, a picture older than its base, a part that is outside, no form.
        with(2, 59),
        with(6, 0),
        with(6, 7),
        with(26, 38),
        with(36, 2),
        message(2, &[0; 8]),
        message(5, &[0, 0, 0, 0, 0]),
        message(5, &[&[0, 0, 0, 0, 5][..], &[0; 120]].concat()),
        message(6, &[5, 0, 0, 0, 0, 0, 0, 0, 4]),
    ];
    // Every message that ends too soon.
    for sent in [FromDeck::Same(n(5)), FromDeck::Paused(n(5)), offer(2)] {
        let whole = sent.packet().as_bytes().to_vec();
        wrong.extend((0..whole.len() - HEAD).map(|end| message(whole[0], &whole[HEAD..][..end])));
    }
    wrong.extend((0..31).map(|end| message(1, &good[HEAD..][..end])));
    for bytes in wrong {
        let read = from_deck(&bytes);
        assert!(matches!(read, Err(Fault::Wrong(_))), "{bytes:?}: {read:?}");
    }
}
