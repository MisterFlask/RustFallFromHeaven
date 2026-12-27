// The marks on the cities' name plates and their tooltips (docs/HUMAN.md): a capital's star. The
// marks stay compact on the map; pointing at one (a tap on a touch screen) gives its explainer in
// the map's tooltip, with the keywords' reminders, as a sea's name does on the Sea layer. Each
// renderer records the boxes of the marks it drew (`plateHits`: the HD-2D map in r3d/hud.js, the
// isometric map in iso.js, the flat map in map.js); map.js finds the mark under the pointer
// ({@link plateHitAt}) and shows {@link plateTip}'s lines. Pure: no DOM and no state, so the node
// tests read the same texts.

/** The box of a capital's star of radius `r` centred at (`cx`, `cy`). */
export function starHit(city, cx, cy, r) {
  return { kind: "star", city: city.id, x0: cx - r, y0: cy - r, x1: cx + r, y1: cy + r };
}

/** The box of the mark of the Wonder `city` holds, on its plate. */
export function wonderHit(city, x0, y0, x1, y1) {
  return { kind: "wonder", city: city.id, x0, y0, x1, y1 };
}

/** The box of the mark of the Endless Winter's city, on its plate. */
export function winterHit(city, x0, y0, x1, y1) {
  return { kind: "winter", city: city.id, x0, y0, x1, y1 };
}

/** The mark under (`x`, `y`) among `hits` (the last drawn first: it is on top), `pad` px of slack
 *  round each (a finger's tap); null when none. */
export function plateHitAt(hits, x, y, pad = 0) {
  for (let i = (hits?.length ?? 0) - 1; i >= 0; i--) {
    const b = hits[i];
    if (x >= b.x0 - pad && x <= b.x1 + pad && y >= b.y0 - pad && y <= b.y1 + pad) return b;
  }
  return null;
}

/** The tooltip of plate mark `kind` (`star`, `wonder`, `winter`) on `city` (the view's city), as `{title,
 *  lines: [{text, colour?}], reminders: [{keyword} | {attitude}]}` (the keywords' and the
 *  attitudes' reminders to show with it); null when there is nothing to say. `ctx`: `civ` (the
 *  owner's civilization), `wonderName`, `wonderTier`, `wonderHelp`.
 *  - star: `Capital of the Svartalfar.`
 *  - wonder (the Wonder the city holds; docs/CARDS.md, section 1): `✦ Wonder: Elemental Foundry`
 *    and its help; a stronghold's adds `Stronghold (tier II)`, with that keyword's reminder;
 *  - winter (the city where Auric ascended; docs/ARMAGEDDON_ENDING.md): `❄ Endless Winter` and where
 *    it stands (the view's `winter`), with that keyword's reminder. */
export function plateTip(kind, city, { civ = null, wonderName = null, wonderTier = null, wonderHelp = null } = {}) {
  switch (kind) {
    case "star":
      return city && civ ? { title: `Capital of the ${civ}.`, lines: [], reminders: [] } : null;
    case "winter":
      return city?.winter ? { title: "❄ Endless Winter", lines: [{ text: city.winter }], reminders: [{ keyword: "KEYWORD_ENDLESS_WINTER" }] } : null;
    case "wonder": {
      if (!city || !wonderName) return null;
      const lines = [];
      if (wonderHelp) lines.push({ text: wonderHelp });
      // A barbarian city that holds it (the view's `stronghold`): the keyword and its tier, which
      // is the stronghold's (its garrison), so a civilization's city does not show one.
      if (city.stronghold) lines.push({ text: `Stronghold${wonderTier ? ` (tier ${wonderTier})` : ""}` });
      const reminders = city.stronghold ? [{ keyword: "KEYWORD_STRONGHOLD" }] : [];
      return { title: `✦ Wonder: ${wonderName}`, lines, reminders };
    }
  }
  return null;
}
