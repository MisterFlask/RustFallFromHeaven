# Intro cinematic: working files

The eight stills of the *Erebus Goes To Hell* intro, peeled into parallax layers, and the code that
peels them and knits them back together under a moving camera. This is material for the edit, not
the edit: there is no narration, score or final timing here yet.

There are three sets of pictures:

- **ink** (`stills/`): the eight stills as handed over, in the inked Darkest Dungeon manner.
- **hd2d** (`stills_hd2d/`): each ink still repainted as HD pixel art in the manner of the game's
  leader portraits, and composited with the game's HD-2D look (see "The HD-2D set" below). Same
  compositions, layers and camera moves as the ink set.
- **free** (`stills_free/`): the same style and look, painted from the script alone: the image model
  never sees an ink still, so the compositions are its own (see "The free set" below). Ten stills,
  with their own layers and camera moves (`layers_free.json`).

`peel.py`, `render.py` and `demo.py` take `--set hd2d` or `--set free`; without it they work on the
ink set.

```
handoff/             The script and storyboard as handed over (script.txt, storyboard.json, ...)
layers.json          Per still: its layers (nearest first, with depth) and a test camera move
peel.py              Asks Nano Banana 3 for each layer's matte and plate; writes checks and review sheets
render.py            Composites the layers under the camera into out/<id>.mp4
demo.py              One video that builds each still up plane by plane, then moves it (out/peel_demo.mp4)
restyle.py           Paints the hd2d set (from the ink stills' layouts) and the free set (from words)
hd2d.json            The hd2d set: pixel grid, lens and glow, and per still its focus, particles and description
free.json            The free set: the same, with each shot described from the narration it accompanies
layers_free.json     The free set's layers and camera moves (layers.json's format)
stills_hd2d/<id>/    The repainted still and its layers, laid out as stills/<id>/
stills_free/<id>/    The free set's still and its layers, laid out as stills/<id>/
stills/<id>/
  source.jpg         The still as handed over (2720x1530; they were JPEGs named .png)
  matte_<layer>.png  Where the layer is (8-bit alpha)
  plate_<layer>.jpg  The picture with that layer painted out
  review.jpg         Source | finished background | each layer on magenta
  qa.json            Alignment numbers for each layer, and any flags
work/, out/          Raw model output and rendered clips (not committed)
```

## How a still is put together

A layer's pixels are the still's own, cut by the matte. The plate is used only in and around the hole
the layer leaves, so everything that was visible in the original is still the original. With two
layers, the second is peeled from the picture that the first plate has already filled. `render.py`
then moves each plane by its depth: a plane at depth 1 zooms 2.5 times and slides 4 times as fast as
the background (`GAIN_ZOOM`, `GAIN_TRUCK`).

```bash
python3 media/intro/render.py --width 960 --frames   # test clips of every still, half size
python3 media/intro/render.py 05 --flat              # one still, unpeeled, same move
python3 media/intro/render.py --check                # does any plane's cut edge enter the frame?
python3 media/intro/peel.py 03 --redo spears         # ask the model again for one layer (needs GEMINI_API_KEY)
python3 media/intro/peel.py --process                # rebuild mattes and sheets from work/, no model calls
```

## The HD-2D set

`restyle.py` does not show the model the ink still. It shows a small blurred copy of it (416 px
wide, enough for where things are and what colour, too little for line work), a description of the
scene from `hd2d.json`, and the two leader-portrait anchors of `tools/m7/anchors/`. Asked to repaint
the ink still itself, the model kept the ink lines in two tries of three; from the blurred layout it
repainted all eight and held every composition. The repaints are then peeled exactly as the ink
stills are (`peel.py --set hd2d`), with the layers of `layers.json`.

`render.py --set hd2d` then draws them as the game draws its map (`docs/HD2D.md`):

- **Pixel planes.** Each plane is box-reduced to a 480x270 grid and drawn back at 6 px to the art
  pixel, the way `tools/m7/leaders.py` reduces a portrait. A sprite's edge is all or nothing, except
  for layers listed under a still's `soft` (edges of spray or smoke).
- **Depth of field.** A plane is blurred by `dof` times its distance in depth from the still's
  `focus`, so the subject is sharp pixel art and what is behind or before it goes soft.
- **Particles.** Embers, snow or dust, one or two art pixels each, on the art grid.
- **Glow and vignette.** Bright pixels spill light (`bloom`); the corners darken.

```bash
python3 media/intro/restyle.py 05 --redo             # repaint one still (needs GEMINI_API_KEY)
python3 media/intro/peel.py --set hd2d               # peel the repaints
python3 media/intro/render.py --set hd2d --check     # the edge check, for this set
python3 media/intro/demo.py --set hd2d --moves-only  # all eight camera moves -> out/moves_hd2d.mp4
```

Limits of this set: the repaints are new pictures on the old layouts, so small things differ from
the ink stills (faces, the number of travellers, the shape of a banner). The lettering of the title
still is drawn by the model; it is spelled right in the kept take and must be read again after any
redo.

## The free set

A second way to get the game's style, with no picture of the ink stills in the loop. `free.json`
describes each shot in words, written from the line of narration it sits under; `restyle.py --set
free` gives the model those words and the two leader-portrait anchors, and the model composes the
picture. All ten were kept as first takes.

What is different from the hd2d set:

- **Ten stills, not eight.** The lifeboats beat is three full-frame shots (`06a` the tower, `06b`
  the altar, `06c` the city) where the ink set has one triptych whose panels are too narrow to fill
  the frame.
- **The king is a character.** `free.json` holds one description of him (`king`) that goes into
  both shots he is in, so the man writing in 01 is the man kneeling in 07.
- **The pact has a third plane.** The demon behind the contract is its own layer, between the
  contract and the hall.
- **Its own layers and cameras.** `layers_free.json` was written after the pictures were made, since
  the layer descriptions and focus points depend on what the model painted. Repainting a still means
  reading its entry there again.

```bash
python3 media/intro/restyle.py --set free 07 --redo  # paint one shot again (needs GEMINI_API_KEY)
python3 media/intro/peel.py --set free               # peel the free set
python3 media/intro/demo.py --set free --moves-only  # all ten camera moves -> out/moves_free.mp4
```

## The layers

The table is the ink and hd2d sets'; the free set's layers are in `layers_free.json`.

| Still | Layers (nearest first) | Notes |
|---|---|---|
| 01 the transmission | hand | Contact shadow added under the hand. |
| 02 the thaw | ridge | The ridge and every traveller on it are one plane. |
| 03 the failure | spears, sword | The first try put the spear lying on the ground in the near plane; the description now excludes it. |
| 04 the descent | city | The cut includes a skirt of sea at the city's base. |
| 05 the realization | near_crowd, clifftop | Three planes with the sea and sky. |
| 06 the lifeboats | subjects | Tower, altar and city each lift off their own panel. The camera spotlights one panel at a time, full height. |
| 07 the pact | king, contract | The contract is its own plane, so it can float and flicker by itself. |
| 08 title screen | logo | Lettering and crown lift off the ember background. |

Every layer passed the checks in `qa.json`: no shift against the original, the plate unchanged
outside the layer, and the cut-out not redrawn. The checks do not judge taste; `review.jpg` does.

## Known limits

- The mattes are hard-edged. Smoke, spray, flames and loose sparks at a layer's edge are either in
  the layer or left behind; nothing is semi-transparent (in the hd2d set, a `soft` layer keeps the
  half-covered art pixels of its edge).
- The plates invent what was hidden. It is only ever seen in the few pixels a layer uncovers as it
  moves, so do not move a layer far.
- The camera moves in `layers.json` are test moves that follow the storyboard's directions. The real
  ones will be timed to the narration.
