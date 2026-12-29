"""Download 6 official Rockstar Games HD GTA VI wallpapers and generate Vice-plum blurred menu backdrops."""
from __future__ import annotations

import io
from pathlib import Path
import sys
import urllib.request

from PIL import Image, ImageEnhance, ImageFilter

BASE = "https://www.rockstargames.com/VI/_next/static/media/"
SOURCES = [
    ("wall_01", "desktop.00.5pzu2sm-z4.jpg"),
    ("wall_02", "desktop.0iky3x6.hl8fo.jpg"),
    ("wall_03", "an-extended-look.0ijbsha5fo1te.jpg"),
    ("wall_04", "launch-trailer.0.fbrrtu5j-9_.jpg"),
    ("wall_05", "poster_full.0az_iud2g3y4j.jpg"),
    ("wall_06", "Vintage_Vice_City_Pack_Bg.0sr9f_qpgzybu.jpg"),
]
TARGET_W, TARGET_H = 1920, 1080


def center_crop_16_9(img: Image.Image) -> Image.Image:
    img = img.convert("RGB")
    w, h = img.size
    target_ratio = TARGET_W / TARGET_H
    ratio = w / h
    if ratio > target_ratio:
        new_w = int(round(h * target_ratio))
        left = (w - new_w) // 2
        img = img.crop((left, 0, left + new_w, h))
    elif ratio < target_ratio:
        new_h = int(round(w / target_ratio))
        top = (h - new_h) // 2
        img = img.crop((0, top, w, top + new_h))
    return img.resize((TARGET_W, TARGET_H), Image.Resampling.LANCZOS)


def make_vice_plum_gradient(w: int, h: int) -> Image.Image:
    """Smooth diagonal gradient from deep Vice plum (bottom-left) to luminous magenta (top-right)."""
    # Build tiny 64x36 gradient and upscale smoothly with bicubic (super fast, zero banding)
    gw, gh = 64, 36
    grad = Image.new("RGB", (gw, gh))
    px = grad.load()
    # Bottom-left: #381847 (56, 24, 71) -> Mid: #6C2F70 (108, 47, 112) -> Top-right: #9E4998 (158, 73, 152)
    c0 = (52, 22, 68)
    c1 = (112, 48, 114)
    c2 = (164, 76, 154)
    for y in range(gh):
        ny = 1.0 - (y / (gh - 1))  # 0 bottom, 1 top
        for x in range(gw):
            nx = x / (gw - 1)  # 0 left, 1 right
            t = 0.55 * nx + 0.45 * ny
            if t < 0.5:
                u = t * 2.0
                r = int(c0[0] + (c1[0] - c0[0]) * u)
                g = int(c0[1] + (c1[1] - c0[1]) * u)
                b = int(c0[2] + (c1[2] - c0[2]) * u)
            else:
                u = (t - 0.5) * 2.0
                r = int(c1[0] + (c2[0] - c1[0]) * u)
                g = int(c1[1] + (c2[1] - c1[1]) * u)
                b = int(c1[2] + (c2[2] - c1[2]) * u)
            px[x, y] = (r, g, b)
    return grad.resize((w, h), Image.Resampling.BICUBIC)


def make_blur_backdrop(sharp: Image.Image, grad: Image.Image) -> Image.Image:
    blurred = sharp.filter(ImageFilter.GaussianBlur(radius=34))
    blurred = ImageEnhance.Brightness(blurred).enhance(0.82)
    blurred = ImageEnhance.Color(blurred).enhance(1.18)
    # Blend frosted Vice plum-magenta atmospheric tint over the blurred artwork (~62%)
    blended = Image.blend(blurred, grad, alpha=0.62)
    # 960x540 looks identical when heavily Gaussian-blurred and is 4x faster to decode/upload
    return blended.resize((960, 540), Image.Resampling.LANCZOS)


def make_play_blur_overlay(sharp: Image.Image) -> Image.Image:
    """960x540 RGBA blurred-black bottom gradient overlay for the PLAY front screen."""
    w, h = 960, 540
    small = sharp.convert("RGB").resize((w, h), Image.Resampling.LANCZOS)
    blurred = small.filter(ImageFilter.GaussianBlur(radius=18))
    dark_blur = ImageEnhance.Brightness(blurred).enhance(0.28)
    black = Image.new("RGB", (w, h), (5, 5, 8))
    rgb = Image.blend(dark_blur, black, alpha=0.76)

    mask_col = Image.new("L", (1, h))
    for y in range(h):
        ny = y / (h - 1)
        if ny <= 0.50:
            a = 0
        elif ny < 0.88:
            t = (ny - 0.50) / 0.38
            s = t * t * (3.0 - 2.0 * t)
            a = int(round((s ** 1.35) * 246))
        else:
            t = (ny - 0.88) / 0.12
            s = t * t * (3.0 - 2.0 * t)
            a = int(round(246 + s * 6))
        mask_col.putpixel((0, y), a)
    mask = mask_col.resize((w, h), Image.Resampling.NEAREST)
    rgba = rgb.convert("RGBA")
    rgba.putalpha(mask)
    return rgba


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    out_dir = root / "Data" / "wallpapers"
    out_dir.mkdir(parents=True, exist_ok=True)
    grad = make_vice_plum_gradient(TARGET_W, TARGET_H)

    ok = 0
    for name, filename in SOURCES:
        url = BASE + filename
        print(f"Fetching {name}: {filename} ...")
        req = urllib.request.Request(
            url,
            headers={
                "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36"
            },
        )
        raw = urllib.request.urlopen(req, timeout=30).read()
        src_img = Image.open(io.BytesIO(raw))
        sharp = center_crop_16_9(src_img)
        sharp_path = out_dir / f"{name}.jpg"
        sharp.save(sharp_path, format="JPEG", quality=92, optimize=True)

        blur = make_blur_backdrop(sharp, grad)
        blur_path = out_dir / f"{name}_blur.jpg"
        blur.save(blur_path, format="JPEG", quality=88, progressive=False)

        play_blur = make_play_blur_overlay(sharp)
        play_blur_path = out_dir / f"{name}_play_blur.png"
        play_blur.save(play_blur_path, format="PNG", optimize=True)
        print(
            f"  OK {sharp_path.name} ({sharp_path.stat().st_size // 1024} KB) | "
            f"{blur_path.name} ({blur_path.stat().st_size // 1024} KB) | "
            f"{play_blur_path.name} ({play_blur_path.stat().st_size // 1024} KB)"
        )
        ok += 1

    print(f"Generated {ok}/6 sharp + {ok}/6 Vice-plum blurred 1920x1080 wallpapers in {out_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
