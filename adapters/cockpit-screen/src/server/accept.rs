// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Letting the cockpit in.

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;

use cockpit_link::{CockpitGreeting, Form, LONGEST_BODY, Reason, Versions};

use super::links::Links;
use super::viewer::Viewer;
use super::{Heard, LOOK, QUIET, Sent, Shared};
use crate::{CockpitError, Stamp, locked, message};

/// Lets in whoever calls, until the server ends.
pub(super) fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    let mut call = 0_u64;
    while !shared.stop.load(Ordering::Relaxed) {
        let Ok((stream, _)) = listener.accept() else {
            std::thread::sleep(LOOK);
            continue;
        };
        call = call.wrapping_add(1);
        // Without a thread the cockpit is not let in, and calls again.
        take(stream, call, shared).ok();
    }
}

/// Attends to `stream`, which was the `call`th to come, in a thread of its own for as long as it lasts.
pub(super) fn take(
    stream: TcpStream,
    call: u64,
    shared: &Arc<Shared>,
) -> std::io::Result<JoinHandle<()>> {
    let shared = Arc::clone(shared);
    std::thread::Builder::new()
        .name("cockpit hands".to_owned())
        .spawn(move || {
            // A link that breaks is told of by its end.
            if let Err(CockpitError::Fault(fault)) = attend(stream, call, &shared) {
                shared.note(Heard::Unfit(fault));
                (shared.bell)();
            }
        })
}

/// Greets the cockpit on `stream`, shows it the pictures and hears it until it leaves.
fn attend(mut stream: TcpStream, call: u64, shared: &Shared) -> Result<(), CockpitError> {
    // On some systems it is as the listener is.
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(QUIET))?;
    stream.set_write_timeout(Some(QUIET))?;
    let opening = message::opening(&mut stream)?;
    // Also when there is no version in common, so that the cockpit can say so as well.
    stream.write_all(shared.greeting.packet(Versions::OURS).as_bytes())?;
    opening.agree(Versions::OURS)?;
    let mut body = [0; LONGEST_BODY];
    let body = message::filled(&mut stream, opening.length(), &mut body)?;
    let greeting = CockpitGreeting::read(body)?;
    let place = greeting.place;
    let viewer = Arc::new(Viewer::new(stream, &greeting));
    let link = match let_in(&greeting, call, &viewer, shared) {
        Ok(link) => link,
        Err(reason) => {
            (shared.bell)();
            viewer.refuse(reason);
            return Ok(());
        }
    };
    (shared.bell)();
    let ended = viewer.serve(
        |said| shared.hear(place, link, said),
        &shared.bell,
        |deck, link, began| {
            let ended = Stamp::now();
            shared.sent.note(Sent {
                place,
                deck,
                link,
                began,
                ended,
            });
        },
    );
    let mut links = locked(&shared.links);
    // A newer link has said so already.
    if links.remove(place, link) {
        shared.leave(place);
    }
    drop(links);
    (shared.bell)();
    ended
}

/// The number of the new link, or why there is none, which is noted if it is news.
fn let_in(
    greeting: &CockpitGreeting,
    call: u64,
    viewer: &Arc<Viewer>,
    shared: &Shared,
) -> Result<u32, Reason> {
    let mut links = locked(&shared.links);
    let link = give_place(greeting, call, viewer, shared, &mut links);
    if let Err(reason) = link
        // The later call has been told of.
        && reason != Reason::Replaced
        && links.refuse(greeting, reason)
    {
        let greeting = greeting.clone();
        shared.note(Heard::Refused { greeting, reason });
    }
    link
}

fn give_place(
    greeting: &CockpitGreeting,
    call: u64,
    viewer: &Arc<Viewer>,
    shared: &Shared,
    links: &mut Links,
) -> Result<u32, Reason> {
    let mut places = shared.greeting.places.iter();
    if !places.any(|place| *place == greeting.place) {
        return Err(Reason::NoSuchPlace);
    }
    if greeting.size.is_some() && greeting.form != Form::Pixels {
        return Err(Reason::Fault);
    }
    if shared.stop.load(Ordering::Relaxed) {
        return Err(Reason::Ends);
    }
    let (link, before) = links.add(greeting, call, viewer)?;
    if let Some(before) = before {
        before.close(Reason::Replaced);
        shared.leave(greeting.place);
    }
    shared.note(Heard::Arrived(greeting.clone()));
    Ok(link)
}
