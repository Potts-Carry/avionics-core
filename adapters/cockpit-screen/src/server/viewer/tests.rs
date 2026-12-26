// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is sent of that which waits.

use std::net::TcpListener;
use std::time::Duration;

use avionics_base::memory::Name;
use cockpit_link::{Form, Place};

use super::*;

fn greeting() -> CockpitGreeting {
    CockpitGreeting {
        place: Place::LEFT,
        size: Some([4, 2]),
        form: Form::Pixels,
        run: None,
        plays_sound: false,
        simulator: Name::new("a simulator").unwrap(),
    }
}

#[test]
fn what_waits_is_dropped_for_a_newer_picture_in_a_texture() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let viewer = Viewer::new(stream, &greeting());
    let device = [7; 16];
    {
        let mut lending = locked(&viewer.lending);
        lending.named(device);
        lending.offered(2);
        lending.answered(true);
    }
    // Nothing writes, so all of this waits.
    for texture in 0..2 {
        viewer.send(Next::Picture(1, Arc::default()));
        viewer.post(|outbox| outbox.again = true);
        assert_eq!(viewer.turn(1, Some(device)), Turn::Into(texture));
        assert!(viewer.send_lent(texture, 2));
    }
    // Each picture in a texture is told of, for the cockpit has to wait on it.
    assert!(matches!(viewer.job(), Job::Lent(2, 0)));
    assert!(matches!(viewer.job(), Job::Lent(2, 1)));
    let outbox = locked(&viewer.outbox);
    assert!(outbox.next.is_none(), "an older picture comes after it");
    assert!(!outbox.again, "an older picture comes once more");
}

/// A viewer at one end of a link, and the other end.
fn linked() -> (Viewer, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (theirs, _) = listener.accept().unwrap();
    let patience = Duration::from_secs(20);
    theirs.set_read_timeout(Some(patience)).unwrap();
    (Viewer::new(stream, &greeting()), theirs)
}

/// Ends the thread that writes also when a test fails, which would wait for it otherwise.
struct Ends<'a>(&'a Viewer);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        self.0.close(Reason::Ends);
    }
}

#[test]
fn a_waiting_picture_is_sent_whole_to_a_cockpit_that_wants_the_whole() {
    let (viewer, mut theirs) = linked();
    let mut said = || {
        let mut body = [0; LONGEST_BODY];
        let (head, fields) = message::next(&mut theirs, End::Deck, &mut body).unwrap();
        let Some(FromDeck::Picture(picture)) = FromDeck::read(&head, fields).unwrap() else {
            panic!("no picture");
        };
        theirs.read_exact(&mut vec![0; picture.bytes()]).unwrap();
        (picture.builds_on().map(NonZeroU64::get), picture.part())
    };
    let picture = |number: u8| {
        let mut rgba = vec![1; 32];
        rgba[0] = number;
        Next::Picture(number.into(), Arc::new(rgba))
    };
    std::thread::scope(|scope| {
        let writing = scope.spawn(|| viewer.write(|_, _, _| {}));
        let _ends = Ends(&viewer);
        viewer.send(picture(1));
        assert_eq!(said(), (None, [4, 2]));
        viewer.send(picture(2));
        assert_eq!(said(), (Some(1), [1, 1]));
        // Both are there at once, so the thread that writes cannot come between them.
        viewer.post(|outbox| {
            outbox.next = Some(picture(3));
            outbox.again = true;
        });
        assert_eq!(said(), (None, [4, 2]));
        // The wish is granted once.
        viewer.send(picture(4));
        assert_eq!(said(), (Some(3), [1, 1]));
        viewer.close(Reason::Ends);
        assert!(writing.join().unwrap().is_ok());
    });
}

#[test]
fn a_wish_for_the_whole_waits_for_a_picture() {
    let (viewer, _theirs) = linked();
    for next in [Next::Dark, Next::Same, Next::Paused] {
        viewer.post(|outbox| {
            outbox.next = Some(next.clone());
            outbox.again = true;
        });
        let job = viewer.job();
        assert!(matches!(job, Job::Dark | Job::Same | Job::Paused));
        viewer.send(Next::Picture(1, Arc::default()));
        let job = viewer.job();
        assert!(
            matches!(job, Job::Picture { is_whole: true, .. }),
            "{next:?}"
        );
        assert!(!locked(&viewer.outbox).again);
    }
}
