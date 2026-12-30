// The menu has its own track. Only the five game tracks can be selected or queued.
export const TITLE_TRACK = "morn-came-and-went";

const tracks = [
  ["lanterns-on-the-inland-sea", "Lanterns on the Inland Sea"],
  ["the-first-thaw", "The First Thaw"],
  ["copper-market", "Copper Market"],
  ["the-top-blew-off-the-circus", "The Top Blew Off the Circus"],
  ["after-the-drums-of-time", "After the Drums of Time"],
];

export const playlists = [
  {
    id: "soundtrack", title: "Electro swing mix",
    tracks: ["lanterns-on-the-inland-sea", "copper-market", "the-top-blew-off-the-circus",
      "the-first-thaw", "lanterns-on-the-inland-sea", "after-the-drums-of-time", "copper-market", "the-first-thaw"],
  },
  { id: "wordless", title: "Instrumentals only", tracks: ["lanterns-on-the-inland-sea", "the-first-thaw", "copper-market"] },
  ...tracks.map(([id, title]) => ({ id, title, tracks: [id] })),
];

/** One reusable media element per context, including on browsers that grant playback per element.
 *  The source is assigned on resume only. No preload, playlist fetch or decoded album in memory. */
export function createDeck(ctx) {
  const audio = new Audio();
  audio.preload = "none";
  const source = ctx.createMediaElementSource(audio);
  const out = ctx.createGain();
  source.connect(out);
  out.connect(ctx.destination);
  let current = null;

  function close() {
    current = null;
    audio.onended = audio.onerror = null;
    audio.pause();
    if (audio.hasAttribute("src")) {
      audio.removeAttribute("src");
      audio.load(); // Cancel any remaining download, including when leaving the title.
    }
  }

  function select(id, advance, failed) {
    const track = {
      out, close,
      pause: () => audio.pause(),
      get paused() { return audio.paused; },
      resume() {
        if (current !== track) return;
        if (!audio.hasAttribute("src")) {
          audio.loop = !advance;
          audio.onended = advance;
          audio.onerror = () => {
            if (current === track) failed();
          };
          // Relative to index.html so a static site can live under any path.
          audio.src = `app/music/${id}.webm`;
        }
        audio.play().catch((e) => {
          // A blocked autoplay can be retried on the next gesture. A pause cancels a pending play.
          if (current === track && e.name !== "NotAllowedError" && e.name !== "AbortError") failed();
        });
      },
    };
    current = track;
    return track;
  }

  return { select };
}
