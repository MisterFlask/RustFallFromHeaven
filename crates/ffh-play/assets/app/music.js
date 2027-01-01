// Music is off by default. When enabled, stream only the active recording, from the
// first user gesture on. The title screen has its own recording.
// See docs/MUSIC.md. Failures must never prevent playing the game.

import { createDeck, playlists, TITLE_TRACK } from "./music_tracks.js";

const PREFS_KEY = "ffh.music";
/** Seconds: the fade in at the start, the fade when the music is switched off or on. */
const FADE_IN = 3;
const FADE = 0.6;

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
  /** The recording at hand; null before the first gesture and after a recording failed. */
  player: null,
  /** A timer that suspends the context once the fade out is over. */
  resting: null,
  /** A timer that lets the old recording go and starts the chosen piece once the old one has
   *  faded (`setPiece`). While it runs nothing else fades. */
  swap: null,
  inited: false,
  error: null,
};

const isPiece = (id) => playlists.some((p) => p.id === id);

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

/** Hands the chosen recording to the deck. Its URL is requested when it is resumed. */
function startPiece() {
  const list = state.title ? [TITLE_TRACK] : playlists.find((p) => p.id === state.piece).tracks;
  state.deck ??= createDeck(state.ctx);
  const advance = list.length === 1 ? null : () => {
    if (state.swap) return;
    state.index = (state.index + 1) % list.length;
    swapNow();
  };
  state.player = state.deck.select(list[state.title ? 0 : state.index], advance, drop);
  state.player.out.gain.value = 0;
}

/** A recording that cannot be played leaves silence, not a walk through the rest of the playlist
 *  looking for a working URL. It is tried again when the player switches the music on or chooses
 *  another piece, when the title screen comes or goes, and on a return to the tab; not on every
 *  click. */
function drop() {
  state.player?.close();
  state.player = null;
}

function swapNow() {
  try {
    state.swap = null;
    drop();
    if (!state.ctx) return;
    startPiece();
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
    if (state.player && state.on && state.ctx.state === "running" && !state.resting && !globalThis.document?.hidden) {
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

/** A context's suspend, resume and close answer with promises: one refused is no one's error. */
const quiet = () => {};

function fail(e) {
  state.error = e;
  console.warn("music: stopped:", e);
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
  state.player.resume();
}

/** Starts or resumes on a gesture, or when returning to a previously activated tab. */
function play() {
  if (!AudioCtx || state.error || globalThis.document?.hidden) return;
  clearTimeout(state.resting);
  state.resting = null;
  const first = !state.ctx;
  if (first) {
    state.ctx = new AudioCtx({ latencyHint: "playback" });
  }
  if (!state.player) startPiece();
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
    state.player?.pause();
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
    if (state.ctx && !state.player) return; // The recording failed (`drop`).
    if (state.ctx?.state === "running" && state.player?.paused === false) return;
    play();
  } catch (e) {
    fail(e);
  }
}

function onVisibility() {
  try {
    if (!state.ctx) return;
    if (globalThis.document.hidden) {
      state.player?.pause();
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
    return !!state.player && state.ctx?.state === "running" && !state.resting;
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
    return playlists.map(({ id, title }) => ({ id, title }));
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
