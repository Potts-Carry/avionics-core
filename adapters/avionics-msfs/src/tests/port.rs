// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A stand-in for the simulator: its SimConnect port, by the bytes that go over it, and its
//! simulation variables.
//!
//! It reads the orders by their layout and not with the code that writes them, so that an
//! error there is not made twice.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};

const VERSION: u32 = 6;

/// A variable on a list: its number there and its name.
#[derive(Debug, Clone)]
struct Datum {
    number: u32,
    name: String,
}

/// The program that is connected, and what it has asked for.
#[derive(Debug)]
struct Client {
    socket: TcpStream,
    bytes: Vec<u8>,
    lists: BTreeMap<u32, Vec<Datum>>,
    events: BTreeMap<u32, String>,
    system: BTreeMap<String, u32>,
    /// The group and the event of each that is listened to, and the priority of each group.
    heard: Vec<(u32, u32)>,
    ranks: BTreeMap<u32, u32>,
    /// The request and the list for each period.
    requests: Vec<(u32, u32, u32)>,
}

/// The simulator.
#[derive(Debug)]
pub(crate) struct Port {
    listener: TcpListener,
    client: Option<Client>,
    /// The variables; those not named are ones the aircraft does not have.
    pub(crate) variables: BTreeMap<String, f64>,
    /// The key events it was sent.
    pub(crate) keys: Vec<(String, u32)>,
    paused: bool,
}

impl Port {
    /// Listens where nothing else does.
    pub(crate) fn start() -> Self {
        Self::on(TcpListener::bind("127.0.0.1:0").unwrap())
    }

    pub(crate) fn on(listener: TcpListener) -> Self {
        listener.set_nonblocking(true).unwrap();
        Self {
            listener,
            client: None,
            variables: BTreeMap::new(),
            keys: Vec::new(),
            paused: false,
        }
    }

    pub(crate) fn address(&self) -> SocketAddr {
        self.listener.local_addr().unwrap()
    }

    /// Closes it, telling the program so if it is closed as a user does, and starts it again
    /// at the same place.
    pub(crate) fn start_again(&mut self, orderly: bool) {
        if orderly {
            self.tell(3, &[]);
        }
        self.client = None;
        let listener = self.listener.try_clone().unwrap();
        *self = Self::on(listener);
    }

    /// Ends the connection, and flies on.
    pub(crate) fn cut_off(&mut self) {
        self.client = None;
    }

    /// Whether a program is connected that has asked for the frames.
    pub(crate) fn is_asked(&self) -> bool {
        let asked = |client: &Client| client.requests.iter().any(|request| request.2 == 3);
        self.client.as_ref().is_some_and(asked)
    }

    /// Takes whoever calls, and every order that has come.
    pub(crate) fn attend(&mut self) {
        if let Ok((socket, _)) = self.listener.accept() {
            socket.set_nonblocking(true).unwrap();
            self.client = Some(Client {
                socket,
                bytes: Vec::new(),
                lists: BTreeMap::new(),
                events: BTreeMap::new(),
                system: BTreeMap::new(),
                heard: Vec::new(),
                ranks: BTreeMap::new(),
                requests: Vec::new(),
            });
        }
        while let Some(order) = self.next_order() {
            self.follow(&order);
        }
    }

    fn next_order(&mut self) -> Option<Vec<u8>> {
        let client = self.client.as_mut()?;
        let mut buffer = [0; 4_096];
        loop {
            let length = client
                .bytes
                .get(..4)
                .map(|_| word(&client.bytes, 0) as usize);
            if let Some(length) = length.filter(|length| client.bytes.len() >= *length) {
                assert!(length >= 16);
                let rest = client.bytes.split_off(length);
                return Some(std::mem::replace(&mut client.bytes, rest));
            }
            match client.socket.read(&mut buffer) {
                Ok(0) => return None,
                Ok(read) => client.bytes.extend(&buffer[..read]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return None,
                Err(_) => {
                    self.client = None;
                    return None;
                }
            }
        }
    }

    fn follow(&mut self, order: &[u8]) {
        assert_eq!(word(order, 4), VERSION);
        let client = self.client.as_mut().unwrap();
        match word(order, 8) {
            0xF000_0001 => {
                assert_eq!(order.len(), 296);
                assert_eq!(&order[277..280], b"RS\0");
                let mut body = vec![0; 256 + 40];
                // As the simulator answers.
                body[..7].copy_from_slice(b"SunRise");
                let numbers = words(&[12, 2, 282_174, 999, 12, 2, 0, 0, 64, 0]);
                body[256..].copy_from_slice(&numbers);
                self.tell(2, &body);
            }
            0xF000_0004 => {
                client.events.insert(word(order, 16), text(&order[20..276]));
            }
            0xF000_0005 => {
                assert_eq!(word(order, 16), 0, "the user's aircraft");
                let name = client.events[&word(order, 20)].clone();
                let (value, priority) = (word(order, 24), word(order, 28));
                assert_eq!(word(order, 32), 0x10, "a priority");
                assert_eq!(priority, 1, "the highest");
                self.press(&name, value);
                self.keys.push((name, value));
            }
            0xF000_0007 => {
                assert_eq!(word(order, 24), 0, "nothing is taken from others");
                client.heard.push((word(order, 16), word(order, 20)));
            }
            0xF000_0009 => {
                client.ranks.insert(word(order, 16), word(order, 20));
            }
            0xF000_000C => client
                .lists
                .entry(word(order, 16))
                .or_default()
                .push(Datum {
                    name: text(&order[20..276]),
                    number: word(order, 540),
                }),
            0xF000_000E => {
                assert_eq!(word(order, 32), 2, "tagged");
                let request = (word(order, 16), word(order, 20), word(order, 28));
                client.requests.push(request);
            }
            0xF000_0017 => {
                let (event, name) = (word(order, 16), text(&order[20..276]));
                let value = u32::from(name == "Sim" || self.paused);
                client.system.insert(name, event);
                self.tell(4, &words(&[u32::MAX, event, value]));
            }
            other => panic!("order {other:#x} is not known"),
        }
    }

    /// Sends a frame of the variables as they are.
    pub(crate) fn send(&mut self) {
        let variables = self.variables.clone();
        self.send_data(3, |name| Some(variables.get(name)?.to_le_bytes().to_vec()));
    }

    /// Another second has gone by, in which the aircraft is this one.
    pub(crate) fn name(&mut self, title: &str) {
        let mut text = title.as_bytes().to_vec();
        text.resize(32, 0);
        let variables = self.variables.clone();
        self.send_data(4, |name| match name {
            "TITLE" => Some(text.clone()),
            _ => Some(variables.get(name)?.to_le_bytes().to_vec()),
        });
    }

    /// Answers the requests of this `period` with what `told` gives for a name.
    fn send_data(&mut self, period: u32, told: impl Fn(&str) -> Option<Vec<u8>>) {
        let client = self.client.as_ref().expect("nobody is connected");
        let requests = client.requests.iter().filter(|request| request.2 == period);
        let mut bodies = Vec::new();
        for (request, list, _) in requests {
            let mut count = 0_u32;
            let mut values = Vec::new();
            for datum in &client.lists[list] {
                if let Some(value) = told(&datum.name) {
                    values.extend(datum.number.to_le_bytes());
                    values.extend(value);
                    count = count.wrapping_add(1);
                }
            }
            let mut body = words(&[*request, 540_672, *list, 2, 1, 1, count]);
            body.extend(values);
            bodies.push(body);
        }
        for body in bodies {
            self.tell(8, &body);
        }
    }

    /// The key event `name` comes to it, and it tells the groups of the highest priority. The others
    /// may never hear of it.
    pub(crate) fn press(&mut self, name: &str, value: u32) {
        let client = self.client.as_ref().unwrap();
        let heard = client.heard.iter();
        let heard = heard.filter(|(group, event)| {
            client.events[event] == name && client.ranks.get(group) == Some(&1)
        });
        for (group, event) in heard.copied().collect::<Vec<_>>() {
            self.tell(4, &words(&[group, event, value]));
        }
    }

    /// Pauses, or goes on. Either is told at once.
    pub(crate) fn pause(&mut self, paused: bool) {
        self.paused = paused;
        self.system_event("Pause_EX1", u32::from(paused));
    }

    /// Tells of the system event `name`.
    pub(crate) fn system_event(&mut self, name: &str, value: u32) {
        let event = self.client.as_ref().unwrap().system[name];
        self.tell(4, &words(&[u32::MAX, event, value]));
    }

    /// Sends a message of this `kind`.
    pub(crate) fn tell(&mut self, kind: u32, body: &[u8]) {
        let length = u32::try_from(body.len() + 12).unwrap();
        let mut message = words(&[length, VERSION, kind]);
        message.extend(body);
        let Some(client) = &mut self.client else {
            return;
        };
        client.socket.set_nonblocking(false).unwrap();
        let sent = client.socket.write_all(&message);
        client.socket.set_nonblocking(true).unwrap();
        if sent.is_err() {
            self.client = None;
        }
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn text(field: &[u8]) -> String {
    let end = field.iter().position(|byte| *byte == 0).unwrap();
    String::from_utf8(field[..end].to_vec()).unwrap()
}
