// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One browser: what it asks for, whether it is let in, what its page does and is shown.

mod writing;

use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use avionics_base::memory::List;
use cockpit_link::{
    CockpitGreeting, DeckGreeting, End as Side, Fault, Form, FromCockpit, FromDeck, HEAD, Head,
    Label, OPENING, Opening, Place, Player, Reason, Versions,
};
use glass_pairing::Answer;

use crate::deck::Display;
use crate::error::End;
use crate::lock::locked;
use crate::pages::Shared;
use crate::request::{self, Given};
use crate::socket::{Message, Socket, Until};

/// By then a browser that has called must have asked, given its token or the code, and said which
/// display it shows. The crew types the code before the page calls.
const GREETED: Duration = Duration::from_secs(10);
/// A page says something at least twice a second; one this quiet is gone. So is one that takes nothing
/// for as long.
const QUIET: Duration = Duration::from_secs(5);

/// Attends to a browser that has called, until it is gone.
pub(crate) fn attend(mut stream: TcpStream, shared: &Arc<Shared>) -> Result<(), End> {
    let until = Instant::now() + GREETED;
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(QUIET))?;
    let at = stream.local_addr()?;
    let request = request::read(&mut Until(&stream, until))?;
    let given = request::answer(&request, at);
    given.write(&mut stream)?;
    if !matches!(given, Given::Socket { .. }) {
        return Ok(());
    }
    let socket = Arc::new(Socket::new(stream));
    let ended = if let_in(&socket, shared, until)? {
        sit(&socket, shared, until)
    } else {
        Ok(())
    };
    socket.farewell();
    ended
}

/// Asks for the token or the code, and tells whether the browser has given one that is right.
fn let_in(socket: &Socket, shared: &Shared, until: Instant) -> Result<bool, End> {
    const ORDER: End = End::Foreign("a page says first who it is");
    let Message::Text(said) = socket.read(until)? else {
        return Err(ORDER);
    };
    let (word, given) = said.split_once(' ').ok_or(ORDER)?;
    let mut pairing = locked(&shared.pairing);
    let token = match word {
        "token" if pairing.is_paired(given) => Ok(given.to_owned()),
        "token" => {
            pairing.want_code();
            Err("unpaired".to_owned())
        }
        "code" => match pairing.offer(given, Instant::now()) {
            Answer::Paired(token) => Ok(token.letters()),
            Answer::Wrong => Err("wrong".to_owned()),
            // A second that has begun counts.
            Answer::Paused(left) => Err(format!("paused {}", left.as_secs().saturating_add(1))),
            Answer::Closed => Err("closed".to_owned()),
        },
        _ => return Err(ORDER),
    };
    drop(pairing);
    match token {
        Ok(token) => socket.say(&format!("token {token}\n{}", shared.deck.lines()))?,
        Err(why) => {
            socket.say(&why)?;
            (shared.bell)();
            return Ok(false);
        }
    }
    Ok(true)
}

/// Gives the page a seat before the display it asks for, until it is gone.
fn sit(socket: &Arc<Socket>, shared: &Arc<Shared>, until: Instant) -> Result<(), End> {
    let Message::Bytes(greeting) = socket.read(until)? else {
        return Err(End::Foreign("a page greets as a cockpit does"));
    };
    let place = greeted(&greeting)?;
    // The page has been told of them all, with their names.
    let mut places = List::new();
    for display in &shared.deck.displays {
        places.push(display.place).ok();
    }
    let greeting = DeckGreeting {
        player: Player::Elsewhere,
        deck: Label::new("deck").unwrap_or_default(),
        places,
    };
    socket.write(greeting.packet(Versions::OURS).as_bytes(), &[])?;
    let Some(display) = shared.deck.display(place) else {
        let why = FromDeck::Closing(Reason::NoSuchPlace).packet();
        return Ok(socket.write(why.as_bytes(), &[])?);
    };
    let seat = locked(&shared.board).sit(place);
    let Some(seat) = seat else {
        return Ok(socket.say("full")?);
    };
    (shared.bell)();
    let ended = std::thread::scope(|scope| {
        let writing = std::thread::Builder::new()
            .name("page writer".to_owned())
            .spawn_scoped(scope, || writing::write(socket, shared, seat, display));
        let ended = writing
            .map_err(End::Broken)
            .and_then(|_| listen(socket, shared, seat, display));
        if matches!(ended, Err(End::Gone | End::Broken(_))) {
            // The writer does not wait for a browser that is gone.
            socket.hang_up();
        }
        locked(&shared.hands).let_go(seat);
        (shared.bell)();
        let reason = if matches!(ended, Err(End::Foreign(_) | End::Fault(_))) {
            Reason::Fault
        } else {
            Reason::Ends
        };
        locked(&shared.board).end(seat, reason);
        shared.turn.notify_all();
        ended
    });
    locked(&shared.board).leave(seat);
    ended
}

/// The display that a page asks for in its greeting.
fn greeted(greeting: &[u8]) -> Result<Place, End> {
    const SHORT: End = End::Foreign("a greeting is of another length");
    let (opening, body) = greeting.split_first_chunk::<OPENING>().ok_or(SHORT)?;
    let opening = Opening::read(*opening)?;
    opening.agree(Versions::OURS)?;
    if opening.length() != body.len() {
        return Err(SHORT);
    }
    let greeting = CockpitGreeting::read(body)?;
    if greeting.form != Form::Png {
        return Err(End::Foreign("a page takes PNG files"));
    }
    Ok(greeting.place)
}

/// Hears what the page says, until it is gone.
fn listen(socket: &Socket, shared: &Shared, seat: u8, display: &Display) -> Result<(), End> {
    loop {
        let Message::Bytes(message) = socket.read(Instant::now() + QUIET)? else {
            return Err(End::Foreign("a page greets once"));
        };
        let Some(said) = said(&message)? else {
            continue;
        };
        if matches!(said, FromCockpit::Closing(_)) {
            return Ok(());
        }
        hear(shared, seat, display, said)?;
    }
}

/// The word of the link in a message, if it is known here.
fn said(message: &[u8]) -> Result<Option<FromCockpit>, End> {
    const LENGTH: End = End::Fault(Fault::Wrong("a message is of another length"));
    let (head, body) = message.split_first_chunk::<HEAD>().ok_or(LENGTH)?;
    let head = Head::read(*head, Side::Cockpit)?;
    if head.fields().saturating_add(head.rest()) != body.len() {
        return Err(LENGTH);
    }
    let fields = body.get(..head.fields()).ok_or(LENGTH)?;
    Ok(FromCockpit::read(&head, fields)?)
}

fn hear(shared: &Shared, seat: u8, display: &Display, said: FromCockpit) -> Result<(), End> {
    let on = (display.place, display.size);
    match said {
        FromCockpit::Here => return Ok(()),
        FromCockpit::Shown(number) => {
            locked(&shared.board).shown(seat, number);
            shared.turn.notify_all();
            return Ok(());
        }
        FromCockpit::WantsWhole => {
            locked(&shared.board).want_whole(seat);
            shared.turn.notify_all();
            return Ok(());
        }
        FromCockpit::Hand(hand) if display.has(&hand) => {
            locked(&shared.hands).hand(seat, display.place, hand);
        }
        FromCockpit::Touch { finger, phase, at } => {
            locked(&shared.hands).touch(seat, on, (finger, phase, at));
        }
        FromCockpit::Wheel { at, rows } => locked(&shared.hands).wheel(on, at, rows),
        // A page is no cockpit: it knows nothing of the supply, of a pause or of the yoke.
        _ => return Err(End::Foreign("a page has no word in this")),
    }
    (shared.bell)();
    Ok(())
}
