#!/usr/bin/env python3
"""Prépare la photo d'un nom de version : copie le JPEG sans ses métadonnées
(position GPS, appareil…), sans recompresser l'image.

    python3 packaging/photo_version.py photo.jpg Chambeyron
"""
import pathlib
import sys

src, name = sys.argv[1:]
data = pathlib.Path(src).read_bytes()
if data[:2] != b"\xff\xd8":
    sys.exit(f"{src} n'est pas un JPEG")
out, i = bytearray(data[:2]), 2
while data[i + 1] != 0xDA:  # début de l'image proprement dite
    end = i + 2 + int.from_bytes(data[i + 2:i + 4], "big")
    marker = data[i + 1]
    # APP1 (Exif, XMP), APP13 (IPTC) et commentaires.
    if marker not in (0xE1, 0xED, 0xFE):
        out += data[i:end]
    i = end
out += data[i:]
dest = pathlib.Path(__file__).resolve().parent.parent / "versions" / f"{name}.jpg"
dest.write_bytes(out)
print(f"{dest} ({len(out)} octets)")
