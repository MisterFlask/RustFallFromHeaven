// Music is off by default. When enabled, stream only the active recording or schedule the
// chosen Web Audio score on the first user gesture. The title screen has its own recording.
// See docs/MUSIC.md. Failures must never prevent playing the game.

import { createDeck, playlists, TITLE_TRACK } from "./music_tracks.js";
import { PIECES, compile } from "./music_score.js";
import { createOrchestra, settingsFor } from "./music_synth.js";

const PREFS_KEY = "ffh.music";
/** How far ahead of the clock notes are handed to the orchestra, and how often. The map can hold
 *  the page for a second or two (a new game's first frame): the music must already be scheduled. */
const AHEAD = 4;
const TICK_MS = 400;
/** Seconds: the fade in at the start, the fade when the music is switched off or on. */
const FADE_IN = 3;
const FADE = 0.6;

/** Hands out a looping piece's notes in windows of the context's time: `take(now, until)` gives,
 *  in order, the notes that start before `until`, with `t` in the context's seconds. A playing is
 *  followed by `gap` seconds of silence and the next one (`pass` counts them: music_score.js
 *  `compile`). When the page stalled and a note's time has passed, the music does not skip or
 *  bunch up: everything from that note on moves later by the time lost. */
export class Conductor {
  constructor(piece, { gap = piece.gap ?? 8, lead = 0.25 } = {}) {
    this.piece = piece;
    this.gap = gap;
    this.lead = lead;
    this.pass = 0;
    this.origin = null;
    this.score = null;
    this.next = 0;
  }

  take(now, until) {
    if (this.origin === null) {
      this.origin = now + this.lead;
      this.score = compile(this.piece, this.pass);
    }
    const out = [];
    for (;;) {
      if (this.next >= this.score.events.length) {
        if (!this.score.events.length) break;
        this.origin += this.score.seconds + this.gap;
        this.pass += 1;
        this.score = compile(this.piece, this.pass);
        this.next = 0;
        continue;
      }
      const e = this.score.events[this.next];
      if (this.origin + e.t >= until) break;
      if (this.origin + e.t < now + 0.02) this.origin += now + this.lead - (this.origin + e.t);
      out.push({ ...e, t: this.origin + e.t });
      this.next += 1;
    }
    return out;
  }
}

/** One playing of a piece rendered to a buffer (an OfflineAudioContext: faster than real time and
 *  the same nodes as the page's): what the measurements read (tools/music-demo.mjs, docs/MUSIC.md).
 *  `only`: the voices to keep; `mix`: other levels than the piece's own; `hall`: another level for
 *  the hall (0: the dry sound alone). */
export async function renderPiece(piece, { sampleRate = 44100, pass = 0, tail = 7, only = null, mix, hall } = {}) {
  const score = compile(piece, pass);
  const total = score.seconds + tail;
  const ctx = new OfflineAudioContext(2, Math.ceil(total * sampleRate), sampleRate);
  const orchestra = createOrchestra(ctx, { ...settingsFor(piece), ...(mix ? { mix } : {}), ...(hall !== undefined ? { hall } : {}) });
  const events = score.events.filter((e) => !only || only.includes(e.voice));
  const lead = 0.1;
  const step = 2;
  let next = 0;
  // Notes are handed over a window at a time, as the page does it, so the graph stays small.
  const fill = (until) => {
    for (; next < events.length && events[next].t + lead < until; next++) orchestra.play({ ...events[next], t: events[next].t + lead });
  };
  fill(step + 1);
  for (let t = step; t < total; t += step) {
    ctx.suspend(t).then(() => {
      fill(t + step + 1);
      ctx.resume();
    });
  }
  return ctx.startRendering();
}

// ---------------------------------------------------------------------------------------------
// The player

const AudioCtx = globalThis.AudioContext ?? globalThis.webkitAudioContext ?? null;

/** The piece played when none was chosen, or the one chosen is gone. */
const DEFAULT_PIECE = "soundtrack";
/** Seconds: the fade out of the old piece when another is chosen. */
const SWAP_FADE = 0.3;

const state = {
  on: false,
  volume: 0.8,
  title: false,
  index: 0,
  deck: null,
  piece: DEFAULT_PIECE,
  ctx: null,
  player: null,
  conductor: null,
  timer: null,
  /** A timer that suspends the context once the fade out is over. */
  resting: null,
  /** A timer that lets the old orchestra go and starts the chosen piece once the old one has
   *  faded (`setPiece`). While it runs nothing is scheduled and nothing fades. */
  swap: null,
  inited: false,
  error: null,
};

const choices = [...playlists, ...Object.values(PIECES)];
const isPiece = (id) => choices.some((p) => p.id === id);

function loadPrefs() {
  try {
    const p = JSON.parse(globalThis.localStorage?.getItem(PREFS_KEY) ?? "null");
    if (p && typeof p.on === "boolean") state.on = p.on;
    if (p && Number.isFinite(p.volume)) state.volume = Math.min(1, Math.max(0, p.volume));
    // A piece that is no longer there (or never was): the default, else no music on every load.
    if (p && isPiece(p.piece)) state.piece = p.piece;
  } catch {
    /* no storage, or not ours: the defaults */
  }
}

function savePrefs() {
  try {
    globalThis.localStorage?.setItem(PREFS_KEY, JSON.stringify({ on: state.on, volume: state.volume, piece: state.piece }));
  } catch {
    /* no storage */
  }
}

/** On a media failure use the local score without changing the player's preference.
 *  Never walk through the rest of the playlist trying to find a working URL. */
function startPiece(fallback = false) {
  const list = state.title ? [TITLE_TRACK] : playlists.find((p) => p.id === state.piece)?.tracks;
  if (list && !fallback) {
    try {
      state.deck ??= createDeck(state.ctx);
      const advance = list.length === 1 ? null : () => {
        if (state.swap) return;
        state.index = (state.index + 1) % list.length;
        swapNow();
      };
      state.player = state.deck.select(list[state.title ? 0 : state.index], advance, () => swapNow(true));
    } catch {
      // No HTML media support: the synthesized pieces still work.
    }
  }
  if (!state.player) {
    const piece = list ? PIECES.vigil : PIECES[state.piece];
    state.player = createOrchestra(state.ctx, settingsFor(piece));
    state.conductor = new Conductor(piece);
  }
  state.player.out.gain.value = 0;
}

function swapNow(fallback = false) {
  try {
    state.swap = null;
    clearInterval(state.timer);
    state.timer = null;
    state.player?.close();
    state.player = null;
    state.conductor = null;
    if (!state.ctx) return;
    startPiece(fallback);
    if (state.on && state.ctx.state === "running" && !state.resting && !globalThis.document?.hidden) {
      sound(FADE);
    }
  } catch (e) {
    fail(e);
  }
}

function changeMusic() {
  try {
    if (!state.ctx) return;
    clearTimeout(state.swap);
    if (state.on && state.ctx.state === "running" && !state.resting && !globalThis.document?.hidden) {
      ramp(state.player.out.gain, 0, SWAP_FADE);
      state.swap = setTimeout(swapNow, SWAP_FADE * 1000);
    } else {
      swapNow();
    }
  } catch (e) {
    fail(e);
  }
}

/** The volume as a gain: the slider's middle should sound like half. */
const gainOf = (volume) => volume * volume;

function tick() {
  try {
    const { ctx, player, conductor } = state;
    if (!ctx || ctx.state !== "running" || state.swap || !conductor) return;
    const now = ctx.currentTime;
    for (const e of conductor.take(now, now + AHEAD)) player.play(e);
  } catch (e) {
    fail(e);
  }
}

/** A context's suspend, resume and close answer with promises: one refused is no one's error. */
const quiet = () => {};

function fail(e) {
  state.error = e;
  console.warn("music: stopped:", e);
  clearInterval(state.timer);
  state.timer = null;
  clearTimeout(state.swap);
  state.swap = null;
  try {
    state.player?.close();
    state.ctx?.close().catch(quiet);
  } catch {
    /* already closed */
  }
  state.ctx = null;
}

/** Moves the volume to `level` over `seconds`, from wherever a fade under way has brought it.
 *  While a piece is being swapped the old one keeps fading out: the swap fades the new one in. */
function fadeTo(level, seconds) {
  if (state.swap || !state.player) return;
  ramp(state.player.out.gain, level, seconds);
}

function ramp(g, level, seconds) {
  const now = state.ctx.currentTime;
  if (g.cancelAndHoldAtTime) {
    g.cancelAndHoldAtTime(now);
  } else {
    g.cancelScheduledValues(now);
    g.setValueAtTime(g.value, now);
  }
  g.linearRampToValueAtTime(level, now + seconds);
}

function sound(fade) {
  if (state.swap) return;
  fadeTo(gainOf(state.volume), fade);
  if (state.conductor) {
    if (!state.timer) state.timer = setInterval(tick, TICK_MS);
    tick();
  } else {
    state.player.resume();
  }
}

/** Starts or resumes on a gesture, or when returning to a previously activated tab. */
function play() {
  if (!AudioCtx || state.error || globalThis.document?.hidden) return;
  clearTimeout(state.resting);
  state.resting = null;
  const first = !state.ctx;
  if (first) {
    state.ctx = new AudioCtx({ latencyHint: "playback" });
    startPiece();
  }
  state.ctx.resume().catch(quiet);
  sound(first ? FADE_IN : FADE);
}

/** Fades out, then rests the context: its clock stops, so the music picks up where it was. */
function rest() {
  if (!state.ctx) return;
  fadeTo(0, FADE);
  clearTimeout(state.resting);
  state.resting = setTimeout(() => {
    state.resting = null;
    clearInterval(state.timer);
    state.timer = null;
    state.player?.pause?.();
    state.ctx?.suspend().catch(quiet);
  }, FADE * 1000 + 100);
}

/** Whether the page has had the key or click the browser asks for before sound. */
function allowed() {
  return globalThis.navigator?.userActivation?.hasBeenActive ?? true;
}

function onGesture() {
  try {
    if (!state.on || !allowed() || globalThis.document?.hidden) return;
    if (state.ctx?.state === "running" && (state.timer || state.player?.paused === false)) return;
    play();
  } catch (e) {
    fail(e);
  }
}

function onVisibility() {
  try {
    if (!state.ctx) return;
    if (globalThis.document.hidden) {
      clearInterval(state.timer);
      state.timer = null;
      state.player?.pause?.();
      state.ctx.suspend().catch(quiet);
    } else if (state.on) {
      play();
    }
  } catch (e) {
    fail(e);
  }
}

/** The music's switch, piece and volume (Options). */
export const music = {
  /** Whether the music can play here: the browser has Web Audio and nothing has failed. */
  get available() {
    return !!AudioCtx && !state.error;
  },
  /** The remembered choice: music on. */
  get on() {
    return state.on;
  },
  /** The remembered volume, 0 to 1. */
  get volume() {
    return state.volume;
  },
  /** Whether it is sounding now. */
  get playing() {
    return !!state.ctx && state.ctx.state === "running" && !state.resting;
  },

  /** Reads the remembered choice and waits for the first key or click (main.js, once). */
  init() {
    if (state.inited) return;
    state.inited = true;
    loadPrefs();
    if (!AudioCtx || !globalThis.addEventListener) return;
    // The events that count as the player's own act for the browser.
    for (const type of ["mousedown", "pointerup", "touchend", "keydown"]) globalThis.addEventListener(type, onGesture, { capture: true, passive: true });
    globalThis.document?.addEventListener("visibilitychange", onVisibility);
  },

  /** Switches the music on or off (from a click, so it may start at once) and remembers it. */
  setOn(on) {
    state.on = !!on;
    savePrefs();
    try {
      if (state.on) play();
      else rest();
    } catch (e) {
      fail(e);
    }
  },

  /** Title music never becomes the saved choice, even when opening Options over the menu. */
  setTitle(visible) {
    if (state.title === visible) return;
    state.title = visible;
    changeMusic();
  },

  get piece() {
    return state.piece;
  },
  get pieces() {
    return choices.map(({ id, title, style }) => ({ id, title, style: style ?? "" }));
  },

  setPiece(id) {
    if (!isPiece(id) || id === state.piece) return;
    state.piece = id;
    state.index = 0;
    savePrefs();
    if (!state.title) changeMusic();
  },

  /** Sets the volume, 0 to 1, and remembers it. */
  setVolume(volume) {
    state.volume = Math.min(1, Math.max(0, Number(volume) || 0));
    savePrefs();
    try {
      if (state.ctx && state.on && !state.resting) fadeTo(gainOf(state.volume), 0.1);
    } catch (e) {
      fail(e);
    }
  },
};
