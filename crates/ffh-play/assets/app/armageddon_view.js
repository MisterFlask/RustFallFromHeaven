// The Armageddon screen's pure helpers (armageddon.js; tested in armageddon.test.mjs): the
// Armageddon deck (`me.doom.slots`, view/cards.rs) sorted into what was played, what the player
// knows is coming and the slots still face down.

/** A slot's state as the screen and the counter's tooltip name it. */
export const STATE_LABEL = { fired: "played", revealed: "revealed", seen: "seen ahead", hidden: "face down" };

/** The deck's slots for the screen, each list in threshold order: `played` (the fired slots),
 *  `ahead` (the slots not fired whose card the player knows: revealed, or seen ahead), `hidden`
 *  (the thresholds of the slots not fired whose card the player does not know) and `next` (the
 *  first slot not fired, or null). */
export function deckSections(slots) {
  const list = [...(slots ?? [])].sort((a, b) => a.threshold - b.threshold);
  const open = list.filter((s) => s.state !== "fired");
  return {
    played: list.filter((s) => s.state === "fired"),
    ahead: open.filter((s) => s.state !== "hidden"),
    hidden: open.filter((s) => s.state === "hidden").map((s) => s.threshold),
    next: open[0] ?? null,
  };
}

/** A slot's card as the player knows it: its name (with its stage for a card of several stages),
 *  `No card` for a known empty slot, `Face down` for one the player does not know. */
export function slotName(s) {
  if (s.state === "hidden") return "Face down";
  if (!s.card) return "No card";
  return s.stages > 1 ? `${s.name} (stage ${s.stage + 1} of ${s.stages})` : s.name;
}

/** The counter tooltip's line for the next slot to fire (null when every slot has fired). */
export function nextCardLine(next) {
  if (!next) return null;
  if (next.state === "hidden") return `Next card: ${next.threshold}, face down.`;
  return `Next card: ${next.threshold}, ${slotName(next)}, ${STATE_LABEL[next.state] ?? next.state}.`;
}
