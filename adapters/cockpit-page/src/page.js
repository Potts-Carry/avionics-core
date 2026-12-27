// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//
// The page of a deck in a browser. It shows the pictures that the deck sends and sends back what the
// hands on it do, in the messages of the crate `cockpit-link`. It draws nothing of the avionics.
"use strict";

(() => {
  // A picture that nobody has vouched for in this long is no longer shown, milliseconds.
  const STALE = 1500;
  const HERE_EVERY = 500;
  const CALL_AGAIN = 1000;
  const FINGERS = 10;

  // The numbers of `cockpit-link`; a test of this crate compares them.
  const MARK = "avncklnk";
  const HEAD = 6;
  const OPENING = 14;
  const FIELDS = 31;
  const PICTURE = 1, SAME = 2, PAUSED = 3, DARK = 4, CLOSING = 127;
  const HERE = 65, SHOWN = 69, WHOLE = 70, HAND = 71, TOUCH = 72, WHEEL = 73;
  const PNG = 1;
  const PRESS = 0, RELEASE = 1, TURN = 2, TILT = 3;
  const DOWN = 0, MOVED = 1, UP = 2, CANCELLED = 3;

  const at = (id) => document.getElementById(id);
  const [picture, state, form, field] = ["picture", "state", "pairing", "code"].map(at);
  const context = picture.getContext("2d");

  // The token of this browser is kept as long as its tab, and never stands in an address.
  const kept = {
    token: "",
    read() {
      try {
        this.token = sessionStorage.getItem("token") || "";
      } catch {
        // A browser that keeps nothing asks again after each loading.
      }
    },
    write(token) {
      this.token = token;
      try {
        sessionStorage.setItem("token", token);
      } catch {
        // As above.
      }
    },
  };

  let socket = null;
  let greeted = false;
  // What the deck has said for its end of the call.
  let farewell = "";
  let displays = [];
  let chosen = null;
  // The number of the picture on the canvas, and when somebody has vouched for it last.
  let drawn = 0n;
  let vouched = 0;
  let parts = [];
  // What was heard is done in its order, also while a picture is unpacked.
  let doing = Promise.resolve();
  // What is held on this page, each with what lets it go.
  const held = new Map();

  function tell(text) {
    state.textContent = text;
    state.hidden = text === "";
  }

  function show(shown) {
    picture.hidden = !shown;
    if (shown) {
      tell("");
    } else {
      drawn = 0n;
      if (greeted) {
        tell("The deck shows no picture");
      }
    }
  }

  const u8 = (value) => ["setUint8", 1, value];
  const u16 = (value) => ["setUint16", 2, value];
  const i16 = (value) => ["setInt16", 2, value];
  const f32 = (value) => ["setFloat32", 4, value];
  const u64 = (value) => ["setBigUint64", 8, value];
  const lengthOf = (fields) => fields.reduce((sum, [, size]) => sum + size, 0);

  function write(bytes, from, fields) {
    let place = from;
    for (const [set, size, value] of fields) {
      bytes[set](place, value, true);
      place += size;
    }
  }

  function send(kind, matters, fields) {
    if (!greeted || socket === null || socket.readyState !== WebSocket.OPEN) {
      return;
    }
    const length = lengthOf(fields);
    const bytes = new DataView(new ArrayBuffer(HEAD + length));
    bytes.setUint8(0, kind);
    bytes.setUint8(1, matters ? 1 : 0);
    bytes.setUint32(2, length, true);
    write(bytes, HEAD, fields);
    socket.send(bytes.buffer);
  }

  function greet() {
    const [across, down] = chosen.size;
    const body = [u8(chosen.place), u16(across), u16(down), u8(PNG), u64(0n), u8(0), u8(0)];
    const length = lengthOf(body);
    const bytes = new DataView(new ArrayBuffer(OPENING + length));
    [...MARK].forEach((letter, index) => bytes.setUint8(index, letter.charCodeAt(0)));
    write(bytes, MARK.length, [u16(1), u16(1), u16(length), ...body]);
    socket.send(bytes.buffer);
  }

  // Calls the deck with what it asks for: the token of this browser, or the code.
  function call(word) {
    hangUp();
    const own = new WebSocket(`ws://${location.host}/link`);
    own.binaryType = "arraybuffer";
    socket = own;
    farewell = "";
    parts = [];
    own.onopen = () => own.send(word);
    own.onmessage = ({ data }) => {
      doing = doing
        .then(() => (socket === own ? hear(data) : null))
        .catch((error) => {
          console.error(error);
          own.close();
        });
    };
    own.onclose = () => {
      // What was heard before the end is done first.
      doing = doing.then(() => {
        if (socket !== own) {
          return;
        }
        letGo();
        socket = null;
        greeted = false;
        show(false);
        tell(farewell || "The deck does not answer");
        if (form.hidden) {
          setTimeout(again, CALL_AGAIN);
        }
      });
    };
  }

  function again() {
    if (socket === null && form.hidden && !document.hidden) {
      call(`token ${kept.token}`);
    }
  }

  // Ends the call. What is held is let go first, as long as that can still be said.
  function hangUp() {
    letGo();
    if (socket !== null) {
      send(CLOSING, true, [u8(0)]);
      const own = socket;
      socket = null;
      greeted = false;
      own.close();
      show(false);
    }
  }

  function hear(data) {
    if (typeof data === "string") {
      return answered(data);
    }
    // First the deck greets.
    if (!greeted) {
      greeted = true;
      show(false);
      return null;
    }
    const bytes = new DataView(data);
    const kind = bytes.getUint8(0);
    if (kind === PICTURE) {
      return hearPicture(bytes);
    }
    if (kind === SAME || kind === PAUSED) {
      if (drawn !== 0n && bytes.getBigUint64(HEAD, true) === drawn) {
        vouched = Date.now();
      }
    } else if (kind === DARK) {
      show(false);
    }
    return null;
  }

  async function hearPicture(bytes) {
    const from = (place) => bytes.getUint16(HEAD + place, true);
    const file = new Blob([new Uint8Array(bytes.buffer, HEAD + FIELDS)], { type: "image/png" });
    parts.push({ file, left: from(20), top: from(22) });
    if (from(28) > 0) {
      return;
    }
    const all = parts;
    parts = [];
    const number = bytes.getBigUint64(HEAD, true);
    const before = bytes.getBigUint64(HEAD + 8, true);
    if (before !== 0n && before !== drawn) {
      send(WHOLE, true, []);
      return;
    }
    const files = await Promise.all(all.map((part) => createImageBitmap(part.file)));
    if (before === 0n) {
      picture.width = from(16);
      picture.height = from(18);
    }
    files.forEach((unpacked, index) => {
      context.drawImage(unpacked, all[index].left, all[index].top);
      unpacked.close();
    });
    show(true);
    drawn = number;
    vouched = Date.now();
    send(SHOWN, false, [u64(number)]);
  }

  // What the deck says before it lets this browser in, or does not.
  function answered(text) {
    const [first, ...lines] = text.split("\n");
    const [word, value] = first.split(" ");
    if (word === "token") {
      kept.write(value);
      form.hidden = true;
      learn(lines);
      if (chosen !== undefined) {
        greet();
      }
      return;
    }
    if (word === "full") {
      farewell = "Too many pages show this deck";
      return;
    }
    const why = {
      unpaired: "The deck shows a code. Give it here",
      wrong: "That is not the code",
      paused: `Too many wrong codes. Try again in ${value} seconds`,
      closed: "This deck lets no browser in",
    };
    farewell = why[word] ?? "The deck is not understood";
    form.hidden = false;
    field.value = "";
    field.focus();
  }

  function learn(lines) {
    displays = [];
    for (const line of lines) {
      const [kind, ...rest] = line.split(" ");
      if (kind === "deck") {
        document.title = rest.join(" ");
        at("deck").textContent = document.title;
      } else if (kind === "display") {
        const [place, across, down] = rest.slice(0, 3).map(Number);
        const name = rest.slice(3).join(" ");
        displays.push({ place, size: [across, down], name, buttons: [] });
      } else if (kind === "button") {
        const [place, control] = rest.slice(0, 2).map(Number);
        const [way, side, ...label] = rest.slice(2);
        const button = { place, control, way, side: Number(side), label: label.join(" ") };
        displays[displays.length - 1].buttons.push(button);
      }
    }
    chosen = displays.find(({ place }) => place === chosen?.place) ?? displays[0];
    lay();
  }

  // Lays out the choice of the displays, and the keys and knobs of the one that is shown.
  function lay() {
    const choices = displays.length < 2 ? [] : displays;
    at("displays").replaceChildren(
      ...choices.map((display) => {
        const choice = key(display.name);
        choice.setAttribute("aria-pressed", String(display === chosen));
        choice.onclick = () => {
          chosen = display;
          call(`token ${kept.token}`);
        };
        return choice;
      }),
    );
    at("buttons").replaceChildren(...(chosen?.buttons ?? []).flatMap(controls));
    at("buttons").hidden = false;
  }

  function key(label) {
    const made = document.createElement("button");
    made.type = "button";
    made.textContent = label;
    return made;
  }

  function hand({ place, control }, movement, by) {
    send(HAND, true, [u8(place), u16(control), u8(movement), i16(by)]);
  }

  function controls(button) {
    if (button.way !== "turn") {
      const made = key(button.label);
      const [movement, by] = button.way === "tilt" ? [TILT, button.side] : [PRESS, 0];
      const begins = () => hand(button, movement, by);
      holds(made, begins, () => hand(button, RELEASE, 0));
      return [made];
    }
    return [["\u2212", -1], ["+", 1]].map(([sign, by]) => {
      const made = key(`${button.label} ${sign}`);
      made.onclick = () => hand(button, TURN, by);
      const wheel = (event) => {
        event.preventDefault();
        hand(button, TURN, event.deltaY < 0 ? 1 : -1);
      };
      made.addEventListener("wheel", wheel, { passive: false });
      return made;
    });
  }

  // A key that is held as long as a finger, a mouse or a key of the keyboard holds it.
  function holds(made, begins, ends) {
    const release = () => {
      if (held.delete(made)) {
        made.setAttribute("aria-pressed", "false");
        ends();
      }
    };
    const press = () => {
      if (!held.has(made)) {
        held.set(made, release);
        made.setAttribute("aria-pressed", "true");
        begins();
      }
    };
    const isPress = ({ key: name }) => name === "Enter" || name === " ";
    made.addEventListener("pointerdown", (event) => {
      if (event.button === 0) {
        made.setPointerCapture(event.pointerId);
        press();
      }
    });
    for (const end of ["pointerup", "pointercancel", "lostpointercapture", "blur"]) {
      made.addEventListener(end, release);
    }
    made.addEventListener("contextmenu", (event) => event.preventDefault());
    made.addEventListener("keydown", (event) => {
      if (isPress(event)) {
        event.preventDefault();
        press();
      }
    });
    made.addEventListener("keyup", (event) => {
      if (isPress(event)) {
        event.preventDefault();
        release();
      }
    });
  }

  function letGo() {
    for (const release of [...held.values()]) {
      release();
    }
  }

  // Where on the picture something happens, in its own pixels.
  function where(event) {
    const box = picture.getBoundingClientRect();
    return [
      ((event.clientX - box.left) * picture.width) / Math.max(box.width, 1),
      ((event.clientY - box.top) * picture.height) / Math.max(box.height, 1),
    ];
  }

  // The fingers on the picture, each held under the number that the browser gives it.
  function touches() {
    const fingers = new Map();
    const touch = (finger, phase, [across, down]) =>
      send(TOUCH, true, [u8(finger), u8(phase), f32(across), f32(down)]);
    const end = (event, phase) => {
      const finger = fingers.get(event.pointerId);
      if (finger !== undefined) {
        fingers.delete(event.pointerId);
        held.delete(event.pointerId);
        touch(finger, phase, where(event));
      }
    };
    picture.addEventListener("pointerdown", (event) => {
      const taken = [...fingers.values()];
      const free = [...Array(FINGERS).keys()].find((number) => !taken.includes(number));
      if (event.button !== 0 || free === undefined || fingers.has(event.pointerId)) {
        return;
      }
      event.preventDefault();
      picture.setPointerCapture(event.pointerId);
      fingers.set(event.pointerId, free);
      held.set(event.pointerId, () => end(event, CANCELLED));
      touch(free, DOWN, where(event));
    });
    picture.addEventListener("pointermove", (event) => {
      if (fingers.has(event.pointerId)) {
        touch(fingers.get(event.pointerId), MOVED, where(event));
      }
    });
    picture.addEventListener("pointerup", (event) => end(event, UP));
    picture.addEventListener("pointercancel", (event) => end(event, CANCELLED));
    picture.addEventListener("lostpointercapture", (event) => end(event, CANCELLED));
    picture.addEventListener("contextmenu", (event) => event.preventDefault());
    const wheel = (event) => {
      event.preventDefault();
      send(WHEEL, false, [...where(event), -Math.sign(event.deltaY)].map(f32));
    };
    picture.addEventListener("wheel", wheel, { passive: false });
  }

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    tell("Asking the deck");
    call(`code ${field.value}`);
  });
  // A page that nobody works holds nothing. One that nobody sees does not look either.
  window.addEventListener("blur", letGo);
  window.addEventListener("pagehide", hangUp);
  window.addEventListener("pageshow", again);
  document.addEventListener("visibilitychange", () => (document.hidden ? hangUp() : again()));
  setInterval(() => {
    send(HERE, false, []);
    if (!picture.hidden && Date.now() - vouched > STALE) {
      show(false);
      // What comes next would build on what is gone.
      send(WHOLE, true, []);
    }
  }, HERE_EVERY);

  touches();
  kept.read();
  again();
})();
