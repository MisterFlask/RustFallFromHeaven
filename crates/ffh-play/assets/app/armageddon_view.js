// The Armageddon screen's pure helpers (armageddon.js; tested in armageddon.test.mjs): the
// Armageddon events (`me.doom.slots`, view/cards.rs) sorted into those under way, those the player
// knows are coming, the unknown ones and those that are over, and their words.

/** A slot's state as the screen names it. */
export const STATE_LABEL = { running: "under way", seen: "seen ahead", hidden: "unknown", cleansed: "cleansed", failed: "failed" };

const turns = (n) => `${n} ${n === 1 ? "turn" : "turns"}`;

/** The events for the screen, each list in threshold order: `running`, `ahead` (not started, known
 *  to the player), `hidden` (not started, unknown), `over` (cleansed or failed) and `next` (the
 *  first not started, or null). A threshold known to have no event (`none`) is in no list. */
export function deckSections(slots) {
  const list = [...(slots ?? [])].sort((a, b) => a.threshold - b.threshold);
  const of = (...states) => list.filter((s) => states.includes(s.state));
  return { running: of("running"), ahead: of("seen"), hidden: of("hidden"), over: of("cleansed", "failed"), next: of("seen", "hidden")[0] ?? null };
}

/** The unknown events by threshold: `Unknown: 50, 60, and the final event at 100.` (null: none). */
export function hiddenLine(hidden) {
  const parts = hidden.map((s) => (s.final ? `the final event at ${s.threshold}` : String(s.threshold)));
  if (!parts.length) return null;
  if (parts.length === 1) return `Unknown: ${parts[0]}.`;
  const last = parts.pop();
  return `Unknown: ${parts.join(", ")}${parts.length > 1 ? "," : ""} and ${last}.`;
}

/** The counter tooltip's line for the next event (null when none is to come). */
export function nextEventLine(next) {
  if (!next) return null;
  if (next.state === "hidden") return next.final ? `Next: the final event at ${next.threshold}.` : `Next event at ${next.threshold}: unknown.`;
  return `Next event at ${next.threshold}: ${next.name}, at ${next.site}.`;
}

/** The tally: `Cleansed 3, Failed 1`. */
export const tallyText = (t) => `Cleansed ${t?.cleansed ?? 0}, Failed ${t?.failed ?? 0}`;

/** What is being done at an event's site: `The Elohim are cleansing it: 2 turns.`, one each. */
export const actLines = (s) => (s.acts ?? []).map((a) => `${a.who}: ${a.defile ? "defiling" : "cleansing"}, ${turns(a.left)}.`);

/** An event's tag: `under way, 12 turns left`, `cleansed by Ethne`. */
export function stateText(s) {
  if (s.state === "running") return `${turns(s.turns_left)} left`;
  if (s.state === "cleansed") return s.by ? `cleansed by ${s.by}` : "cleansed";
  if (s.state === "failed") return s.by ? `defiled by ${s.by}` : "failed";
  return STATE_LABEL[s.state] ?? s.state;
}

/** The three ways an event ends, `[class, label, text]`: a cleansed or failed one's own only. A `kill`
 *  event's first says what to kill. */
export function resultRows(s) {
  const cleansed = ["cleanse", "Cleansed", s.cleansed];
  const failed = ["fail", "Failed", s.failed];
  const defiled = ["defile", "Defiled", s.defiled];
  const ahead = [["cleanse", s.kill ? "To cleanse" : "If cleansed", s.cleansed], ["fail", "If it fails", s.failed], ["defile", "If you defile it", s.defiled]];
  const rows = s.state === "cleansed" ? [cleansed] : s.state === "failed" ? [failed, ...(s.by ? [defiled] : [])] : ahead;
  return rows.filter(([, , text]) => text);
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
