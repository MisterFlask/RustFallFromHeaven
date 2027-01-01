# The music

Enable **Music** in **Options → Sound** to hear **Morn Came and Went** on the title screen. It fades out
with the menu. The title track is excluded from the game playlists and the piece selector.

Open **Options → Sound → In-game music** to choose the **Electro swing mix** (default), **Instrumentals
only**, or one recording on repeat. The mix starts with two instrumentals,
then spaces the vocal songs out with more instrumental music. A previous choice is
preserved. The volume and music switch apply to both screens.

## Recordings

| Track | Use | Length | Source |
|---|---|---:|---|
| [Morn Came and Went](https://suno.com/song/d627fc53-e853-4151-9c18-9afd6fe6b6a2) | Title only | 4:07 | Original Suno take, adapted from Lord Byron’s *Darkness* |
| [Lanterns on the Inland Sea](https://suno.com/song/934976f9-9cb8-45f3-90fa-623d92357da9) | Instrumental | 3:02 | Suno, piano and upright bass |
| The First Thaw | Instrumental | 1:16 | Original arrangement for piano, flute, harp and electronic percussion |
| Copper Market | Instrumental | 1:41 | Original G minor swing for piano, reed, muted brass and electronic percussion |
| [The Top Blew Off the Circus](https://suno.com/song/d57931d5-0684-4ef3-b81c-34bcdc6c1a97) | Vocal | 3:20 | Suno, adapted from Archibald MacLeish’s *The End of the World* |
| [After the Drums of Time](https://suno.com/song/807db652-43ee-45fe-b474-0d36a3d28201) | Vocal | 4:25 | Suno, adapted from Wilfred Owen’s *The End* |

The two locally arranged recordings use the GeneralUser GS sound bank by S. Christian Collins,
sampled piano from the `@audio-samples/piano-velocity` packages, and synthesized percussion.
Only the rendered mixes ship. The Suno links identify the sources. Playback makes no requests
to Suno and requires no account.

Each file in `crates/ffh-play/assets/app/music/` is stereo Opus in a WebM container at 48 kHz,
88 kb/s constrained VBR, with integrated loudness near −18 LUFS. The six files total 12.2 MB.
The browser assigns a URL only when that track starts. It can buffer or cache the current file
and issue range requests. Changing tracks releases the previous source. Muted at startup via
the Music switch, the page requests no recording. A recording that cannot be
played leaves silence until the music is switched on again, another piece is chosen, the title
screen comes or goes, or the player returns to the tab.

The native server carries the tracks in its executable and handles single byte ranges. The
static site exports them as individual files, outside the engine and game data. The WebAssembly
build excludes the recordings. To add a recording, put its WebM file in that directory and
register its filename stem and title in `music_tracks.js`, then add it to the desired rotations.

## The modules

In `crates/ffh-play/assets/app/`, served with the rest of the client (`src/transport/http.rs`
`ASSETS`).

| Module | What it owns |
|---|---|
| `music_tracks.js` | The recordings, the playlists and the one media element that plays the active recording. |
| `music.js` | The player's choices (switch, volume, piece; `ffh.music` in the browser's storage), the title screen's track, fades and switching. |

Nothing sounds before the first key or click, as browsers require. Leaving the tab pauses the music.
Tests: `assets/test/music.test.mjs`, `assets/test/music_tracks.test.mjs`.

The game also had four pieces synthesized in the page (Vigil, Onslaught, Harvest Round, Umbra), with
their own orchestra and score format. The owner had them removed on 2027-01-01 as too
chiptune-like; they are in git before that date.
