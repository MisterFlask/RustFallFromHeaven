// The Armageddon screen's pure helpers (armageddon.js; tested in armageddon.test.mjs): the
// Armageddon events (`me.doom.slots`, view/cards.rs) sorted into those under way, those the player
// knows are coming, the unknown ones and those that are over, and their words.

/** A slot's state as the screen names it. */
export const STATE_LABEL = { running: "failing", seen: "holds", hidden: "unknown", cleansed: "restored", failed: "broken" };

const turns = (n) => `${n} ${n === 1 ? "turn" : "turns"}`;

/** The events for the screen, each list in threshold order: `running`, `ahead` (not started, known
 *  to the player), `hidden` (not started, unknown), `over` (cleansed or failed) and `next` (the
 *  first not started, or null). A threshold known to have no event (`none`) is in no list. */
export function deckSections(slots) {
  const list = [...(slots ?? [])].sort((a, b) => a.threshold - b.threshold);
  const of = (...states) => list.filter((s) => states.includes(s.state));
  return { running: of("running"), ahead: of("seen"), hidden: of("hidden"), over: of("cleansed", "failed"), next: of("seen", "hidden")[0] ?? null };
}

/** The unknown events by threshold: `Unknown: 50, 60, and the last seal at 100.` (null: none). */
export function hiddenLine(hidden) {
  const parts = hidden.map((s) => (s.final ? `the last seal at ${s.threshold}` : String(s.threshold)));
  if (!parts.length) return null;
  if (parts.length === 1) return `Unknown: ${parts[0]}.`;
  const last = parts.pop();
  return `Unknown: ${parts.join(", ")}${parts.length > 1 ? "," : ""} and ${last}.`;
}

/** The counter tooltip's line for the next event (null when none is to come). */
export function nextEventLine(next) {
  if (!next) return null;
  if (next.state === "hidden") return next.final ? `Next: the last seal, at ${next.threshold}.` : `Next seal fails at ${next.threshold}: unknown.`;
  return `Next seal fails at ${next.threshold}: ${next.name}, at ${next.site}.`;
}

/** The tally: `Restored 3, Broken 1`. */
export const tallyText = (t) => `Restored ${t?.cleansed ?? 0}, Broken ${t?.failed ?? 0}`;

/** What is being done at an event's site: `Ethne: restoring, 2 turns.`, one each. */
export const actLines = (s) => (s.acts ?? []).map((a) => `${a.who}: ${a.corrupt ? "corrupting" : a.defile ? "breaking" : "restoring"}, ${turns(a.left)}.`);

/** An event's tag: `breaks in 12 turns`, `restored by Ethne`, `corrupted by Hannah`. */
export function stateText(s) {
  if (s.state === "running") return `breaks in ${turns(s.turns_left)}`;
  if (s.state === "cleansed") return s.by ? `restored by ${s.by}` : "restored";
  if (s.state === "failed") {
    const broken = s.corrupted ? "corrupted" : "broken";
    return s.by ? `${broken} by ${s.by}` : broken;
  }
  return STATE_LABEL[s.state] ?? s.state;
}

/** What an event's end takes and brings, `{cls, label, how, text}`. One that is over has only its own
 *  results. One that is not says what to do: `how` is `[before, place, after]`, the place where a unit
 *  must stand and the order it is given (`act_turns` turns); a `kill` event's text says what to kill. */
export function resultRows(s) {
  const row = (cls, label, text, how = null) => ({ cls, label, how, text });
  const order = (name, more = "") => (s.place ? ["Move a land combat unit to ", s.place, ` and order ${name}. It takes ${turns(s.act_turns)}${more}.`] : null);
  let rows;
  if (s.state === "cleansed") rows = [row("cleanse", "Restored", s.cleansed)];
  else if (s.state === "failed") rows = [row("fail", s.corrupted ? "Corrupted" : "Broken", s.failed), ...(s.by ? [row("defile", "Reward", s.defiled)] : [])];
  else
    rows = [
      row("cleanse", "To restore", [s.cleansed, s.cleanse_reward].filter(Boolean).join("\n"), s.kill ? null : order("Restore seal")),
      row("fail", "If it breaks", s.failed),
      row("defile", s.corrupts ? "To corrupt" : "To break", s.defile_reward ?? (s.defiled && `Your reward: ${s.defiled}`), order(s.corrupts ? "Corrupt seal" : "Break seal", ", then the seal breaks at once")),
    ];
  return rows.filter((r) => r.text);
}

/** The events that started between two views of the same player's game (`before`, `after`: `me`). */
export function startedEvents(before, after) {
  if (!before?.doom?.slots || !after?.doom?.slots || before.player !== after.player) return [];
  const was = new Map(before.doom.slots.map((s) => [s.threshold, s.state]));
  return after.doom.slots.filter((s) => s.state === "running" && was.get(s.threshold) !== "running").map((s) => s.threshold);
}

/** The log entries to show as alerts: an event's news but its start, which has a dialog. */
export function doomNews(entries, { fresh, turn }) {
  return (entries ?? []).filter((e) => e.kind === "doom" && e.verb !== "started" && (!fresh || e.t === turn));
}
