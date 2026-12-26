"""Arma presentacion.webp desde una carpeta de cuadros PNG a 12 por segundo.
ffmpeg no deja pedir cuadros clave en WebP, y sin ellos quedan rastros en las zonas oscuras."""
import sys
from pathlib import Path
from PIL import Image

carpeta, salida = Path(sys.argv[1]), sys.argv[2]
fotos = sorted(carpeta.glob("*.png"))
cuadros = (Image.open(f).convert("RGB") for f in fotos)
next(cuadros).save(salida, save_all=True, append_images=cuadros, duration=[round((i + 1) * 1000 / 12) - round(i * 1000 / 12) for i in range(len(fotos))], loop=0, quality=60, method=4, kmin=6, kmax=12)
