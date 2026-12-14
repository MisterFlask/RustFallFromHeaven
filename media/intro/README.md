# Intro cinematic: working files

The eight stills of the *Erebus Goes To Hell* intro, peeled into parallax layers, and the code that
peels them and knits them back together under a moving camera. This is material for the edit, not
the edit: there is no narration, score, particle layer or final timing here yet.

```
handoff/             The script and storyboard as handed over (script.txt, storyboard.json, ...)
layers.json          Per still: its layers (nearest first, with depth) and a test camera move
peel.py              Asks Nano Banana 3 for each layer's matte and plate; writes checks and review sheets
render.py            Composites the layers under the camera into out/<id>.mp4
demo.py              One video that builds each still up plane by plane, then moves it (out/peel_demo.mp4)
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

## The layers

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
  the layer or left behind; nothing is semi-transparent.
- The plates invent what was hidden. It is only ever seen in the few pixels a layer uncovers as it
  moves, so do not move a layer far.
- The camera moves in `layers.json` are test moves that follow the storyboard's directions. The real
  ones will be timed to the narration.
