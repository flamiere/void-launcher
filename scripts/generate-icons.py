#!/usr/bin/env python3
"""Generate release squircle icons for Void Launcher (Tauri + Windows Installer).

Uses Pillow (PIL) when available and falls back to ImageMagick (`magick`) +
pure-Python PNG/alpha processing for offline environments without Pillow.
"""

from __future__ import annotations

import argparse
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

MASTER_SIZE = 1024
RADIUS_RATIO = 0.22
SQUIRCLE_EXP = 2.4
SSAA_SAMPLES = 8

TAURI_PNG_SIZES = {
    "icon.png": 1024,
    "512x512.png": 512,
    "256x256.png": 256,
    "128x128@2x.png": 256,
    "128x128.png": 128,
    "32x32.png": 32,
}

INSTALLER_PNG_SIZES = {
    "icon.png": 512,
    "256x256.png": 256,
    "128x128.png": 128,
    "32x32.png": 32,
}

ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]


def build_squircle_alpha_mask(size: int = MASTER_SIZE) -> bytearray:
    """Compute a smooth anti-aliased squircle alpha mask (radius ~22%, p=2.4)."""
    half = size / 2.0
    radius = size * RADIUS_RATIO
    inner = half - radius
    p = SQUIRCLE_EXP
    inv_p = 1.0 / p
    ss = SSAA_SAMPLES
    ss_inv = 1.0 / ss
    ss_total = float(ss * ss)

    mask = bytearray(size * size)
    for y in range(size):
        cy = abs((y + 0.5) - half)
        dy_center = cy - inner
        row_offset = y * size
        if dy_center <= -1.5:
            # Entire scanline is well inside the vertical flat span, check x only
            for x in range(size):
                cx = abs((x + 0.5) - half)
                dist = cx - half
                if dist <= -1.5:
                    mask[row_offset + x] = 255
                elif dist >= 1.5:
                    mask[row_offset + x] = 0
                else:
                    inside = 0
                    for sy in range(ss):
                        for sx in range(ss):
                            px = abs((x + (sx + 0.5) * ss_inv) - half)
                            if px <= half:
                                inside += 1
                    mask[row_offset + x] = int(round(255.0 * inside / ss_total))
            continue

        for x in range(size):
            cx = abs((x + 0.5) - half)
            dx = cx - inner
            dy = dy_center
            if dx <= 0.0 and dy <= 0.0:
                mask[row_offset + x] = 255
                continue

            ax = dx if dx > 0.0 else 0.0
            ay = dy if dy > 0.0 else 0.0
            dist = (ax**p + ay**p) ** inv_p - radius

            if dist <= -1.5:
                mask[row_offset + x] = 255
            elif dist >= 1.5:
                mask[row_offset + x] = 0
            else:
                inside = 0
                for sy in range(ss):
                    py = abs((y + (sy + 0.5) * ss_inv) - half)
                    sdy = py - inner
                    say = sdy if sdy > 0.0 else 0.0
                    say_p = say**p
                    for sx in range(ss):
                        px = abs((x + (sx + 0.5) * ss_inv) - half)
                        sdx = px - inner
                        sax = sdx if sdx > 0.0 else 0.0
                        if (sax**p + say_p) ** inv_p <= radius:
                            inside += 1
                mask[row_offset + x] = int(round(255.0 * inside / ss_total))
    return mask


def encode_rgba_png(width: int, height: int, rgba: bytes) -> bytes:
    """Encode raw RGBA bytes into a valid 8-bit RGBA PNG."""
    stride = width * 4
    raw_rows = bytearray()
    for y in range(height):
        raw_rows.append(0)  # Filter type 0 (None)
        start = y * stride
        raw_rows.extend(rgba[start : start + stride])

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw_rows), level=9)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", idat)
        + chunk(b"IEND", b"")
    )


def apply_mask_to_rgba(rgba: bytearray, mask: bytearray) -> None:
    """Multiply alpha channel with squircle mask and zero fully transparent RGB."""
    for idx, a in enumerate(mask):
        off = idx * 4
        if a == 0:
            rgba[off] = 0
            rgba[off + 1] = 0
            rgba[off + 2] = 0
            rgba[off + 3] = 0
        else:
            orig_a = rgba[off + 3]
            rgba[off + 3] = (orig_a * a + 127) // 255


def generate_with_pillow(
    input_path: Path, tauri_icons: Path, installer_icons: Path, installer_ui_logo: Path
) -> None:
    from PIL import Image

    src = Image.open(input_path).convert("RGBA")
    master = src.resize((MASTER_SIZE, MASTER_SIZE), Image.Resampling.LANCZOS)
    mask_bytes = build_squircle_alpha_mask(MASTER_SIZE)
    rgba = bytearray(master.tobytes())
    apply_mask_to_rgba(rgba, mask_bytes)
    master = Image.frombytes("RGBA", (MASTER_SIZE, MASTER_SIZE), bytes(rgba))

    for filename, sz in TAURI_PNG_SIZES.items():
        img = master if sz == MASTER_SIZE else master.resize((sz, sz), Image.Resampling.LANCZOS)
        img.save(tauri_icons / filename, format="PNG", optimize=True)

    ico_path = tauri_icons / "icon.ico"
    master.save(ico_path, format="ICO", sizes=[(s, s) for s in ICO_SIZES])

    shutil.copy2(ico_path, installer_icons / "icon.ico")
    for filename, sz in INSTALLER_PNG_SIZES.items():
        img = master.resize((sz, sz), Image.Resampling.LANCZOS)
        img.save(installer_icons / filename, format="PNG", optimize=True)

    master.resize((256, 256), Image.Resampling.LANCZOS).save(
        installer_ui_logo, format="PNG", optimize=True
    )


def generate_with_magick(
    input_path: Path, tauri_icons: Path, installer_icons: Path, installer_ui_logo: Path
) -> None:
    magick_bin = shutil.which("magick")
    if not magick_bin:
        raise RuntimeError(
            "Neither Pillow (PIL) nor ImageMagick (`magick`) is available."
        )

    proc = subprocess.run(
        [
            magick_bin,
            str(input_path),
            "-filter",
            "Lanczos",
            "-resize",
            f"{MASTER_SIZE}x{MASTER_SIZE}!",
            "-alpha",
            "on",
            "-depth",
            "8",
            "rgba:-",
        ],
        check=True,
        capture_output=True,
    )
    rgba = bytearray(proc.stdout)
    expected = MASTER_SIZE * MASTER_SIZE * 4
    if len(rgba) != expected:
        raise RuntimeError(f"Unexpected RGBA buffer size: {len(rgba)} != {expected}")

    mask = build_squircle_alpha_mask(MASTER_SIZE)
    apply_mask_to_rgba(rgba, mask)

    master_png = tauri_icons / "icon.png"
    master_png.write_bytes(encode_rgba_png(MASTER_SIZE, MASTER_SIZE, bytes(rgba)))

    def resize_png(src_png: Path, dst_png: Path, sz: int) -> None:
        if sz == MASTER_SIZE:
            shutil.copy2(src_png, dst_png)
            return
        subprocess.run(
            [
                magick_bin,
                str(src_png),
                "-filter",
                "Lanczos",
                "-resize",
                f"{sz}x{sz}!",
                f"PNG32:{dst_png}",
            ],
            check=True,
        )

    for filename, sz in TAURI_PNG_SIZES.items():
        if filename == "icon.png":
            continue
        resize_png(master_png, tauri_icons / filename, sz)

    with tempfile.TemporaryDirectory(prefix="void-ico-") as tmp_dir:
        tmp = Path(tmp_dir)
        layer_files: list[str] = []
        for sz in ICO_SIZES:
            layer_path = tmp / f"layer_{sz}.png"
            resize_png(master_png, layer_path, sz)
            layer_files.append(str(layer_path))
        ico_path = tauri_icons / "icon.ico"
        subprocess.run([magick_bin, *layer_files, str(ico_path)], check=True)

    shutil.copy2(tauri_icons / "icon.ico", installer_icons / "icon.ico")
    for filename, sz in INSTALLER_PNG_SIZES.items():
        resize_png(master_png, installer_icons / filename, sz)

    resize_png(master_png, installer_ui_logo, 256)


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description="Generate Void Launcher squircle icons.")
    parser.add_argument(
        "--input",
        type=Path,
        default=repo_root / "assets" / "master-icon.jpg",
        help="Path to master square artwork.",
    )
    args = parser.parse_args()

    input_path = args.input.resolve()
    if not input_path.is_file():
        print(f"Error: master icon not found at {input_path}", file=sys.stderr)
        return 1

    tauri_icons = repo_root / "src-tauri" / "icons"
    installer_icons = repo_root / "src-installer" / "icons"
    installer_ui_logo = repo_root / "src-installer" / "ui" / "assets" / "logo.png"

    tauri_icons.mkdir(parents=True, exist_ok=True)
    installer_icons.mkdir(parents=True, exist_ok=True)
    installer_ui_logo.parent.mkdir(parents=True, exist_ok=True)

    try:
        import PIL  # noqa: F401

        backend = "Pillow"
        generate_with_pillow(input_path, tauri_icons, installer_icons, installer_ui_logo)
    except ImportError:
        backend = "ImageMagick + pure-Python squircle"
        generate_with_magick(input_path, tauri_icons, installer_icons, installer_ui_logo)

    print(f"Icons generated successfully via {backend}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
