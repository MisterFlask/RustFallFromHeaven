"""Image-model wrapper (OpenAI, or Google Gemini / Nano Banana 3) with a spend ledger.

  python tools/imggen.py gen  --tag M6/units --model gpt-image-1.5 --prompt "..." --out a.png
  python tools/imggen.py edit --tag M7/units --model gpt-image-1.5 --image ref.png --image crop.png \
                              --prompt "..." --out b.png [--mask m.png] [--input-fidelity high]
  python tools/imggen.py spend          # totals per tag
  python tools/imggen.py models         # Gemini image models the GEMINI_API_KEY can use

--model gemini-nano-banana-3 (any model starting with gemini or nano-banana) uses lib/gemini.py and
GEMINI_API_KEY instead of OPENAI_API_KEY: same flags, except --quality, --mask, --input-fidelity and
--stream are ignored, --size also takes 1K/2K/4K/8K (with --aspect W:H), and --n makes N calls.

Common options: --size 1024x1024|1536x1024|1024x1536|auto  --quality low|medium|high|auto
                --background transparent|opaque|auto  --n N  --prompt-file f.txt
Multiple outputs are written as out_1.png, out_2.png ...
Each call appends to <package>/spend.jsonl (including the full prompt and the ordered --image list), with its cost
estimated from the token usage and PRICES below. Nothing is capped here: the owner limits spend on the platform side
(2026-11-05). Prints one JSON line.
Unsupported optional params are dropped automatically and the call retried.
--stream N asks for a streamed response with N partial images (1-3; n must be 1): the bytes keep
flowing while the model works, for routes that cut a silent connection (high-quality calls to the
slower models run past such a cutoff otherwise). Only the final image is saved.
"""
import argparse, base64, json, os, sys, time
from pathlib import Path
import requests

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gemini

ROOT = Path(__file__).resolve().parent.parent  # package root: spend.jsonl lives here
LEDGER = ROOT / "spend.jsonl"
API = "https://api.openai.com/v1/images"

# $ per 1M tokens (text_in, image_in, image_out). Deliberately conservative (>= published/aggregator prices).
PRICES = {"gpt-image-1-mini": (2.5, 2.5, 10.0)}
DEFAULT_PRICE = (5.0, 10.0, 40.0)
OUT_TOKENS = {  # approx output tokens per image by quality for a 1024x1024 frame
    "low": 272, "medium": 1056, "high": 4160, "auto": 4160}


def price(model):
    return PRICES.get(model, DEFAULT_PRICE)


def area_factor(size):
    if not size or size == "auto":
        return 1.5
    try:
        w, h = (int(v) for v in size.lower().split("x"))
        return (w * h) / (1024 * 1024)
    except Exception:
        return 1.5


def estimate(model, size, quality, n, n_images):
    if gemini.is_gemini(model):
        return gemini.estimate(model, size, n, n_images)
    _, pi, po = price(model)
    out = OUT_TOKENS.get(quality or "auto", 4160) * area_factor(size) * n
    return out * po / 1e6 + n_images * 6000 * pi / 1e6 + 0.002


def ledger():
    rows = []
    if LEDGER.exists():
        for line in LEDGER.read_text(encoding="utf-8").splitlines():
            if line.strip():
                try:
                    rows.append(json.loads(line))
                except Exception:
                    pass
    return rows


def spent(prefix=None):
    return sum(r.get("usd", 0) for r in ledger() if prefix is None or r.get("tag", "").split("/")[0] == prefix)


def cost_from_usage(model, usage, fallback):
    if not usage:
        return fallback
    if gemini.is_gemini(model):
        return gemini.cost(model, usage)
    pt, pi, po = price(model)
    det = usage.get("input_tokens_details") or {}
    txt = det.get("text_tokens", usage.get("input_tokens", 0) if not det else 0)
    img = det.get("image_tokens", 0)
    out = usage.get("output_tokens", 0)
    return txt * pt / 1e6 + img * pi / 1e6 + out * po / 1e6


def read_stream(r):
    """The final image and usage from a streamed images response (server-sent events): the event
    whose type ends in `.completed` carries both; partial images are skipped."""
    for line in r.iter_lines(decode_unicode=True):
        if not line or not line.startswith("data:"):
            continue
        ev = json.loads(line[5:].strip())
        if ev.get("type", "").endswith(".completed"):
            meta = {k: v for k, v in ev.items() if k not in ("b64_json", "usage")}
            return {"data": [{"b64_json": ev.get("b64_json")}], "usage": ev.get("usage"), "meta": meta}
        if ev.get("type") == "error" or "error" in ev:
            raise ValueError(json.dumps(ev)[:500])
    raise ValueError("stream ended without a completed event")


def call(kind, model, prompt, size, quality, background, n, images, mask, input_fidelity, extra, stream=0):
    if gemini.is_gemini(model):
        return gemini.call(kind, model, prompt, size, quality, background, n, images, mask, input_fidelity, extra, stream)
    headers = {"Authorization": "Bearer " + os.environ["OPENAI_API_KEY"]}
    params = {"model": model, "prompt": prompt, "n": n}
    opt = {"size": size, "quality": quality, "background": background, "moderation": "low",
           "input_fidelity": input_fidelity if kind == "edit" else None, "output_format": "png"}
    if stream:
        opt.update({"stream": "true" if kind == "edit" else True, "partial_images": stream})
    opt.update(extra or {})
    opt = {k: v for k, v in opt.items() if v not in (None, "")}
    rl_wait, attempts, dropped = 0.0, 0, []
    while True:
        attempts += 1
        body = dict(params, **opt)
        t0 = time.time()
        try:
            if kind == "gen":
                r = requests.post(f"{API}/generations", headers=headers, json=body, timeout=420, stream=bool(stream))
            else:
                files = [("image[]", (Path(p).name, open(p, "rb"), "image/png")) for p in images]
                if mask:
                    files.append(("mask", (Path(mask).name, open(mask, "rb"), "image/png")))
                data = {k: str(v) for k, v in body.items()}
                r = requests.post(f"{API}/edits", headers=headers, data=data, files=files, timeout=420, stream=bool(stream))
        except requests.RequestException as e:
            if attempts < 4:
                time.sleep(5 * attempts); rl_wait += 5 * attempts; continue
            return None, {"error": f"network: {e}"}, time.time() - t0, rl_wait, dropped
        latency = time.time() - t0
        if r.status_code == 200:
            if "stream" in opt:
                try:
                    res = read_stream(r)
                except (ValueError, requests.RequestException) as e:
                    return None, {"error": f"stream: {e}"}, time.time() - t0, rl_wait, dropped
                return res, None, time.time() - t0, rl_wait, dropped
            return r.json(), None, latency, rl_wait, dropped
        txt = r.text[:600]
        if r.status_code in (429, 500, 502, 503, 504) and attempts < 6:
            wait = min(60, 4 * 2 ** (attempts - 1))
            time.sleep(wait); rl_wait += wait; continue
        if r.status_code == 400:
            low = txt.lower()
            hit = None
            for k in list(opt):
                if f"'{k}'" in low or f'"{k}"' in low or f" {k} " in low or f"{k}." in low or f"parameter: {k}" in low or f"`{k}`" in low:
                    hit = k; break
            if hit and hit not in ("size",) and attempts < 6:
                dropped.append(hit); opt.pop(hit); continue
            if "transparent" in low and "background" in opt and attempts < 6:
                dropped.append("background"); opt.pop("background"); continue
        return None, {"status": r.status_code, "error": txt}, latency, rl_wait, dropped


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["gen", "edit", "spend", "models"])
    ap.add_argument("--tag")
    ap.add_argument("--model", default="gpt-image-1.5")
    ap.add_argument("--prompt"); ap.add_argument("--prompt-file")
    ap.add_argument("--size", default="1024x1024")
    ap.add_argument("--quality", default="high")
    ap.add_argument("--background", default=None)
    ap.add_argument("--n", type=int, default=1)
    ap.add_argument("--image", action="append", default=[])
    ap.add_argument("--mask")
    ap.add_argument("--input-fidelity", default=None)
    ap.add_argument("--out")
    ap.add_argument("--aspect", default=None, help="Gemini only: aspect ratio W:H with --size 1K/2K/4K/8K")
    ap.add_argument("--stream", type=int, default=0, help="streamed response with N partial images (1-3; needs --n 1)")
    a = ap.parse_args()
    if a.stream and a.n != 1:
        raise SystemExit("--stream needs --n 1")

    if a.cmd == "models":
        gemini.models()
        return
    if a.cmd == "spend":
        by = {}
        for r in ledger():
            parts = r.get("tag", "?").split("/")
            for k in {parts[0], "/".join(parts[:2])}:
                by[k] = by.get(k, 0) + r.get("usd", 0)
        print(json.dumps({"total_spent": round(spent(), 3),
                          "by_tag": {k: round(v, 3) for k, v in sorted(by.items())}}, indent=1))
        return
    if not a.tag or not a.out:
        raise SystemExit("--tag and --out are required")
    prompt = a.prompt or Path(a.prompt_file).read_text(encoding="utf-8")
    est = estimate(a.model, a.size, a.quality, a.n, len(a.image))
    res, err, latency, rl_wait, dropped = call(a.cmd, a.model, prompt, a.size, a.quality, a.background, a.n,
                                               a.image, a.mask, a.input_fidelity,
                                               {"aspect_ratio": a.aspect} if a.aspect else None, a.stream)
    usage = (res or {}).get("usage")
    usd = cost_from_usage(a.model, usage, est) if res else 0.0
    files = []
    if res:
        out = Path(a.out); out.parent.mkdir(parents=True, exist_ok=True)
        for i, d in enumerate(res.get("data", [])):
            p = out if a.n == 1 else out.with_name(f"{out.stem}_{i + 1}{out.suffix}")
            if d.get("b64_json"):
                p.write_bytes(base64.b64decode(d["b64_json"]))
            elif d.get("url"):
                p.write_bytes(requests.get(d["url"], timeout=120).content)
            files.append(str(p))
    row = {"t": int(time.time()), "tag": a.tag, "cmd": a.cmd, "model": a.model, "size": a.size,
           "quality": a.quality, "n": a.n, "n_images": len(a.image), "latency": round(latency, 1),
           "rl_wait": round(rl_wait, 1), "usd": round(usd, 4), "usage": usage, "ok": bool(res), "stream": a.stream,
           "meta": (res or {}).get("meta"),
           "dropped_params": dropped, "files": files, "error": err,
           "prompt": prompt, "images": a.image}
    with open(LEDGER, "a", encoding="utf-8") as f:
        f.write(json.dumps(row) + "\n")
    print(json.dumps({"ok": bool(res), "files": files, "latency": row["latency"], "rl_wait": row["rl_wait"],
                      "usd": row["usd"], "spent_total": round(spent(), 3), "dropped_params": dropped,
                      "error": err}))


if __name__ == "__main__":
    main()
