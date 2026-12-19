#!/usr/bin/env python3
"""The catalog of links the board images offer (ADR 0051 §4): `catalog.json`.

    catalog.py [--official links/official.json] [--seed-dir <dir>] --out <catalog.json>

It is published beside `index.json` (the images release, the image builder of the
install page /install/) and read by `wyr image build --catalog` and the page's
WebAssembly as `wyrm_image::Catalog`:

    {"links": [{"id", "form", "driver"?, "file"?, "title", "category", "summary"}]}

From `links/official.json`, in its order:
  - a link with a `builtin` form whose driver the images' broker carries is
    `builtin`, with that driver. The broker of an image is built with the cargo
    feature `board` of crates/wyrmd (ADR 0073 §5); the drivers of a feature are
    the rows of `builtin!` in crates/wyrmd/src/embedded.rs;
  - `scheduler`, `alarm`, `dql` and `uplink` are `service`: the images' `wyrmd`
    carries them, switched by their section (crates/wyrm-image: `Service`);
  - a link whose `wasm` package is a file of `--seed-dir` (the seed packages the
    images carry in /usr/share/wyrm/seed) is `seed`, with that file. The file's
    `wyrm-link.json` names the package; a file that names no official link's
    `wasm` package, two files of one package and `seed.json` are refused.
Every other link is left out: an image cannot run it without a download.
Python 3.11+, standard library only.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tomllib
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
# The broker's own links (crates/wyrm-image/src/choices.rs, `Service`).
SERVICES = ("scheduler", "alarm", "dql", "uplink")
MANIFEST = "wyrm-link.json"
# The cargo feature of crates/wyrmd the images' broker is built with (ADR 0073 §5).
FEATURE = "board"
# A row of `builtin!`: `"<feature>" "<driver>" => <type>`.
ROW = re.compile(r'^\s*"([a-z0-9-]+)"\s+"([a-z0-9-]+)"\s*=>', re.M)


class CatalogError(Exception):
    pass


def features(cargo: dict, name: str) -> set[str]:
    """The cargo features `name` turns on, itself included."""
    table = cargo.get("features", {})
    if name not in table:
        raise CatalogError(f"crates/wyrmd has no feature {name}")
    out: set[str] = set()
    todo = [name]
    while todo:
        f = todo.pop()
        if f in out or f not in table:
            continue
        out.add(f)
        todo.extend(table[f])
    return out


def board_build(feature: str = FEATURE) -> tuple[set[str], set[str]]:
    """What a `wyrmd` built with `feature` carries: its built-in drivers and its features."""
    cargo = tomllib.loads((REPO / "crates/wyrmd/Cargo.toml").read_text(encoding="utf-8"))
    on = features(cargo, feature)
    rows = ROW.findall((REPO / "crates/wyrmd/src/embedded.rs").read_text(encoding="utf-8"))
    if not rows:
        raise CatalogError("crates/wyrmd/src/embedded.rs: no rows of builtin!")
    return {driver for feat, driver in rows if feat in on}, on


def package_name(path: Path) -> str:
    """The `name` of the package file's `wyrm-link.json`."""
    try:
        with zipfile.ZipFile(path) as z:
            manifest = json.loads(z.read(MANIFEST))
    except (OSError, KeyError, zipfile.BadZipFile, ValueError) as e:
        raise CatalogError(f"{path.name}: no package ({MANIFEST} cannot be read: {e})") from e
    name = manifest.get("name") if isinstance(manifest, dict) else None
    if not isinstance(name, str) or not name:
        raise CatalogError(f"{path.name}: {MANIFEST} names no package")
    return name


def seeds(seed_dir: Path | None) -> dict[str, str]:
    """Package name -> file name of the seed directory."""
    out: dict[str, str] = {}
    if seed_dir is None:
        return out
    for f in sorted(seed_dir.iterdir()):
        if f.name.startswith("."):
            continue
        if f.name == "seed.json":
            raise CatalogError("seed.json: the images carry packages only")
        if f.is_symlink() or not f.is_file():
            raise CatalogError(f"{f.name}: not a plain file")
        name = package_name(f)
        if name in out:
            raise CatalogError(f"{f.name}: package {name} is also {out[name]}")
        out[name] = f.name
    return out


def catalog(official: dict, seed_files: dict[str, str], feature: str = FEATURE) -> dict:
    drivers, on = board_build(feature)
    missing = [s for s in SERVICES if s not in on]
    if missing:
        raise CatalogError(f"feature {feature} of crates/wyrmd lacks the broker's own links: "
                           + ", ".join(missing))
    links = []
    used = set()
    for link in official.get("links", []):
        lid = link["id"]
        forms = link.get("forms", {})
        row: dict[str, str] = {"id": lid}
        if lid in SERVICES:
            row["form"] = "service"
        elif forms.get("builtin") in drivers:
            row["form"] = "builtin"
            row["driver"] = forms["builtin"]
        elif forms.get("wasm") in seed_files:
            row["form"] = "seed"
            row["file"] = seed_files[forms["wasm"]]
            used.add(forms["wasm"])
        else:
            continue
        for k in ("title", "category", "summary"):
            if link.get(k):
                row[k] = link[k]
        links.append(row)
    left = sorted(set(seed_files) - used)
    if left:
        raise CatalogError("seed packages that are no official link's wasm form: "
                           + ", ".join(f"{seed_files[n]} ({n})" for n in left))
    return {"links": links}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--official", type=Path, default=REPO / "links/official.json")
    ap.add_argument("--seed-dir", type=Path, help="the seed packages the images carry")
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    try:
        official = json.loads(args.official.read_text(encoding="utf-8"))
        out = catalog(official, seeds(args.seed_dir))
    except (CatalogError, OSError, ValueError) as e:
        print(f"catalog: {e}", file=sys.stderr)
        return 1
    args.out.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"catalog: {len(out['links'])} links -> {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
