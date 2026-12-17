#!/usr/bin/env python3
"""Dérive les cartes PBR à partir des albédos générés et contrôle leurs raccords.

Sortie brute en PNG ; lancer ensuite `tools/optimiser_pbr.py <dossier>` pour livrer."""

import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


MAPS = {"color": ".jpg", "normal": ".png", "rugosite": ".png"}


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def write_json(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def measure(pixels):
    """Compare la couture décalée au centre à des coupes intérieures parallèles."""
    measurements = {}
    for axis, key in enumerate(("haut-bas", "gauche-droite")):
        values = np.moveaxis(pixels, axis, 0)
        half = len(values) // 2
        shifted = np.roll(values, half, axis=0)
        diffs = np.abs(shifted[half] - shifted[half - 1])
        indices = np.linspace(2, len(values) - 3, 98, dtype=int)
        indices = indices[np.abs(indices - half) > len(values) // 32]
        interior = np.abs(shifted[indices] - shifted[indices - 1])
        sample_means = interior.reshape(len(indices), -1).mean(axis=1)
        mean = float(diffs.mean())
        p95 = float(np.quantile(diffs, 0.95))
        mean_limit = max(3.0, 1.5 * float(np.quantile(sample_means, 0.95)))
        p95_limit = max(10.0, 1.5 * float(np.quantile(interior, 0.95)))
        measurements[key] = {
            "moyenne": round(mean, 3),
            "p95": round(p95, 3),
            "limite_moyenne": round(mean_limit, 3),
            "limite_p95": round(p95_limit, 3),
            "score": round(max(mean / mean_limit, p95 / p95_limit), 3),
            "ok": mean <= mean_limit and p95 <= p95_limit,
        }
    return measurements


def worst(measurements):
    return max(axis["score"] for axis in measurements.values())


def accepted(measurements):
    return all(axis["ok"] for axis in measurements.values())


def soften_edges(pixels):
    """Répartit le demi-écart des deux bords dans une bande à pente douce."""
    result = pixels.copy()
    for axis in (0, 1):
        values = np.moveaxis(result, axis, 0)
        width = max(12, len(values) // 32)
        t = np.linspace(1.0, 0.0, width, dtype=np.float32)
        ramp = (t * t * (3 - 2 * t)).reshape((width,) + (1,) * (values.ndim - 1))
        correction = ramp * ((values[-1] - values[0]) * 0.5)
        values[:width] += correction
        values[-width:] -= correction[::-1]
    return np.clip(result, 0, 255)


def lowpass(values, distance):
    blurred = np.empty_like(values)
    for axis in (0, 1):
        blurred[:] = (
            2 * values
            + np.roll(values, distance, axis=axis)
            + np.roll(values, -distance, axis=axis)
        ) * 0.25
        values = blurred.copy()
    return values


def linear_maps(pixels, material):
    # La luminance n'est qu'un proxy du relief. Le filtre périodique
    # atténue les détails d'un pixel, à l'origine de scintillement.
    lum = (pixels @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)) / 255.0
    height = lowpass(lum, 1)
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * 0.5
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * 0.5
    gain = material["relief"] * 9.0 * len(height) / 1024
    dx *= -gain
    dy *= gain  # image Y descendante ; canal vert tangent OpenGL
    nz = 1.0 / np.sqrt(1 + dx * dx + dy * dy)
    normal = np.stack((dx * nz, dy * nz, nz), axis=-1)
    if material["name"] == "plexiglas":
        scratches = np.clip((lum - float(np.median(lum))) * 2.8 - 0.025, 0, 1)
        rough = material["roughness"] + 0.35 * scratches
    else:
        detail = np.abs(height - lowpass(height, 4))
        rough = material["roughness"] + np.clip(2 * detail - 0.025, -0.035, 0.09)
    return (0.5 * normal + 0.5) * 255, np.clip(rough, 0, 1) * 255


def read_source(path, size):
    with Image.open(path) as source:
        native = source.size
        image = source.convert("RGB")
        # Contrôle avant redimensionnement qui pourrait masquer une couture fine.
        original = measure(np.asarray(image, dtype=np.float32))
        image = image.resize((size, size), Image.Resampling.LANCZOS)
        return native, original, np.asarray(image, dtype=np.float32)


def review_sheet(output, thumbnails):
    side, label = 220, 22
    columns = 4
    rows = (len(thumbnails) + columns - 1) // columns
    sheet = Image.new("RGB", (columns * side, rows * (side + label)), "#202020")
    draw = ImageDraw.Draw(sheet)
    for index, (name, image) in enumerate(thumbnails):
        x = (index % columns) * side
        y = (index // columns) * (side + label)
        sheet.paste(image.resize((side, side), Image.Resampling.LANCZOS), (x, y))
        draw.text((x + 7, y + side + 4), name, fill="white")
    sheet.save(output, quality=91)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plan", type=Path)
    parser.add_argument("sources", type=Path)
    parser.add_argument("rapport", type=Path)
    parser.add_argument("--sortie", type=Path)
    args = parser.parse_args()
    plan = json.loads(args.plan.read_text(encoding="utf-8"))
    report, entries, thumbnails, missing = {}, [], [], []
    if args.sortie:
        args.sortie.mkdir(parents=True, exist_ok=True)

    for material in plan["materiaux"]:
        name, size = material["name"], material["size"]
        attempts = []
        for attempt in (1, 2):
            source = args.sources / f"{name}-{attempt}.png"
            if source.is_file():
                native, seam, pixels = read_source(source, size)
                attempts.append((attempt, source, native, seam, pixels))
        if not attempts:
            missing.append(name)
            continue
        report[name] = {
            "sources": [
                {"essai": attempt, "dimensions": native, "raccord": seam}
                for attempt, _, native, seam, _ in attempts
            ],
            "a_regenerer": len(attempts) == 1 and not accepted(attempts[0][3]),
        }
        if not args.sortie:
            continue
        attempt, source, native, seam, pixels = min(attempts, key=lambda a: worst(a[3]))
        corrected = not accepted(seam) or not accepted(measure(pixels))
        if corrected:
            pixels = soften_edges(pixels)
        normal, rough = linear_maps(pixels, material)
        metadata = {}
        decoded_color = None
        for map_name, values in zip(MAPS, (pixels, normal, rough), strict=True):
            image = Image.fromarray(np.rint(values).astype(np.uint8))
            filename = f"{name}_{map_name}{MAPS[map_name]}"
            path = args.sortie / filename
            options = {"quality": 86, "subsampling": 1, "optimize": True}
            image.save(path, **(options if map_name == "color" else {"compress_level": 6}))
            with Image.open(path) as decoded:
                if decoded.size != (size, size) or decoded.mode != image.mode:
                    raise ValueError(f"{filename} : taille ou mode inattendu")
                decoded_data = np.asarray(decoded, dtype=np.float32)
            check = measure(decoded_data)
            report[name].setdefault("cartes", {})[map_name] = check
            metadata[map_name] = {"fichier": filename, "sha256": sha256(path)}
            if map_name == "color":
                decoded_color = decoded_data
        offset = np.roll(decoded_color, (size // 2, size // 2), axis=(0, 1))
        thumbnails.append((name, Image.fromarray(offset.astype(np.uint8))))
        report[name].update(essai_retenu=attempt, correction_bords=corrected)
        entries.append({
            "materiau": name,
            "dimensions_source": native,
            "dimensions_cartes": [size, size],
            "sha256_source": sha256(source),
            "prompt": material["prompt"] + (plan["suffixe_regeneration"] if attempt == 2 else ""),
            "essai_retenu": attempt,
            "correction_bords": corrected,
            "rugosite_base": material["roughness"],
            "gain_relief": material["relief"],
            "cartes": metadata,
        })

    write_json(args.rapport, {"materiaux": report, "manquants": missing})
    if args.sortie and entries:
        write_json(args.sortie / "index.json", {
            "outil": "OpenAI ImageGen intégré + NumPy/Pillow",
            "date": plan["date"],
            "auteur": "AstroQuestStudio",
            "licence": "CC-BY-4.0",
            "licence_url": "https://creativecommons.org/licenses/by/4.0/",
            "materiaux": entries,
        })
        review_sheet(args.rapport.with_name("planche-decalee.jpg"), thumbnails)

    retries = [name for name, result in report.items() if result["a_regenerer"]]
    failures = [
        f"{name}/{kind}"
        for name, result in report.items()
        for kind, check in result.get("cartes", {}).items()
        if not accepted(check)
    ]
    print(f"{len(report)} matériaux lus | manquants ({len(missing)}) : {', '.join(missing)}")
    print(f"À régénérer ({len(retries)}) : {', '.join(retries)}")
    print(f"Cartes hors seuil ({len(failures)}) : {', '.join(failures)}")
    return int(bool(missing or failures))


if __name__ == "__main__":
    raise SystemExit(main())
