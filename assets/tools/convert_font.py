#!/usr/bin/env python3
"""
Filename: convert_font.py
Purpose: Converts the font8x8 Basic C header into a statically embedded
         Rust bitmap font containing printable ASCII characters.
"""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "assets/fonts/font8x8_basic.h"
OUTPUT = ROOT / "kernel/src/graphics/text/font_data.rs"

source = SOURCE.read_text()
entries = re.findall(r"\{([^{}]*)\}", source)
glyphs = []

for entry in entries:
    values = re.findall(r"0x[0-9a-fA-F]+", entry)
    if len(values) == 8:
        glyphs.append([int(value, 16) for value in values])

if len(glyphs) < 127:
    raise SystemExit(f"Expected at least 127 glyphs, found {len(glyphs)}")

glyphs = glyphs[32:127]

if len(glyphs) != 95:
    raise SystemExit(f"Expected 95 printable ASCII glyphs, found {len(glyphs)}")

lines = [
    "/*",
    " * Filename: font_data.rs",
    " * Purpose: Contains the embedded 8x8 printable ASCII bitmap font.",
    " * Source: dhepper/font8x8, public-domain font data.",
    " */",
    "",
    "pub static GLYPHS: [[u8; 8]; 95] = [",
]

for code, glyph in enumerate(glyphs, start=32):
    values = ", ".join(f"0x{value:02X}" for value in glyph)
    character = chr(code)
    label = repr(character).replace("'", "\\'")
    lines.append(f"    [{values}], // ASCII {code}: {label}")

lines.append("];")
OUTPUT.write_text("\n".join(lines) + "\n")

print(f"Generated {OUTPUT}")
print(f"Embedded {len(glyphs)} glyphs ({len(glyphs) * 8} bytes).")
print("ASCII range: 32–126")