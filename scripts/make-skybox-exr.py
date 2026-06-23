#!/usr/bin/env python3
"""Convert NASA Deep Star Map 2020 (EXR, linear, public domain) into 6 Cesium SkyBox
cube faces. Lossless source -> no JPEG artifacts. Applies a black-point + gamma tone
curve to lift the faint Milky Way while keeping deep space dark and stars crisp.

Source: https://svs.gsfc.nasa.gov/4851/ (starmap_2020_8k.exr).
Usage: python3 scripts/make-skybox-exr.py <starmap.exr> <out-dir> [face_size] [gamma] [blackpoint]
"""
import sys
import OpenEXR
import numpy as np
from PIL import Image

src_path = sys.argv[1]
out_dir = sys.argv[2]
N = int(sys.argv[3]) if len(sys.argv) > 3 else 2048
GAMMA = float(sys.argv[4]) if len(sys.argv) > 4 else 2.0
BP = float(sys.argv[5]) if len(sys.argv) > 5 else 0.0009

rgb = OpenEXR.File(src_path).channels()["RGB"].pixels.astype(np.float32)  # (H,W,3), linear [0,1]
rgb = np.clip((rgb - BP) / (1.0 - BP), 0.0, 1.0) ** (1.0 / GAMMA)
src = rgb  # tone-mapped, still float [0,1]
H, W = src.shape[:2]

# Endpoint sampling: the first/last texel sit exactly on the face edges (-1, +1) so a
# shared cube edge maps to the IDENTICAL 3D direction in both adjacent faces -> no seam
# step under clamp filtering. (Pixel-center sampling would offset the two by half a texel.)
lin = np.arange(N) / (N - 1) * 2.0 - 1.0
u, v = np.meshgrid(lin, lin)
o = np.ones_like(u)
faces = {
    "px": (o, -v, -u), "nx": (-o, -v, u),
    "py": (u, o, v), "ny": (u, -o, -v),
    "pz": (u, -v, o), "nz": (-u, -v, -o),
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
        src[y0c, x0m] * (1 - wx) * (1 - wy) + src[y0c, x1m] * wx * (1 - wy)
        + src[y1c, x0m] * (1 - wx) * wy + src[y1c, x1m] * wx * wy
    )
    # PNG (lossless): no per-face JPEG quantization step at the shared seams.
    Image.fromarray(np.clip(face * 255.0, 0, 255).astype(np.uint8)).save(f"{out_dir}/{name}.png")
    print(f"wrote {out_dir}/{name}.png ({N}x{N})")
