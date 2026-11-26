"""Gera assets/rhash.ico com o mesmo desenho de hash_icon_rgba (src/main.rs).

Uso: python tools/gerar_icone.py
"""
import math
from pathlib import Path
from PIL import Image

AZUL = (37, 99, 205, 255)
BRANCO = (255, 255, 255, 255)
SEGS = [
    ((0.42, 0.22), (0.34, 0.78)),
    ((0.66, 0.22), (0.58, 0.78)),
    ((0.24, 0.40), (0.78, 0.40)),
    ((0.22, 0.60), (0.76, 0.60)),
]


def dist_seg(px, py, a, b):
    (ax, ay), (bx, by) = a, b
    dx, dy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - ax - t * dx, py - ay - t * dy)


def desenhar(n):
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    px = img.load()
    r = n * 0.1875
    segs = [((ax * n, ay * n), (bx * n, by * n)) for (ax, ay), (bx, by) in SEGS]
    for y in range(n):
        for x in range(n):
            fx, fy = x + 0.5, y + 0.5
            cx, cy = min(max(fx, r), n - r), min(max(fy, r), n - r)
            if (fx - cx) ** 2 + (fy - cy) ** 2 > r * r:
                continue
            on = any(dist_seg(fx, fy, a, b) <= n * 0.045 for a, b in segs)
            px[x, y] = BRANCO if on else AZUL
    return img


def main():
    # Desenha em 1024 px e reduz, para bordas suavizadas em todos os tamanhos.
    base = desenhar(1024)
    tamanhos = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    destino = Path(__file__).resolve().parent.parent / "assets" / "rhash.ico"
    base.resize((256, 256), Image.LANCZOS).save(
        destino, format="ICO", sizes=[(s, s) for s in tamanhos]
    )
    print(f"Gerado: {destino}")


if __name__ == "__main__":
    main()
