#!/usr/bin/env python3
"""Writes THIRD-PARTY-LICENSES.txt: the licenses of the Rust crates built into the Windows binaries.

Run from anywhere, after dependency changes: python3 scripts/third_party_licenses.py (needs cargo and fetched crates).
"""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LICENSE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")


def shipped_crates():
    out = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=ROOT, encoding="utf-8")
    meta = json.loads(out)
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    seen, queue = set(), list(meta["workspace_members"])
    while queue:
        current = queue.pop()
        if current in seen:
            continue
        seen.add(current)
        # Normal dependencies only: build and dev dependencies are not shipped.
        queue += [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return sorted((p for p in meta["packages"] if p["id"] in seen and p["source"]),
                  key=lambda p: (p["name"], p["version"]))


def license_files(folder):
    files = [f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(LICENSE_PREFIXES)]
    # egui's bundled fonts keep their licenses next to the font files.
    if (folder / "fonts").is_dir():
        files += (folder / "fonts").glob("*.txt")
    return sorted(files)


def read_license(path):
    # Never the system code page, and never a silent replacement: the text ships in the installer.
    try:
        text = path.read_text(encoding="utf-8-sig")
    except UnicodeDecodeError as error:
        raise SystemExit(f"{path}: not valid UTF-8 ({error})")
    return text.replace("\r\n", "\n").strip()


def main():
    crates = shipped_crates()
    texts = {}  # license text -> crates that carry it, so each text is printed once
    bare = []
    for crate in crates:
        label = f'{crate["name"]} {crate["version"]}'
        folder = Path(crate["manifest_path"]).parent
        files = license_files(folder)
        if crate["license_file"]:
            declared = folder / crate["license_file"]
            if not declared.is_file():
                raise SystemExit(f"{label}: declared license file missing: {declared}")
            if declared not in files:
                files.append(declared)
        if not files:
            bare.append(crate)
        for file in files:
            text = read_license(file)
            texts.setdefault(text, []).append(f"{label} ({file.name})")

    # Crates published without a license file get the standard text of a license they offer.
    sources = {"Apache-2.0": ("serde", "LICENSE-APACHE"), "BSL-1.0": ("error-code", "LICENSE")}
    standard = {}
    bare_lines = []
    for crate in bare:
        license_id = crate["license"] or "unknown"
        chosen = next((s for s in sources if s in license_id), None)
        if chosen:
            if chosen not in standard:
                crate_name, file_name = sources[chosen]
                folder = next((Path(c["manifest_path"]).parent for c in crates if c["name"] == crate_name), None)
                if folder is None or not (folder / file_name).is_file():
                    raise SystemExit(f"Missing standard {chosen} license text from {crate_name}/{file_name}")
                standard[chosen] = read_license(folder / file_name)
        elif license_id != "CC0-1.0":  # public domain dedication, nothing to reproduce
            raise SystemExit(f'{crate["name"]}: no license file and no standard text for {license_id}')
        authors = ", ".join(crate["authors"]) or "its authors"
        bare_lines.append(f'- {crate["name"]} {crate["version"]}: {license_id}, by {authors}')

    rule = "=" * 80
    out = ["Third-party licenses for the LookAhead PC program", "",
           "The program includes the Rust crates listed below. Each remains under its own license.", "", rule, "CRATES", rule]
    out += [f'- {c["name"]} {c["version"]}: {c["license"] or c["license_file"] or "unknown"}  {c["repository"] or ""}'.rstrip() for c in crates]
    out += ["", rule, "LICENSE FILES", rule]
    for text, owners in texts.items():
        out += ["", "-" * 80, *owners, "-" * 80, "", text]
    out += ["", rule, "CRATES PUBLISHED WITHOUT A LICENSE FILE", rule, *bare_lines]
    for name in sorted(standard):
        out += ["", "-" * 80, f"Standard text: {name}", "-" * 80, "", standard[name]]
    (ROOT / "THIRD-PARTY-LICENSES.txt").write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(crates)} crates, {len(texts)} license texts, {len(bare)} without a file")


if __name__ == "__main__":
    main()
