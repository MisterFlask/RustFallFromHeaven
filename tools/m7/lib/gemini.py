"""Google Gemini image backend (Nano Banana 3) for imggen.py.

imggen.py routes any --model starting with `gemini` or `nano-banana` here, so m7.py, leaders.py and
ui.py all work with `--model gemini-nano-banana-3`. Needs GEMINI_API_KEY.

  python tools/m7/lib/gemini.py models     # image models this key can use (id | display name)

What the live API does (probed 2026-12-09 against gemini-nano-banana-3, model version 3.0):
- One endpoint, `models/<id>:generateContent`, for both generation and edits: reference images go
  in as `inlineData` parts ahead of the prompt text. There is no mask parameter.
- `generationConfig.imageConfig.imageSize` takes `1K`, `2K`, `4K`, `8K` or a literal `WxH`, so the
  OpenAI-style `--size 1024x1024` is passed through unchanged. `aspectRatio` (1:1, 2:3, 3:2, 3:4,
  4:3, 4:5, 5:4, 9:16, 16:9, 21:9, 1:4, 4:1, 1:8, 8:1) is refused together with a `WxH` size, so it
  is sent only with the `1K`..`8K` sizes; `--size auto` sends neither.
- `imageConfig.background` is an enum: TRANSPARENT, OPAQUE or AUTO. TRANSPARENT returns a PNG with
  real alpha (a test sprite came back 88% alpha=0, 0.2% partial). Otherwise the image is a JPEG;
  this backend always writes PNG.
- One image per call: `candidateCount` > 1 is refused, so --n N makes N calls.
- No quality field (`--quality` is ignored). The model thinks before drawing; thought tokens are
  reported in usageMetadata.thoughtsTokenCount.
- Image output tokens per image: 1120 at 1K (and at 1024x1024), 1680 at 2K. Latency 7-13 s.
"""
import base64, io, json, os, sys, time
from pathlib import Path
import requests

API = "https://generativelanguage.googleapis.com/v1beta/models"
DEFAULT_MODEL = "gemini-nano-banana-3"

# $ per 1M tokens: (text_in, image_in, text_out incl. thinking, image_out).
# image_out is anchored to the owner's expected cost per image ($0.034 at 1K = 1120 tokens,
# $0.050 at 2K = 1680 tokens -> $30/M). The API reports token counts, not prices, so the input
# and thinking rates are deliberately pessimistic guesses: correct them from billing when known.
GEMINI_PRICE = {"gemini-nano-banana-3": (2.0, 2.0, 12.0, 30.0)}
DEFAULT_GEMINI_PRICE = (2.0, 2.0, 12.0, 30.0)
# Measured image output tokens per image by imageSize; 4K/8K not yet measured (guesses).
OUT_TOKENS = {"1K": 1120, "2K": 1680, "4K": 2520, "8K": 5040}
THOUGHT_TOKENS = 1000  # thinking per call seen: 575 (1K edit), 977 (2K gen)


def is_gemini(model):
    m = (model or "").lower()
    return m.startswith("gemini") or m.startswith("nano-banana")


def api_model(model):
    return model  # ids are passed through as `imggen.py models` lists them


def key():
    k = os.environ.get("GEMINI_API_KEY") or os.environ.get("GOOGLE_API_KEY")
    if not k:
        raise SystemExit("GEMINI_API_KEY is not set")
    return k


def size_tier(size):
    if not size or size == "auto":
        return "1K"
    if size.upper() in OUT_TOKENS:
        return size.upper()
    try:
        side = max(int(v) for v in size.lower().split("x"))
    except ValueError:
        return "1K"
    return "1K" if side <= 1024 else "2K" if side <= 2048 else "4K" if side <= 4096 else "8K"


def price(model):
    return GEMINI_PRICE.get(api_model(model), DEFAULT_GEMINI_PRICE)


def estimate(model, size, n, n_images):
    ti, ii, to, io_ = price(model)
    per = OUT_TOKENS[size_tier(size)] * io_ + THOUGHT_TOKENS * to + n_images * 1120 * ii + 200 * ti
    return n * per / 1e6


def cost(model, usage):
    """Dollars for an imggen-shaped usage dict (see `usage_of`)."""
    ti, ii, to, io_ = price(model)
    i, o = usage.get("input_tokens_details", {}), usage.get("output_tokens_details", {})
    return (i.get("text_tokens", 0) * ti + i.get("image_tokens", 0) * ii
            + o.get("text_tokens", 0) * to + o.get("image_tokens", 0) * io_) / 1e6


def usage_of(meta):
    """usageMetadata -> imggen's OpenAI-shaped usage (thinking counts as text output)."""
    def by(details):
        out = {}
        for d in details or []:
            k = "image_tokens" if d.get("modality") == "IMAGE" else "text_tokens"
            out[k] = out.get(k, 0) + d.get("tokenCount", 0)
        return out
    i = by(meta.get("promptTokensDetails"))
    o = by(meta.get("candidatesTokensDetails"))
    o["text_tokens"] = o.get("text_tokens", 0) + meta.get("thoughtsTokenCount", 0)
    return {"input_tokens": meta.get("promptTokenCount", 0), "input_tokens_details": i,
            "output_tokens": meta.get("candidatesTokenCount", 0) + meta.get("thoughtsTokenCount", 0),
            "output_tokens_details": o}


def add_usage(a, b):
    if not a:
        return b
    out = {"input_tokens": a["input_tokens"] + b["input_tokens"], "output_tokens": a["output_tokens"] + b["output_tokens"]}
    for k in ("input_tokens_details", "output_tokens_details"):
        out[k] = {t: a[k].get(t, 0) + b[k].get(t, 0) for t in set(a[k]) | set(b[k])}
    return out


def to_png(data):
    """PNG bytes plus whether the image carries real alpha (None if Pillow is missing)."""
    try:
        from PIL import Image
    except ImportError:
        return data, None
    im = Image.open(io.BytesIO(data))
    alpha = im.mode in ("RGBA", "LA") and im.getchannel("A").getextrema()[0] < 255
    if im.format == "PNG":
        return data, alpha
    buf = io.BytesIO()
    im.save(buf, "PNG")
    return buf.getvalue(), alpha


MIME = {".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp"}


def body_for(prompt, images, image_config):
    parts = [{"inlineData": {"mimeType": MIME.get(Path(p).suffix.lower(), "image/png"),
                             "data": base64.b64encode(Path(p).read_bytes()).decode()}} for p in images]
    parts.append({"text": prompt})
    return {"contents": [{"role": "user", "parts": parts}],
            "generationConfig": {"responseModalities": ["IMAGE"], "imageConfig": image_config}}


def one(model, body, timeout=420):
    """One generateContent call with retries. Returns (json, error, latency, rl_wait, dropped)."""
    url = f"{API}/{api_model(model)}:generateContent"
    headers = {"x-goog-api-key": key()}
    ic = body["generationConfig"]["imageConfig"]
    attempts, rl_wait, dropped = 0, 0.0, []
    while True:
        attempts += 1
        t0 = time.time()
        try:
            r = requests.post(url, headers=headers, json=body, timeout=timeout)
        except requests.RequestException as e:
            if attempts < 4:
                time.sleep(5 * attempts); rl_wait += 5 * attempts; continue
            return None, {"error": f"network: {e}"}, time.time() - t0, rl_wait, dropped
        latency = time.time() - t0
        if r.status_code == 200:
            return r.json(), None, latency, rl_wait, dropped
        txt = r.text[:600]
        if r.status_code in (429, 500, 502, 503, 504) and attempts < 6:
            wait = min(60, 4 * 2 ** (attempts - 1))
            time.sleep(wait); rl_wait += wait; continue
        if r.status_code == 400 and attempts < 6:
            # Drop an optional imageConfig field the model refuses (but never the size).
            low = txt.lower()
            names = {"aspectRatio": "aspect_ratio", "background": "background"}
            hit = next((k for k, s in names.items() if k in ic and (s in low or k.lower() in low)), None)
            if hit:
                dropped.append(hit); ic.pop(hit); continue
        return None, {"status": r.status_code, "error": txt}, latency, rl_wait, dropped


def call(kind, model, prompt, size, quality, background, n, images, mask, input_fidelity, extra, stream=0):
    """Same signature and return shape as imggen.call: (res, err, latency, rl_wait, dropped), where
    res = {"data": [{"b64_json": png}], "usage": ..., "meta": ...}."""
    ignored = [k for k, v in (("quality", quality), ("mask", mask), ("input_fidelity", input_fidelity),
                              ("stream", stream)) if v]
    ic = {}
    if size and size != "auto":
        tier = size.upper()
        if tier in OUT_TOKENS:
            ic["imageSize"] = tier
            if (extra or {}).get("aspect_ratio"):
                ic["aspectRatio"] = extra["aspect_ratio"]
        else:
            ic["imageSize"] = size.lower()
    if background:
        ic["background"] = background.upper()
    data, usage, metas, latency, rl_total, dropped = [], None, [], 0.0, 0.0, []
    err = None
    for _ in range(max(1, n)):
        body = body_for(prompt, images, dict(ic))
        res, err, lat, rl, drop = one(model, body)
        latency += lat; rl_total += rl; dropped += [d for d in drop if d not in dropped]
        if err:
            break
        cands = res.get("candidates") or []
        meta = {"model_version": res.get("modelVersion"), "response_id": res.get("responseId"),
                "finish_reason": cands[0].get("finishReason") if cands else None,
                "block_reason": (res.get("promptFeedback") or {}).get("blockReason")}
        usage = add_usage(usage, usage_of(res.get("usageMetadata") or {}))
        img = next((p["inlineData"] for c in cands for p in (c.get("content") or {}).get("parts", [])
                    if "inlineData" in p and not p.get("thought")), None)
        if not img:
            text = " ".join(p.get("text", "") for c in cands for p in (c.get("content") or {}).get("parts", []))
            err = {"error": "no image in response", "meta": meta, "text": text[:300]}
            break
        png, alpha = to_png(base64.b64decode(img["data"]))
        meta.update({"mime": img.get("mimeType"), "has_alpha": alpha})
        if ic.get("background") == "TRANSPARENT":
            meta["no_alpha"] = alpha is False
        metas.append(meta)
        data.append({"b64_json": base64.b64encode(png).decode()})
    if not data:
        return None, err, latency, rl_total, dropped + ignored
    res = {"data": data, "usage": usage, "meta": metas[0] if len(metas) == 1 else metas}
    if err:  # some of the n images came back: keep them, report the failure in meta
        res["meta"] = {"images": metas, "partial_error": err}
    return res, None, latency, rl_total, dropped + ignored


def models():
    r = requests.get(f"{API}?pageSize=1000", headers={"x-goog-api-key": key()}, timeout=60)
    r.raise_for_status()
    rows = [(m["name"].split("/", 1)[1], m.get("displayName", "")) for m in r.json().get("models", [])
            if "image" in m["name"] or "banana" in m["name"]]
    for name, disp in rows:
        print(f"{name} | {disp}" + ("   <- default" if name == DEFAULT_MODEL else ""))
    if DEFAULT_MODEL not in [n for n, _ in rows]:
        print(f"warning: default model {DEFAULT_MODEL} is not offered to this key", file=sys.stderr)


if __name__ == "__main__":
    if sys.argv[1:] == ["models"]:
        models()
    else:
        raise SystemExit(__doc__)
