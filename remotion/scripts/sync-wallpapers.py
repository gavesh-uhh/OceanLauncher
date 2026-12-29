"""Copy generated wallpapers from ../Data/wallpapers into public/wallpapers for Remotion."""
from __future__ import annotations

from pathlib import Path
import shutil


def main() -> int:
    remotion_root = Path(__file__).resolve().parent.parent
    src_dir = remotion_root.parent / "Data" / "wallpapers"
    dst_dir = remotion_root / "public" / "wallpapers"
    dst_dir.mkdir(parents=True, exist_ok=True)

    copied = 0
    for path in sorted(src_dir.iterdir()):
        if path.is_file() and path.suffix.lower() in {".jpg", ".jpeg", ".png"}:
            shutil.copy2(path, dst_dir / path.name)
            copied += 1

    if copied == 0:
        print(f"No wallpapers found in {src_dir}. Run `python scripts/fetch-wallpapers.py` from repo root first.")
        return 1

    print(f"Copied {copied} wallpaper files into {dst_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
