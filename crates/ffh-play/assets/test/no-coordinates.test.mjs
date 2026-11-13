// node --test: tile coordinates are never shown to the player (the owner's rule, 2026-11-12): a
// place is named in words ("Mine on Copper", "near Vallus") or shown on the map, never "(12, 34)".
// Mechanically: no template literal in the client (app/, but not the renderer's r3d/ or the
// generated iso/sprites.js) prints a pair `(${...x}, ${...y})` or `(${...[0]}, ${...[1]})`.
// Allowed: tools.js (the developer's inspector and bug-flag tool) and any line carrying the marker
// comment `// debug: coordinates` (shown only with the debug reveal).
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const APP = fileURLToPath(new URL("../app/", import.meta.url));
const ALLOWED_FILES = new Set(["tools.js"]);
const SKIP = new Set(["r3d", join("iso", "sprites.js")]);
const MARKER = "// debug: coordinates";

/** Every .js file under app/, as paths relative to it. */
function files(dir = APP, out = []) {
  for (const name of readdirSync(dir).sort()) {
    const p = join(dir, name);
    const rel = relative(APP, p);
    if (SKIP.has(rel)) continue;
    if (statSync(p).isDirectory()) files(p, out);
    else if (name.endsWith(".js")) out.push(rel);
  }
  return out;
}

/** `(${a}, ${b})` with optional spaces, `a` naming an x (`t.x`, `x`, `at[0]`) and `b` a y. */
const PAIR = /\(\s*\$\{([^{}]*)\}\s*,\s*\$\{([^{}]*)\}\s*\)/g;
const isX = (e) => /(?:x|\[\s*0\s*\])$/i.test(e.trim());
const isY = (e) => /(?:y|\[\s*1\s*\])$/i.test(e.trim());

/** The offending lines of source `text`: `[{line, text}]`. */
export function coordinateLines(text) {
  const out = [];
  text.split(/\r?\n/).forEach((line, i) => {
    if (line.includes(MARKER)) return;
    for (const m of line.matchAll(PAIR)) {
      if (isX(m[1]) && isY(m[2])) {
        out.push({ line: i + 1, text: line.trim() });
        break;
      }
    }
  });
  return out;
}

test("the pattern: what it flags and what it lets through", () => {
  assert.equal(coordinateLines("const s = `Farm at (${b.x}, ${b.y})`;").length, 1);
  assert.equal(coordinateLines("title: `Show (${at[0]}, ${at[1]}) on the map`").length, 1);
  assert.equal(coordinateLines("`(${x},${y})`").length, 1);
  assert.equal(coordinateLines("`( ${t.x} , ${t.y} )`").length, 1);
  assert.equal(coordinateLines("`at (${t.x}, ${t.y})` // debug: coordinates").length, 0);
  assert.equal(coordinateLines("`(${a.gold}, ${a.mana})`").length, 0);
  assert.equal(coordinateLines("`Mine on Copper`").length, 0);
});

test("no client text prints tile coordinates", () => {
  const found = [];
  for (const rel of files()) {
    if (ALLOWED_FILES.has(rel)) continue;
    const text = readFileSync(join(APP, rel), "utf8");
    for (const f of coordinateLines(text)) found.push(`${rel.split(sep).join("/")}:${f.line}: ${f.text}`);
  }
  assert.deepEqual(found, [], `tile coordinates shown to the player (name the place or show it on the map; mark a debug-only line "${MARKER}"):\n${found.join("\n")}`);
});
