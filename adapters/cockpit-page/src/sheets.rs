// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The page itself. It has nothing of the deck in it: that is told to a browser that was let in.

const PAGE: &str = r#"<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Cockpit display</title>
<link rel="icon" href="data:,">
<link rel="stylesheet" href="/page.css">
<script src="/page.js" defer></script>
<header><h1 id="deck">Cockpit display</h1><nav id="displays"></nav></header>
<main>
<form id="pairing" hidden>
<label for="code">Code that is shown on the computer of the deck</label>
<input id="code" inputmode="numeric" autocomplete="one-time-code" maxlength="6" size="6" required>
<button>Pair</button>
</form>
<p id="state" role="status">Calling the deck</p>
<canvas id="picture" hidden></canvas>
<div id="buttons" hidden></div>
</main>
</html>
"#;

const STYLE: &str = r"
:root { color-scheme: dark; }
body { margin: 0; background: #101214; color: #e8e8e8; font: 16px system-ui, sans-serif; }
header { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; padding: 8px 12px; }
h1 { font-size: 16px; margin: 0; }
main { padding: 0 12px 12px; }
button, input { font: inherit; min-height: 44px; min-width: 44px; padding: 0 12px;
  border: 1px solid #5a6066; border-radius: 6px; background: #24282c; color: inherit; }
button:active, button[aria-pressed=true] { background: #4a5258; }
canvas { display: block; max-width: 100%; max-height: 80vh; touch-action: none; background: #000; }
#buttons { display: flex; flex-wrap: wrap; gap: 8px; padding-top: 12px; }
#buttons button { touch-action: none; user-select: none; -webkit-user-select: none; }
[hidden] { display: none !important; }
";

const SCRIPT: &str = include_str!("page.js");

/// The kind and the text of what is at `path`.
pub(crate) fn at(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/" => Some(("text/html", PAGE)),
        "/page.css" => Some(("text/css", STYLE)),
        "/page.js" => Some(("text/javascript", SCRIPT)),
        _ => None,
    }
}
