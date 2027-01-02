// Civ4 text markup (design §4.7): the data's help, strategy and pedia texts and the event texts
// keep it. `tokenize` and `plain` are pure (tested); `render` builds DOM nodes. Nothing in a
// text becomes HTML: only the tags below are recognized, everything else stays literal text.
//
// Tags: [NEWLINE], [PARAGRAPH:n], [TAB], [SPACE], [ICON_X], [LINK=target]..[\LINK], [COLOR_X]..
// [COLOR_REVERT] (also [\COLOR]), [BOLD]..[\BOLD], [H1]..[\H1], and this game's keyword mark
// [KW=KEYWORD_X]..[\KW] (docs/PLAY_DESIGN.md, "Keywords and reminder text": drawn as `.kw`), and
// [TURNS=n]: a number of turns at Normal speed, shown as this game's speed makes it (`setTurnPercent`), and
// [SPEED=kind:n]: any other number the speed changes (`setSpeed`; the kinds are the view's `speed`).

/** Icon glyphs; an unknown icon shows its humanized name in brackets. */
export const ICONS = {
  ICON_BULLET: "•",
  ICON_HAPPY: "☺",
  ICON_UNHAPPY: "☹",
  ICON_HEALTHY: "♥",
  ICON_UNHEALTHY: "♡",
  ICON_FOOD: "♨",
  ICON_PRODUCTION: "⚒",
  ICON_COMMERCE: "¤",
  ICON_GOLD: "¤",
  ICON_RESEARCH: "⚗",
  ICON_CULTURE: "♪",
  ICON_ESPIONAGE: "◉",
  ICON_TRADE: "⇄",
  ICON_STRENGTH: "⚔",
  ICON_MOVES: "➜",
  ICON_GREATPEOPLE: "☆",
  ICON_GREAT_PEOPLE: "☆",
  ICON_RELIGION: "✚",
  ICON_STAR: "★",
  ICON_SILVER_STAR: "☆",
  ICON_POWER: "ϟ",
  ICON_DEFENSE: "⛨",
  ICON_ANGRYPOP: "☹",
  ICON_OCCUPATION: "⚑",
  ICON_MANA: "✦",
};

/** The markup icon of each yield and each commerce, by index (C++ `getChar()` of their infos). */
export const YIELD_ICONS = ["[ICON_FOOD]", "[ICON_PRODUCTION]", "[ICON_COMMERCE]"];
export const COMMERCE_ICONS = ["[ICON_GOLD]", "[ICON_RESEARCH]", "[ICON_CULTURE]", "[ICON_ESPIONAGE]"];

const TAG = /\[([\\/]?[A-Z][A-Z0-9_]*)(?:[=:]([^\]]*))?\]/g;

let turnPercent = 100;

/** The length of the game's turn counts, in percent of Normal speed's (the view's `turn_percent`). */
export function setTurnPercent(percent) {
  turnPercent = percent || 100;
}

let speed = {};

/** What each kind of number is at the game's speed, in percent of Normal speed's (the view's `speed`). */
export function setSpeed(percents) {
  speed = percents ?? {};
}

/** The kinds the speed divides: a shorter game gives less for a citizen, and a higher chance a turn. */
const INVERSE = new Set(["hurry", "chance"]);

/** `n`, a number of `kind` at Normal speed, at this game's: whole (rounded down, as the rules do) from
 *  10 up and for what is counted, and to one decimal for a rate. */
export function atSpeed(kind, n) {
  const percent = speed[kind] || 100;
  const v = INVERSE.has(kind) ? (n * 100) / percent : (n * percent) / 100;
  return (kind === "chance" || kind === "discover") && v < 10 ? Math.round(v * 10) / 10 : Math.max(1, Math.floor(v));
}

/** The tokens of a text: `{t: "text", s}`, `br`, `para`, `tab`, `{t: "icon", name}`,
 *  `{t: "link", target}`, `/link`, `{t: "color", name}`, `/color`, `bold`, `/bold`, `h1`,
 *  `/h1`, `{t: "kw", key}`, `/kw`. Unknown bracketed words stay text. */
export function tokenize(text) {
  const out = [];
  const s = String(text ?? "");
  let last = 0;
  const push = (t) => {
    if (t.t === "text" && out.length && out[out.length - 1].t === "text") out[out.length - 1].s += t.s;
    else out.push(t);
  };
  for (const m of s.matchAll(TAG)) {
    const [whole, raw, arg] = m;
    const tok = tagToken(raw.replace(/^\//, "\\"), arg);
    if (!tok) continue;
    if (m.index > last) push({ t: "text", s: s.slice(last, m.index) });
    push(tok);
    last = m.index + whole.length;
  }
  if (last < s.length) push({ t: "text", s: s.slice(last) });
  return out;
}

function tagToken(name, arg) {
  switch (name) {
    case "NEWLINE":
      return { t: "br" };
    case "PARAGRAPH":
      return { t: "para" };
    case "TAB":
      return { t: "tab" };
    case "SPACE":
      return { t: "text", s: " " };
    case "BOLD":
      return { t: "bold" };
    case "\\BOLD":
      return { t: "/bold" };
    case "H1":
      return { t: "h1" };
    case "\\H1":
      return { t: "/h1" };
    case "LINK":
      return arg !== undefined ? { t: "link", target: arg } : null;
    case "\\LINK":
      return { t: "/link" };
    case "TURNS":
      return /^\d+$/.test(arg ?? "") ? { t: "text", s: String(Math.max(1, Math.floor((Number(arg) * turnPercent) / 100))) } : null;
    case "SPEED": {
      const m = /^([a-z_]+):(\d+)$/.exec(arg ?? "");
      return m ? { t: "text", s: String(atSpeed(m[1], Number(m[2]))) } : null;
    }
    case "KW":
      return arg !== undefined ? { t: "kw", key: arg } : null;
    case "\\KW":
      return { t: "/kw" };
    case "COLOR_REVERT":
    case "\\COLOR":
      return { t: "/color" };
    default:
      if (arg !== undefined) return null;
      if (name.startsWith("ICON_")) return { t: "icon", name };
      if (name.startsWith("COLOR_")) return { t: "color", name };
      return null;
  }
}

/** How [ICON_X] is drawn in the DOM: `null` (a glyph from ICONS), or a function `(name) => Node
 *  | null` that look.js sets once the art has loaded (the ui set's 8 px icons). */
let iconHook = null;

export function setIconHook(f) {
  iconHook = f;
}

function iconText(name) {
  return ICONS[name] ?? `[${name.slice(5).toLowerCase().replace(/_/g, " ")}]`;
}

/** The text without markup (icons as glyphs, line breaks as "\n"). */
export function plain(text) {
  return tokenize(text)
    .map((t) => {
      switch (t.t) {
        case "text":
          return t.s;
        case "br":
          return "\n";
        case "para":
          return "\n\n";
        case "tab":
          return "    ";
        case "icon":
          return iconText(t.name);
        default:
          return "";
      }
    })
    .join("")
    .replace(/[ \t]+\n/g, "\n")
    .trim();
}

/** The CSS colour of a COLOR_ tag: the palette colours docs/ART.md 11.2 gives Civ4's text
 *  colours (highlight vellum, positive lichen, negative scarlet, warning amber, names and links
 *  sand, Somnium frost, the rest bone), each a custom property a skin sets to a tone that reads on
 *  its panels (hd2d.css); `COLOR_CIV_RULE`, a rule only the player's own civilization has. */
export function colorOf(name) {
  if (name === "COLOR_CIV_RULE") return "#7cc7ff";
  if (/WARNING|YELLOW/.test(name)) return "var(--mk-warn, #e2913c)";
  if (/NEGATIVE|RED/.test(name)) return "var(--mk-bad, #b33a3a)";
  if (/POSITIVE|GREEN/.test(name)) return "var(--mk-good, #6c724a)";
  if (/HIGHLIGHT/.test(name)) return "var(--mk-strong, #ddcfb4)";
  if (/UNIT|BUILDING|LINK|TECH|PROJECT/.test(name)) return "var(--mk-name, #8c8068)";
  if (/SOMNIUM/.test(name)) return "var(--mk-somnium, #717f86)";
  if (/ALT|GREY|GRAY/.test(name)) return "var(--mk-grey, #7d7366)";
  return "var(--mk-text, #b3a28c)";
}

/** The tokens' lines ([PARAGRAPH] ends one and leaves an empty one), each `{toks, level, empty}`:
 *  `level` null for a plain line; for one that begins with a bullet its depth, 0 for a line of
 *  the text and 1 or 2 for one under another bullet. The help indents a list below a heading by
 *  two spaces and a list below a bullet by three, four or a [TAB]. The indent and the bullet are
 *  left out of a bulleted line's `toks`. */
export function lines(tokens) {
  const out = [[]];
  for (const t of tokens) {
    if (t.t === "br") out.push([]);
    else if (t.t === "para") out.push([], []);
    else out[out.length - 1].push(t);
  }
  return out.map((toks) => {
    const before = [];
    let indent = 0;
    for (let i = 0; i < toks.length; i++) {
      const t = toks[i];
      if (t.t === "tab") indent += 4;
      else if (t.t === "text" && !t.s.trim()) indent += t.s.length;
      else if (t.t === "icon" && t.name === "ICON_BULLET") {
        return { toks: [...before, ...toks.slice(i + 1)], level: Math.min(2, Math.floor((indent + 1) / 4)), empty: false };
      } else if (t.t === "text" || t.t === "icon") return { toks, level: null, empty: false };
      else before.push(t);
    }
    return { toks, level: null, empty: true };
  });
}

/** The text as DOM nodes (a DocumentFragment of `doc`). A bulleted line is a block of its own
 *  (`.mk-item`: the bullet, then the line's text), so that its second line starts under its first
 *  and a list under another bullet is indented (`.mk-l1`, `.mk-l2`). */
export function render(text, doc = globalThis.document) {
  const frag = doc.createDocumentFragment();
  // The open elements, innermost last, and how each was made: a tag still open where a bulleted
  // line begins or ends is opened again beyond it.
  let stack = [frag];
  const made = [];
  const top = () => stack[stack.length - 1];
  const open = (make) => {
    const el = make();
    top().appendChild(el);
    stack.push(el);
    made.push(make);
  };
  const close = (tag) => {
    for (let i = stack.length - 1; i > 0; i--) {
      if (stack[i].dataset?.tag === tag) {
        stack.length = i;
        made.length = i - 1;
        return;
      }
    }
  };
  const moveTo = (host) => {
    stack = [host];
    for (const make of made.splice(0)) open(make);
  };
  const bullet = (level) => {
    const item = doc.createElement("span");
    item.className = level ? `mk-item mk-l${level}` : "mk-item";
    const mark = doc.createElement("span");
    mark.className = "mk-bullet";
    mark.appendChild(iconNode("ICON_BULLET", doc));
    const body = doc.createElement("span");
    body.className = "mk-body";
    item.appendChild(mark);
    item.appendChild(body);
    frag.appendChild(item);
    return body;
  };
  let last = null;
  for (const line of lines(tokenize(text))) {
    // A bulleted line breaks the line before and after it by itself; an empty line stays.
    if (last && last.level === null && (line.level === null || last.empty)) top().appendChild(doc.createElement("br"));
    if (line.level !== null) moveTo(bullet(line.level));
    else if (last && last.level !== null) moveTo(frag);
    for (const t of line.toks) add(t);
    last = line;
  }
  return frag;

  function add(t) {
    switch (t.t) {
      case "text":
        top().appendChild(doc.createTextNode(t.s));
        break;
      case "tab":
        top().appendChild(doc.createTextNode("    "));
        break;
      case "icon":
        top().appendChild(iconNode(t.name, doc));
        break;
      case "link":
      case "kw":
      case "color":
      case "bold":
      case "h1":
        open(() => tagNode(t, doc));
        break;
      case "/link":
      case "/kw":
      case "/color":
      case "/bold":
      case "/h1":
        close(t.t.slice(1));
        break;
    }
  }
}

/** The node of [ICON_X]: its art (`setIconHook`), else its glyph with its name as the title. */
function iconNode(name, doc) {
  const art = iconHook?.(name);
  if (art) return art;
  const el = doc.createElement("span");
  el.className = "icon";
  el.title = name;
  el.textContent = iconText(name);
  return el;
}

/** The element an opening tag's token makes. */
function tagNode(t, doc) {
  const el = doc.createElement(t.t === "bold" ? "b" : t.t === "h1" ? "strong" : "span");
  el.dataset.tag = t.t;
  if (t.t === "link") {
    el.className = "link";
    el.dataset.target = t.target;
  } else if (t.t === "kw") {
    el.className = "kw";
    el.dataset.keyword = t.key;
  } else if (t.t === "h1") el.className = "h1";
  else if (t.t === "color") el.style.color = colorOf(t.name);
  return el;
}
