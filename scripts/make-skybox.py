#!/usr/bin/env python3
"""Convert an equirectangular star map into 6 Cesium SkyBox cube faces.

Source: Solar System Scope 8k Milky Way (CC-BY 4.0, https://www.solarsystemscope.com/textures/).
Usage: python3 scripts/make-skybox.py <equirect.jpg> <out-dir> [face_size]
Outputs px/nx/py/ny/pz/nz .jpg into <out-dir> (Cesium positiveX..negativeZ).
"""
import sys
import numpy as np
from PIL import Image

src_path = sys.argv[1]
out_dir = sys.argv[2]
N = int(sys.argv[3]) if len(sys.argv) > 3 else 2048

src = np.asarray(Image.open(src_path).convert("RGB")).astype(np.float32)
H, W = src.shape[:2]

lin = (np.arange(N) + 0.5) / N * 2.0 - 1.0  # [-1, 1)
u, v = np.meshgrid(lin, lin)  # u = horizontal, v = vertical (row 0 -> v=-1, top)
o = np.ones_like(u)

# Standard OpenGL cube-map face directions (u right, v down).
faces = {
    "px": (o, -v, -u),
    "nx": (-o, -v, u),
    "py": (u, o, v),
    "ny": (u, -o, -v),
    "pz": (u, -v, o),
    "nz": (-u, -v, -o),
}

for name, (dx, dy, dz) in faces.items():
    norm = np.sqrt(dx * dx + dy * dy + dz * dz)
    x, y, z = dx / norm, dy / norm, dz / norm
    lon = np.arctan2(x, z)
    lat = np.arcsin(np.clip(y, -1.0, 1.0))
    fx = (lon / (2 * np.pi) + 0.5) * W - 0.5
    fy = (0.5 - lat / np.pi) * H - 0.5
    x0 = np.floor(fx).astype(np.int64)
    y0 = np.floor(fy).astype(np.int64)
    wx = (fx - x0)[..., None]
    wy = (fy - y0)[..., None]
    x0m, x1m = x0 % W, (x0 + 1) % W
    y0c = np.clip(y0, 0, H - 1)
    y1c = np.clip(y0 + 1, 0, H - 1)
    face = (
        src[y0c, x0m] * (1 - wx) * (1 - wy)
        + src[y0c, x1m] * wx * (1 - wy)
        + src[y1c, x0m] * (1 - wx) * wy
        + src[y1c, x1m] * wx * wy
    )
    Image.fromarray(np.clip(face, 0, 255).astype(np.uint8)).save(f"{out_dir}/{name}.jpg", quality=92)
    print(f"wrote {out_dir}/{name}.jpg ({N}x{N})")
