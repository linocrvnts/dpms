"""
Generate a base64 PNG signature placeholder with "FOR RE-SIGN" text.

Matches the signature pad dimensions: 400x160 (aspect-ratio 2.5/1).

Usage:
    python generate_resign_signature.py

Prints the data URI to stdout. Copy-paste into your ingest script.
Requires: Pillow (pip install Pillow)
"""

import base64
import io

from PIL import Image, ImageDraw, ImageFont

# Signature pad CSS dimensions (width:400px, aspect-ratio:2.5/1)
CSS_WIDTH = 400
CSS_HEIGHT = 160

# Render at 3x for crisp display on high-DPI (Retina) screens
SCALE = 3
WIDTH = CSS_WIDTH * SCALE
HEIGHT = CSS_HEIGHT * SCALE


def main():
    img = Image.new("RGBA", (WIDTH, HEIGHT), (255, 255, 255, 0))
    draw = ImageDraw.Draw(img)

    try:
        font = ImageFont.truetype("/System/Library/Fonts/Helvetica.ttc", 28 * SCALE)
    except OSError:
        font = ImageFont.load_default()

    text = "FOR RE-SIGN"
    bbox = draw.textbbox((0, 0), text, font=font)
    text_w = bbox[2] - bbox[0]
    text_h = bbox[3] - bbox[1]

    # Center the text in the canvas
    x = (WIDTH - text_w) // 2
    y = (HEIGHT - text_h) // 2

    # Tabler ghost text color: rgba(98, 105, 118, 0.24)
    draw.text((x, y), text, fill=(98, 105, 118, 61), font=font)

    buf = io.BytesIO()
    img.save(buf, format="PNG")
    b64 = base64.b64encode(buf.getvalue()).decode()

    print(f"data:image/png;base64,{b64}")


if __name__ == "__main__":
    main()
