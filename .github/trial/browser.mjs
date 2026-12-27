// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
// Works the page with a real browser, through its debugging port.
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [program, chrome] = process.argv.slice(2);
const deck = spawn(program);
const lines = [];
deck.stdout.on("data", (data) => lines.push(...String(data).split("\n").filter(Boolean)));
deck.stderr.on("data", (data) => process.stdout.write(`deck: ${data}`));
const until = async (what, get, patience = 15000) => {
  const end = Date.now() + patience;
  for (;;) {
    const got = await get();
    if (got) return got;
    if (Date.now() > end) throw new Error(`${what} did not come`);
    await sleep(50);
  }
};
const heard = () => lines.filter((line) => line.startsWith("heard"));
let wrong = 0;
const check = (what, is, more = "") => {
  console.log(`${is ? "ok" : "WRONG"} | ${what} ${more}`);
  if (!is) wrong += 1;
};
const code = (await until("the code", () => lines.find((line) => line.startsWith("code")))).split(" ")[1];
const browser = spawn(chrome, ["--headless=new", "--no-sandbox", "--remote-debugging-port=9333", "--user-data-dir=profile", "--window-size=1000,900", "about:blank"]);
browser.stderr.on("data", () => {});
const list = () => fetch("http://127.0.0.1:9333/json/list").then((r) => r.json()).catch(() => null);
const target = await until("the browser", async () => (await list())?.find((t) => t.type === "page"));
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((done) => (socket.onopen = done));
let next = 1;
const waiting = new Map();
const events = [];
socket.onmessage = ({ data }) => {
  const said = JSON.parse(data);
  if (said.id) waiting.get(said.id)(said);
  else events.push(said);
};
const ask = (method, params = {}) =>
  new Promise((done) => {
    waiting.set(next, done);
    socket.send(JSON.stringify({ id: next++, method, params }));
  });
const run = async (expression) => {
  const { result } = await ask("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
};
const text = (id) => run(`document.getElementById("${id}").textContent`);
const shown = (id) => run(`document.getElementById("${id}")?.hidden === false`);
const colour = () => run(`[...document.getElementById("picture").getContext("2d").getImageData(300, 200, 1, 1).data].join()`);
const box = (expression) => run(`(({x,y,width,height}) => [x + width / 2, y + height / 2, x, y])(${expression}.getBoundingClientRect())`);
const mouse = (type, [x, y], more = {}) => ask("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1, ...more });
const key = (label) => `[...document.querySelectorAll("button")].find((b) => b.textContent === "${label}")`;
const last = (what) => until(what, () => heard().find((line) => line.includes(what)));

await ask("Page.enable");
await ask("Runtime.enable");
await ask("Log.enable");
await ask("Page.navigate", { url: "http://127.0.0.1:4680/" });
await until("the form", () => shown("pairing"));
check("no picture without the code", !(await shown("picture")));
const give = async (word) => {
  await run(`document.getElementById("code").value = "${word}"; document.querySelector("#pairing button").click()`);
};
await give(code === "000000" ? "111111" : "000000");
await until("the refusal", async () => (await text("state")) === "That is not the code");
check("a wrong code is refused", !(await shown("picture")));
await give(code);
await until("the picture", () => shown("picture"));
check("the picture is there", (await colour()) === "200,30,40,255", await colour());
check("the name of the deck", (await text("deck")) === "Trial deck");
check("no form any more", !(await shown("pairing")));
check("no token in the address", !(await run("location.href")).includes("?"));
// The square wanders: parts are laid over the picture.
const square = () => run(`(() => { const d = document.getElementById("picture").getContext("2d").getImageData(0, 35, 600, 1).data; let n = 0, first = -1; for (let i = 0; i < 600; i++) if (d[i * 4 + 2] === 255) { n++; if (first < 0) first = i; } return [n, first]; })()`);
const one = await square();
await sleep(1000);
const two = await square();
check("one square, which wanders", one[0] === 10 && two[0] === 10 && one[1] !== two[1], `${one} ${two}`);

let at = await box(key("Menu"));
await mouse("mousePressed", at);
await last("Key(Menu), movement: Press");
check("not let go while it is held", !heard().some((line) => line.includes("Release")));
await mouse("mouseReleased", at);
await last("Release");
check("a key is pressed and let go once", heard().length === 2, heard().join(" / "));

const clear = () => lines.splice(0, lines.length);
clear();
await mouse("mousePressed", at);
await last("Press");
await run("window.dispatchEvent(new Event('blur'))");
await last("Release");
check("a key is let go when the page loses the focus", heard().length === 2);
await mouse("mouseReleased", at);
await sleep(300);
check("and not once more", heard().length === 2, heard().join(" / "));

clear();
at = await box(key("Altitude +"));
await mouse("mousePressed", at);
await mouse("mouseReleased", at);
await last("Turn(1)");
at = await box(key("Altitude \u2212"));
await mouse("mousePressed", at);
await mouse("mouseReleased", at);
await last("Turn(-1)");
check("a knob is turned both ways", heard().length === 2);

clear();
at = await box(`document.getElementById("picture")`);
const [, , left, top] = at;
await mouse("mousePressed", [left + 30, top + 40]);
await last("finger: 100, phase: Down, at: [30.0, 40.0]");
await mouse("mouseMoved", [left + 50, top + 60], { buttons: 1 });
await last("phase: Moved, at: [50.0, 60.0]");
await mouse("mouseReleased", [left + 50, top + 60]);
await last("phase: Up");
check("a finger touches where it is", true);
await ask("Input.dispatchMouseEvent", { type: "mouseWheel", x: left + 30, y: top + 40, deltaX: 0, deltaY: 120 });
await last("rows: -1.0");
check("a wheel towards the hand is below zero", true);
await mouse("mousePressed", [left + 30, top + 40]);
await run("window.dispatchEvent(new Event('blur'))");
await last("phase: Cancelled");
await mouse("mouseReleased", [left + 30, top + 40]);
check("a finger is cancelled when the page loses the focus", true);

await run(`${key("Right")}.click()`);
await until("the other display", async () => (await shown("picture")) && (await colour()) === "20,40,220,255");
check("the other display", true);
await until("one looker", () => lines.at(-1) === "lookers 0 1");
await run(`${key("Left")}.click()`);
await until("the first display", async () => (await shown("picture")) && (await colour()) === "200,30,40,255");

// Loaded anew it comes in again without the code.
await ask("Page.reload");
await sleep(500);
await until("the picture", () => shown("picture"));
check("a page that is loaded anew needs no code", !(await shown("pairing")));

clear();
at = await box(key("Menu"));
await mouse("mousePressed", at);
await last("Press");
await ask("Page.navigate", { url: "about:blank" });
await last("Release");
check("a key is let go when the page is left", heard().length === 2, heard().join(" / "));
await until("nobody", () => lines.at(-1) === "lookers 0 0");

// A page from elsewhere.
const foreign = await run(`new Promise((done) => { const s = new WebSocket("ws://127.0.0.1:4680/link"); s.onopen = () => done("open"); s.onerror = () => done("refused"); })`);
check("a page from elsewhere gets no socket", foreign === "refused", foreign);

await ask("Page.navigate", { url: "http://127.0.0.1:4680/" });
await until("the picture", () => shown("picture"));
const picture = await ask("Page.captureScreenshot");
(await import("node:fs")).writeFileSync("page.png", Buffer.from(picture.result.data, "base64"));
deck.kill();
await until("the end", async () => !(await shown("picture")));
await until("the word of it", async () => (await text("state")) === "The deck does not answer");
check("without the deck there is no picture", true);
const complaints = events.filter(({ method, params }) => method === "Runtime.exceptionThrown" || (method === "Log.entryAdded" && !/WebSocket connection|ERR_CONNECTION/.test(params.entry.text) && !(params.entry.source === "rendering" && /getImageData/.test(params.entry.text))) || (method === "Runtime.consoleAPICalled" && params.type === "error"));
check("the browser has nothing to complain of", complaints.length === 0, JSON.stringify(complaints).slice(0, 1500));
browser.kill();
console.log(`${wrong} wrong`);
process.exit(wrong ? 1 : 0);
