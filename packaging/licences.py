#!/usr/bin/env python3
"""Génère THIRD-PARTY-LICENSES.txt : avis de copyright et licences des
bibliothèques et polices compilées dans Mars Clock (macOS, Windows et Linux).

À relancer après tout changement de dépendance :
    python3 packaging/licences.py
"""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-msvc",
           "x86_64-unknown-linux-gnu"]
# Licences acceptées : permissives, plus MPL-2.0 (copyleft limité à ses propres fichiers).
ACCEPTED = {
    "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD", "BSL-1.0",
    "Unicode-3.0", "Unlicense", "MPL-2.0", "CDLA-Permissive-2.0", "OFL-1.1", "LicenseRef-UFL-1.0",
    "LLVM-exception",
}
PREFIXES = ("license", "licence", "copying", "notice", "unlicense", "copyright")


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=ROOT, check=True, capture_output=True,
                          encoding="utf-8").stdout


def words(expr):
    for sep in ("(", ")", "/"):
        expr = expr.replace(sep, " ")
    return [w for w in expr.split() if w not in ("OR", "AND", "WITH")]


def read(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    return "\n".join(line.rstrip() for line in text.splitlines()).strip()


used = set()
for target in TARGETS:
    tree = cargo("tree", "--locked", "--target", target, "-e", "normal", "--prefix", "none", "-f", "{p}")
    for line in tree.splitlines():
        name, version = line.split()[:2]
        used.add((name, version[1:]))
packages = [p for p in json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]
            if (p["name"], p["version"]) in used and p["name"] != "mars-clock"]
packages.sort(key=lambda p: (p["name"], p["version"]))
folder = {p["name"]: pathlib.Path(p["manifest_path"]).parent for p in packages}

mit = read(ROOT / "LICENSE").split("\n\n", 2)[2]
standard = {
    "MIT": mit,
    "Apache-2.0": read(next(folder["winit"].glob("LICENSE*"))),
    "BSL-1.0": read(next(folder["error-code"].glob("LICENSE*"))),
}

texts = {}  # texte -> paquets concernés
summary = []
for p in packages:
    label = f"{p['name']} {p['version']}"
    expr = p["license"] or sys.exit(f"{label} : licence non déclarée")
    unknown = set(words(expr)) - ACCEPTED
    if unknown:
        sys.exit(f"{label} : licence à examiner : {unknown}")
    url = p["repository"] or f"https://crates.io/crates/{p['name']}"
    summary.append(f"{label} — {expr}\n    {url}")
    base = pathlib.Path(p["manifest_path"]).parent
    files = [f for f in sorted(base.iterdir()) if f.is_file() and f.name.lower().startswith(PREFIXES)]
    files += sorted((base / "fonts").glob("*.txt"))
    found = [read(f) for f in files]
    if not any(f.parent == base for f in files):
        # Licence déclarée mais texte absent du paquet : texte type et auteurs.
        kind = next((k for k in standard if k in words(expr)), None) or sys.exit(f"{label} : texte absent")
        authors = ", ".join(a.split(" <")[0] for a in p["authors"]) or f"the {p['name']} authors"
        found.append(f"Copyright (c) {authors}\n\n{standard[kind]}")
    for text in found:
        texts.setdefault(text, []).append(label)

rule = "=" * 78
out = [
    "THIRD-PARTY SOFTWARE NOTICES",
    "Mars Clock includes the following libraries and fonts. Their authors do not\n"
    "endorse Mars Clock. The source code of each library, unmodified, is available at\n"
    "the address given (in particular option-ext, under the Mozilla Public License 2.0)\n"
    "and on https://crates.io.",
    "\n".join(summary),
    "Rust standard library — MIT OR Apache-2.0\n    https://github.com/rust-lang/rust\n"
    "    Copyright (c) The Rust Project Contributors",
    "Laser sound (sounds/supercam.wav) — NASA/JPL-Caltech/LANL/CNES/CNRS/ISAE-Supaero\n"
    "    https://science.nasa.gov/resource/first-acoustic-recording-of-laser-shots-on-mars\n"
    "    Excerpt of the SuperCam microphone recording of March 2, 2021, amplified.\n"
    "    Its authors do not endorse Mars Clock.",
]
for text, names in sorted(texts.items(), key=lambda t: t[1][0]):
    out.append(f"{rule}\n{', '.join(names)}\n{rule}\n\n{text}")
(ROOT / "THIRD-PARTY-LICENSES.txt").write_text("\n\n".join(out) + "\n", encoding="utf-8", newline="\n")
print(f"{len(packages)} bibliothèques, {len(texts)} textes")
