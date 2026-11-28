"""Generate AETHER's multi-resolution Windows .ico featuring the Dissolved Atomic Orb avatar."""

from __future__ import annotations

import math
from pathlib import Path
import random
from PIL import Image, ImageDraw, ImageFilter


def render_aether_orb_icon(size: int = 512) -> Image.Image:
    """Render a crisp high-res obsidian + bioluminescent teal Dissolved Atomic Orb badge."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    cx = cy = size / 2.0
    radius = size * 0.46

    # 1. Obsidian dark circular medallion backdrop
    bg = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    bdraw = ImageDraw.Draw(bg)
    bdraw.ellipse(
        (cx - radius, cy - radius, cx + radius, cy + radius),
        fill=(2, 9, 13, 255),
        outline=(45, 212, 191, 145),
        width=max(2, size // 96),
    )
    img.alpha_composite(bg)

    # 2. Layered radial bioluminescent plasma bloom
    glow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    gdraw = ImageDraw.Draw(glow)
    layers = [
        (0.39, (13, 148, 136, 48)),
        (0.31, (20, 184, 166, 92)),
        (0.23, (45, 212, 191, 145)),
        (0.16, (94, 234, 212, 200)),
        (0.095, (204, 251, 241, 242)),
        (0.048, (240, 253, 250, 255)),
    ]
    for frac, color in layers:
        r = size * frac
        gdraw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=color)
    glow = glow.filter(ImageFilter.GaussianBlur(radius=size * 0.036))
    img.alpha_composite(glow)

    # 3. Tilted luminous plasma orbital rings (mirroring JarvisCore3D ribbons)
    arcs = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    adraw = ImageDraw.Draw(arcs)
    ring_specs = [
        (0.34, 0.20, -24, (94, 234, 212, 165), max(2, size // 110)),
        (0.32, 0.16, 36, (45, 212, 191, 145), max(2, size // 125)),
        (0.25, 0.25, 0, (167, 243, 208, 125), max(2, size // 140)),
    ]
    for rx_f, ry_f, angle_deg, color, width in ring_specs:
        ring_layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        rdraw = ImageDraw.Draw(ring_layer)
        rx = size * rx_f
        ry = size * ry_f
        rdraw.ellipse((cx - rx, cy - ry, cx + rx, cy + ry), outline=color, width=width)
        if angle_deg:
            ring_layer = ring_layer.rotate(angle_deg, resample=Image.Resampling.BICUBIC)
        arcs.alpha_composite(ring_layer)
    arcs = arcs.filter(ImageFilter.GaussianBlur(radius=size * 0.006))
    img.alpha_composite(arcs)

    # 4. Dissolved atomic particle cloud (deterministic seed for crisp reproducibility)
    rng = random.Random(2954)
    atoms = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ptdraw = ImageDraw.Draw(atoms)
    for i in range(190):
        theta = rng.uniform(0.0, math.tau)
        # Cluster particles around the core shell & soft outer halo
        shell = rng.gauss(0.22, 0.085)
        dist = max(0.03, min(0.41, abs(shell))) * size
        px = cx + math.cos(theta) * dist
        py = cy + math.sin(theta) * dist
        pr = rng.uniform(0.004, 0.013) * size
        closeness = max(0.0, 1.0 - dist / (size * 0.42))
        alpha = int(85 + 165 * closeness)
        if i % 5 == 0:
            col = (240, 253, 250, alpha)
        elif i % 2 == 0:
            col = (94, 234, 212, alpha)
        else:
            col = (45, 212, 191, alpha)
        ptdraw.ellipse((px - pr, py - pr, px + pr, py + pr), fill=col)

    img.alpha_composite(atoms.filter(ImageFilter.GaussianBlur(radius=size * 0.003)))
    img.alpha_composite(atoms)

    # 5. Crisp inner white-teal core highlight
    core = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    cdraw = ImageDraw.Draw(core)
    cr = size * 0.068
    cdraw.ellipse((cx - cr, cy - cr, cx + cr, cy + cr), fill=(224, 255, 252, 230))
    img.alpha_composite(core.filter(ImageFilter.GaussianBlur(radius=size * 0.012)))
    return img


def main() -> None:
    out_dir = Path(__file__).resolve().parent
    ico_path = out_dir / "aether.ico"
    base = render_aether_orb_icon(512)
    sizes = [(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (16, 16)]
    base.save(ico_path, format="ICO", sizes=sizes)
    print(f"Generated {ico_path} ({ico_path.stat().st_size:,} bytes)")


if __name__ == "__main__":
    main()
