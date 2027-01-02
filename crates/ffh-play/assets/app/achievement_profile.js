// The achievements this browser has earned (docs/HUMAN.md, "Achievements"), across games: pure
// functions over the profile, the server's list (`data.achievements`) and a game's progress (the
// view's `achievements`), and its place in localStorage. No DOM: tested by
// assets/test/achievements.test.mjs.
//
// The profile: `{v: 1, earned: {id: ms since 1970}}`.

const KEY = "ffh.achievements";

export function emptyProfile() {
  return { v: 1, earned: {} };
}

/** A profile as read back: anything that is not one is an empty profile. */
export function readProfile(text) {
  const p = emptyProfile();
  try {
    const j = JSON.parse(text ?? "null");
    for (const [id, at] of Object.entries(j?.earned ?? {})) if (Number.isFinite(at)) p.earned[id] = at;
  } catch {
    /* broken: empty */
  }
  return p;
}

/** The profile with a game's `progress` (null: the game earns nothing) taken in: `{profile,
 *  earned, changed}`, `earned` the entries of `list` it earned just now. `profile` is a new one
 *  when `changed`. */
export function takeProgress(profile, list, progress, now) {
  const earned = [];
  let changed = false;
  if (!Array.isArray(progress) || !list) return { profile, earned, changed };
  const next = { v: 1, earned: { ...profile.earned } };
  list.forEach((a, i) => {
    if (progress[i] >= a.goal && !Object.hasOwn(next.earned, a.id)) {
      next.earned[a.id] = now;
      earned.push(a);
      changed = true;
    }
  });
  return { profile: changed ? next : profile, earned, changed };
}

/** How far `list[i]` has come: `{done, at, have, goal}`; `have` is this game's count (0 without
 *  one). */
export function standing(profile, list, progress, i) {
  const a = list[i];
  const done = Object.hasOwn(profile.earned, a.id);
  const now = Number(progress?.[i] ?? 0);
  return { done, at: done ? profile.earned[a.id] : null, have: done ? a.goal : Math.min(now, a.goal), goal: a.goal };
}

/** How many of the list are earned (an id no longer in the list does not count). */
export function tally(profile, list) {
  return (list ?? []).filter((a) => Object.hasOwn(profile.earned, a.id)).length;
}

/** The list by its groups, in its order: `[{group, items: [[a, index]]}]`. */
export function byGroup(list) {
  const out = [];
  (list ?? []).forEach((a, i) => {
    let g = out.find((x) => x.group === a.group);
    if (!g) out.push((g = { group: a.group, items: [] }));
    g.items.push([a, i]);
  });
  return out;
}

/** The profile while this page cannot store one (a private window, blocked storage). */
let kept = emptyProfile();

/** Read each time: another tab may have earned some since. */
export function loadProfile() {
  try {
    const text = globalThis.localStorage?.getItem(KEY);
    if (text) kept = readProfile(text);
  } catch {
    /* blocked: this page's */
  }
  return kept;
}

export function saveProfile(p) {
  kept = p;
  try {
    globalThis.localStorage?.setItem(KEY, JSON.stringify(p));
  } catch {
    /* blocked: kept for this page */
  }
}
