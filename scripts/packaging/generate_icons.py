#!/usr/bin/env python3
"""
Zero-dependency LocalSound icon rasterizer and platform asset generator.

Generates deterministic icons from the exact analytical Signed Distance Field
matching app/assets/icon/localsound_*.svg across:
  - Master 1024x1024 PNGs (full, adaptive foreground, monochrome)
  - Android mipmap-* legacy PNGs, drawable-* adaptive foreground/monochrome PNGs,
    mipmap-anydpi-v26/ic_launcher.xml, values/ic_launcher_background.xml, and
    drawable/ic_stat_localsound.xml
  - Windows multi-resolution app_icon.ico (16, 24, 32, 48, 64, 128, 256 px)
  - iOS opaque 3-channel RGB PNGs matching AppIcon.appiconset/Contents.json
  - macOS RGBA PNGs matching AppIcon.appiconset/Contents.json
"""

from __future__ import annotations

import json
import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP_DIR = ROOT / "app"
ICON_DIR = APP_DIR / "assets" / "icon"
ANDROID_RES = APP_DIR / "android" / "app" / "src" / "main" / "res"
WINDOWS_ICO = APP_DIR / "windows" / "runner" / "resources" / "app_icon.ico"
IOS_ICONSET = APP_DIR / "ios" / "Runner" / "Assets.xcassets" / "AppIcon.appiconset"
MACOS_ICONSET = APP_DIR / "macos" / "Runner" / "Assets.xcassets" / "AppIcon.appiconset"

# Palette
BG_RGB = (0x0F, 0x17, 0x2A)       # #0F172A midnight slate
GRAD_BOTTOM = (0x14, 0xB8, 0xA6)  # #14B8A6 electric teal
GRAD_TOP = (0x38, 0xBD, 0xF8)     # #38BDF8 luminous cyan
WHITE_RGB = (0xFF, 0xFF, 0xFF)

# Canonical geometry in 1024x1024 normalized coordinates
CX = 512.0
CY = 612.0
DOT_R = 46.0
RING1_R = 104.0
RING1_HALF_W = 16.0
RING2_R = 172.0
RING2_HALF_W = 17.0
ARC_RADII = (242.0, 308.0, 374.0)
ARC_HALF_W = 17.0
ARC_HALF_ANGLE = math.radians(46.0)
ARC_SIN = math.sin(ARC_HALF_ANGLE)
ARC_COS = math.cos(ARC_HALF_ANGLE)
GRAD_Y_BOTTOM = 801.0
GRAD_Y_TOP = 221.0


def emblem_sdf(x: float, y: float, min_half_w: float = 0.0) -> float:
    """Exact SDF (negative = inside emblem) in 1024x1024 coordinates."""
    dx = x - CX
    dy = y - CY
    dist_c = math.hypot(dx, dy)

    # Inner speaker dust cap + two concentric rings
    d = dist_c - max(DOT_R, min_half_w * 2.2)
    d = min(d, abs(dist_c - RING1_R) - max(RING1_HALF_W, min_half_w))
    d = min(d, abs(dist_c - RING2_R) - max(RING2_HALF_W, min_half_w))

    # Three symmetrical upward Wi-Fi sound arcs (round-capped)
    ax = abs(dx)
    ay = CY - y  # +Y points upward
    angle = math.atan2(ax, ay)
    arc_hw = max(ARC_HALF_W, min_half_w)

    if angle <= ARC_HALF_ANGLE:
        for radius in ARC_RADII:
            d = min(d, abs(dist_c - radius) - arc_hw)
    else:
        for radius in ARC_RADII:
            ex = radius * ARC_SIN
            ey = radius * ARC_COS
            d = min(d, math.hypot(ax - ex, ay - ey) - arc_hw)

    return d


def gradient_color(y: float) -> tuple[float, float, float]:
    t = (GRAD_Y_BOTTOM - y) / (GRAD_Y_BOTTOM - GRAD_Y_TOP)
    if t < 0.0:
        t = 0.0
    elif t > 1.0:
        t = 1.0
    return (
        GRAD_BOTTOM[0] + (GRAD_TOP[0] - GRAD_BOTTOM[0]) * t,
        GRAD_BOTTOM[1] + (GRAD_TOP[1] - GRAD_BOTTOM[1]) * t,
        GRAD_BOTTOM[2] + (GRAD_TOP[2] - GRAD_BOTTOM[2]) * t,
    )


def render_rgba(size: int, *, transparent_bg: bool = False, monochrome: bool = False, scale: float = 1.0) -> bytes:
    """Render size x size RGBA pixel buffer (top-to-bottom) using 4x4 SSAA near edges."""
    inv_scale = 1.0 / scale
    norm_per_px = (1024.0 / size) * inv_scale
    edge_band = norm_per_px * 0.90
    min_half_w = norm_per_px * 0.42 if size <= 48 else 0.0

    # Bounding box in normalized coords around emblem
    min_norm_x = 220.0
    max_norm_x = 804.0
    min_norm_y = 200.0
    max_norm_y = 825.0

    sub_offsets = (-0.375, -0.125, 0.125, 0.375)
    aa_scale = 0.55 * norm_per_px
    aa_scale = max(aa_scale, 0.5)

    out = bytearray(size * size * 4)
    bg_r, bg_g, bg_b = BG_RGB

    for py in range(size):
        ny_center = ((py + 0.5) / size * 1024.0 - 512.0) * inv_scale + 512.0
        row_offset = py * size * 4

        if ny_center < min_norm_y or ny_center > max_norm_y:
            if not transparent_bg:
                for px in range(size):
                    idx = row_offset + px * 4
                    out[idx] = bg_r
                    out[idx + 1] = bg_g
                    out[idx + 2] = bg_b
                    out[idx + 3] = 255
            continue

        gr, gg, gb = WHITE_RGB if monochrome else gradient_color(ny_center)

        for px in range(size):
            nx_center = ((px + 0.5) / size * 1024.0 - 512.0) * inv_scale + 512.0
            idx = row_offset + px * 4

            if nx_center < min_norm_x or nx_center > max_norm_x:
                if not transparent_bg:
                    out[idx] = bg_r
                    out[idx + 1] = bg_g
                    out[idx + 2] = bg_b
                    out[idx + 3] = 255
                continue

            d_center = emblem_sdf(nx_center, ny_center, min_half_w)
            if d_center > edge_band:
                if not transparent_bg:
                    out[idx] = bg_r
                    out[idx + 1] = bg_g
                    out[idx + 2] = bg_b
                    out[idx + 3] = 255
                continue
            elif d_center < -edge_band:
                coverage = 1.0
            else:
                acc = 0.0
                for sy in sub_offsets:
                    sy_norm = ((py + 0.5 + sy) / size * 1024.0 - 512.0) * inv_scale + 512.0
                    for sx in sub_offsets:
                        sx_norm = ((px + 0.5 + sx) / size * 1024.0 - 512.0) * inv_scale + 512.0
                        sd = emblem_sdf(sx_norm, sy_norm, min_half_w)
                        # Soft step over ~0.8 subpixel width
                        cov = 0.5 - sd / aa_scale
                        if cov < 0.0:
                            cov = 0.0
                        elif cov > 1.0:
                            cov = 1.0
                        acc += cov
                coverage = acc / 16.0

            if transparent_bg:
                out[idx] = int(round(gr))
                out[idx + 1] = int(round(gg))
                out[idx + 2] = int(round(gb))
                out[idx + 3] = int(round(coverage * 255.0))
            else:
                inv = 1.0 - coverage
                out[idx] = int(round(bg_r * inv + gr * coverage))
                out[idx + 1] = int(round(bg_g * inv + gg * coverage))
                out[idx + 2] = int(round(bg_b * inv + gb * coverage))
                out[idx + 3] = 255

    return bytes(out)


def _png_chunk(tag: bytes, payload: bytes) -> bytes:
    return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)


def encode_png(rgba: bytes, size: int, *, opaque_rgb: bool = False) -> bytes:
    """Encode RGBA buffer to PNG (RGBA color_type=6 or opaque RGB color_type=2)."""
    color_type = 2 if opaque_rgb else 6
    ihdr = struct.pack(">IIBBBBB", size, size, 8, color_type, 0, 0, 0)

    raw = bytearray()
    if opaque_rgb:
        stride = size * 4
        for y in range(size):
            raw.append(0)  # filter type 0
            row_start = y * stride
            for x in range(size):
                p = row_start + x * 4
                raw.extend((rgba[p], rgba[p + 1], rgba[p + 2]))
    else:
        stride = size * 4
        for y in range(size):
            raw.append(0)
            row_start = y * stride
            raw.extend(rgba[row_start : row_start + stride])

    idat = zlib.compress(bytes(raw), level=9)
    return b"\x89PNG\r\n\x1a\n" + _png_chunk(b"IHDR", ihdr) + _png_chunk(b"IDAT", idat) + _png_chunk(b"IEND", b"")


def write_png(path: Path, rgba: bytes, size: int, *, opaque_rgb: bool = False) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(encode_png(rgba, size, opaque_rgb=opaque_rgb))


def _encode_ico_dib_bmp(rgba: bytes, size: int) -> bytes:
    """Encode 32-bit BGRA BMP DIB + AND mask for classic .ico frames (16..128 px)."""
    header = struct.pack(
        "<IIIHHIIIIII",
        40,              # biSize
        size,            # biWidth
        size * 2,        # biHeight (XOR + AND)
        1,               # biPlanes
        32,              # biBitCount
        0,               # biCompression (BI_RGB)
        size * size * 4, # biSizeImage
        0, 0, 0, 0,
    )
    xor_mask = bytearray(size * size * 4)
    for y in range(size):
        src_y = size - 1 - y  # bottom-up
        src_row = src_y * size * 4
        dst_row = y * size * 4
        for x in range(size):
            s = src_row + x * 4
            d = dst_row + x * 4
            xor_mask[d] = rgba[s + 2]      # B
            xor_mask[d + 1] = rgba[s + 1]  # G
            xor_mask[d + 2] = rgba[s]      # R
            xor_mask[d + 3] = rgba[s + 3]  # A

    and_stride = ((size + 31) // 32) * 4
    and_mask = b"\x00" * (and_stride * size)
    return header + bytes(xor_mask) + and_mask


def write_ico(path: Path, frames: list[tuple[int, bytes]]) -> None:
    """Write multi-resolution Windows .ico (DIB for <= 128 px, PNG for 256 px)."""
    count = len(frames)
    entries = bytearray()
    payloads = bytearray()
    offset = 6 + count * 16

    for size, rgba in frames:
        if size >= 256:
            blob = encode_png(rgba, size, opaque_rgb=False)
        else:
            blob = _encode_ico_dib_bmp(rgba, size)
        width_byte = 0 if size >= 256 else size
        height_byte = 0 if size >= 256 else size
        entries.extend(
            struct.pack(
                "<BBBBHHII",
                width_byte,
                height_byte,
                0,   # bColorCount
                0,   # bReserved
                1,   # wPlanes
                32,  # wBitCount
                len(blob),
                offset,
            )
        )
        payloads.extend(blob)
        offset += len(blob)

    header = struct.pack("<HHH", 0, 1, count)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(header + bytes(entries) + bytes(payloads))


def write_android_xml() -> None:
    bg_xml = ANDROID_RES / "values" / "ic_launcher_background.xml"
    bg_xml.parent.mkdir(parents=True, exist_ok=True)
    bg_xml.write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<resources>\n'
        '    <color name="ic_launcher_background">#0F172A</color>\n'
        '</resources>\n',
        encoding="utf-8",
    )

    adaptive_xml = ANDROID_RES / "mipmap-anydpi-v26" / "ic_launcher.xml"
    adaptive_xml.parent.mkdir(parents=True, exist_ok=True)
    adaptive_xml.write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@color/ic_launcher_background"/>\n'
        '    <foreground android:drawable="@drawable/ic_launcher_foreground"/>\n'
        '    <monochrome android:drawable="@drawable/ic_launcher_monochrome"/>\n'
        '</adaptive-icon>\n',
        encoding="utf-8",
    )

    # 24dp crisp vector small notification icon translated to crop tightly around emblem
    stat_xml = ANDROID_RES / "drawable" / "ic_stat_localsound.xml"
    stat_xml.parent.mkdir(parents=True, exist_ok=True)
    stat_xml.write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        '    android:width="24dp"\n'
        '    android:height="24dp"\n'
        '    android:viewportWidth="640"\n'
        '    android:viewportHeight="640">\n'
        '    <group\n'
        '        android:translateX="-192"\n'
        '        android:translateY="-192">\n'
        '        <path\n'
        '            android:fillColor="#FFFFFFFF"\n'
        '            android:pathData="M512,566 a46,46 0 1,0 0,92 a46,46 0 1,0 0,-92 Z"/>\n'
        '        <path\n'
        '            android:strokeColor="#FFFFFFFF"\n'
        '            android:strokeWidth="36"\n'
        '            android:pathData="M512,508 a104,104 0 1,0 0,208 a104,104 0 1,0 0,-208 Z"/>\n'
        '        <path\n'
        '            android:strokeColor="#FFFFFFFF"\n'
        '            android:strokeWidth="38"\n'
        '            android:pathData="M512,440 a172,172 0 1,0 0,344 a172,172 0 1,0 0,-344 Z"/>\n'
        '        <path\n'
        '            android:strokeColor="#FFFFFFFF"\n'
        '            android:strokeWidth="38"\n'
        '            android:strokeLineCap="round"\n'
        '            android:pathData="M337.92,443.89 A242,242 0 0,1 686.08,443.89"/>\n'
        '        <path\n'
        '            android:strokeColor="#FFFFFFFF"\n'
        '            android:strokeWidth="38"\n'
        '            android:strokeLineCap="round"\n'
        '            android:pathData="M290.44,398.05 A308,308 0 0,1 733.56,398.05"/>\n'
        '        <path\n'
        '            android:strokeColor="#FFFFFFFF"\n'
        '            android:strokeWidth="38"\n'
        '            android:strokeLineCap="round"\n'
        '            android:pathData="M242.97,352.20 A374,374 0 0,1 781.03,352.20"/>\n'
        '    </group>\n'
        '</vector>\n',
        encoding="utf-8",
    )


def main() -> None:
    print("Rendering 1024x1024 master PNGs...")
    master_full = render_rgba(1024, transparent_bg=False)
    master_fg = render_rgba(1024, transparent_bg=True)
    master_mono = render_rgba(1024, transparent_bg=True, monochrome=True)

    write_png(ICON_DIR / "localsound_icon.png", master_full, 1024, opaque_rgb=False)
    write_png(ICON_DIR / "localsound_foreground.png", master_fg, 1024, opaque_rgb=False)
    write_png(ICON_DIR / "localsound_monochrome.png", master_mono, 1024, opaque_rgb=False)

    cache: dict[tuple[int, bool, bool, float], bytes] = {
        (1024, False, False, 1.0): master_full,
        (1024, True, False, 1.0): master_fg,
        (1024, True, True, 1.0): master_mono,
    }

    def get_buf(size: int, *, transparent_bg: bool = False, monochrome: bool = False, scale: float = 1.0) -> bytes:
        key = (size, transparent_bg, monochrome, scale)
        if key not in cache:
            cache[key] = render_rgba(size, transparent_bg=transparent_bg, monochrome=monochrome, scale=scale)
        return cache[key]

    print("Generating Android mipmaps, adaptive layers, and notification icon...")
    android_mipmaps = {
        "mdpi": 48,
        "hdpi": 72,
        "xhdpi": 96,
        "xxhdpi": 144,
        "xxxhdpi": 192,
    }
    for density, px in android_mipmaps.items():
        write_png(ANDROID_RES / f"mipmap-{density}" / "ic_launcher.png", get_buf(px), px)

    android_adaptive = {
        "mdpi": 108,
        "hdpi": 162,
        "xhdpi": 216,
        "xxhdpi": 324,
        "xxxhdpi": 432,
    }
    for density, px in android_adaptive.items():
        # Slight 0.90 scale ensures every arc clears Android's 66dp (61.1%) adaptive safe circle
        write_png(
            ANDROID_RES / f"drawable-{density}" / "ic_launcher_foreground.png",
            get_buf(px, transparent_bg=True, scale=0.90),
            px,
        )
        write_png(
            ANDROID_RES / f"drawable-{density}" / "ic_launcher_monochrome.png",
            get_buf(px, transparent_bg=True, monochrome=True, scale=0.90),
            px,
        )

    write_android_xml()

    print("Generating Windows multi-resolution app_icon.ico...")
    win_sizes = [16, 24, 32, 48, 64, 128, 256]
    win_frames = [(s, get_buf(s)) for s in win_sizes]
    write_ico(WINDOWS_ICO, win_frames)

    print("Generating iOS opaque RGB icons from Contents.json...")
    ios_contents = json.loads((IOS_ICONSET / "Contents.json").read_text(encoding="utf-8"))
    for item in ios_contents["images"]:
        filename = item["filename"]
        base_size = float(item["size"].split("x")[0])
        factor = int(item["scale"].replace("x", ""))
        px = int(round(base_size * factor))
        write_png(IOS_ICONSET / filename, get_buf(px), px, opaque_rgb=True)

    print("Generating macOS RGBA icons from Contents.json...")
    macos_contents = json.loads((MACOS_ICONSET / "Contents.json").read_text(encoding="utf-8"))
    for item in macos_contents["images"]:
        filename = item["filename"]
        base_size = int(item["size"].split("x")[0])
        factor = int(item["scale"].replace("x", ""))
        px = base_size * factor
        write_png(MACOS_ICONSET / filename, get_buf(px), px, opaque_rgb=False)

    print("Icon generation complete.")


if __name__ == "__main__":
    main()
