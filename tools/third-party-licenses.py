#!/usr/bin/env python3
"""Generate the legal document shown by About -> Open-source licences.

The committed HTML is part of every web/native payload.  Package names and
licence expressions come from the checked-in Rust inventory and npm lockfile;
authors, repositories and verbatim notice files come from the package sources.
No code is compiled by this generator.
"""

from __future__ import annotations

import argparse
import hashlib
import html
import json
import os
from pathlib import Path
import tomllib


ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "web/app/public/legal/third-party-licenses.html"
ABOUT_SOURCES = ROOT / "provenance/about-sources.toml"
NOTICE_NAMES = ("license", "licence", "copying", "notice", "unlicense")

ABOUT_POLICY = "about-scientific-sources-v1"
ABOUT_KINDS = {"model", "data", "project-data"}
ABOUT_LICENCES = {
    "MIT",
    "MIT OR Apache-2.0",
    "Apache-2.0",
    "CC0-1.0",
    "CC-BY-4.0",
    "CC-BY-3.0",
    "LicenseRef-USGS-User-Rights-Notice",
    "LicenseRef-US-Bureau-of-Mines-Public-Domain",
    "LicenseRef-NBS-Public-Domain",
    "LicenseRef-US-Coast-Guard-Public-Domain",
    "LicenseRef-US-Public-Domain",
    "LicenseRef-US-Government-Work",
}
ABOUT_REQUIRED_FIELDS = (
    "id",
    "name",
    "kind",
    "attribution",
    "licence",
    "terms_url",
    "source_url",
    "version",
    "usage_en",
    "usage_de",
    "modifications_en",
    "modifications_de",
)
ABOUT_REQUIRED_IDS = (
    "iphreeqc-phreeqc",
    "usgs-phreeqc-databases",
    "my-basic",
    "nasa-cea",
    "diffsol",
    "chematic",
    "usbm-ic9429",
    "sander-2023-hbr",
    "goldberg-parker-1985-so2",
    "uscg-chris",
    "van-ede-2024",
    "usda-fooddata-central",
    "sander-2015-henry",
    "mpi-mainz-uv-vis-atlas",
    "usgs-robie-hemingway-1995",
    "nbs-thermochemical-tables",
    "kerotakis-editorial-data",
)


def load_about_sources(path: Path = ABOUT_SOURCES) -> dict:
    """Parse the maintained scientific source manifest for the About bundle."""
    try:
        return tomllib.loads(readable(path).replace("\r\n", "\n"))
    except FileNotFoundError:
        raise SystemExit(f"scientific source manifest is missing: {path.relative_to(ROOT)}")
    except tomllib.TOMLDecodeError as error:
        raise SystemExit(f"scientific source manifest is not valid TOML: {error}")


def validate_about_sources(document: dict, root: Path = ROOT) -> list[str]:
    """Return every structural or licensing problem in the About source manifest."""
    problems: list[str] = []
    if document.get("schema") != 1:
        problems.append("about-sources: schema must be 1")
    if document.get("policy") != ABOUT_POLICY:
        problems.append(f"about-sources: policy must be '{ABOUT_POLICY}'")
    if not str(document.get("scope", "")).strip():
        problems.append("about-sources: scope is empty")
    sources = document.get("source")
    if not isinstance(sources, list) or not sources:
        return problems + ["about-sources: contains no source records"]

    seen: set[str] = set()
    for index, source in enumerate(sources, 1):
        if not isinstance(source, dict):
            problems.append(f"about-sources: source {index} is not a table")
            continue
        sid = str(source.get("id", "")).strip()
        label = sid or f"source {index}"
        for field in ABOUT_REQUIRED_FIELDS:
            value = source.get(field)
            if not isinstance(value, str) or not value.strip():
                problems.append(f"about-sources: {label}: field '{field}' is missing or empty")
        if sid:
            if not all(c.islower() or c.isdigit() or c == "-" for c in sid):
                problems.append(f"about-sources: {label}: id must be lowercase slug characters")
            if sid in seen:
                problems.append(f"about-sources: {label}: duplicate source id")
            seen.add(sid)
        kind = source.get("kind")
        if isinstance(kind, str) and kind not in ABOUT_KINDS:
            problems.append(f"about-sources: {label}: unknown kind '{kind}'")
        licence = source.get("licence")
        if isinstance(licence, str) and licence not in ABOUT_LICENCES:
            problems.append(
                f"about-sources: {label}: licence '{licence}' is not an allowed permissive licence"
            )
        for field in ("terms_url", "source_url"):
            value = source.get(field)
            if isinstance(value, str) and value.strip() and not value.startswith("https://"):
                problems.append(f"about-sources: {label}: {field} must be an https:// URL")
        evidence = source.get("evidence")
        if not isinstance(evidence, list) or not evidence:
            problems.append(f"about-sources: {label}: evidence must list shipped repository files")
        else:
            for entry in evidence:
                if not isinstance(entry, str) or not entry.strip():
                    problems.append(f"about-sources: {label}: evidence entry must be a path")
                    continue
                candidate = Path(entry)
                if candidate.is_absolute() or ".." in candidate.parts:
                    problems.append(f"about-sources: {label}: evidence '{entry}' is not repository-relative")
                elif not (root / candidate).exists():
                    problems.append(f"about-sources: {label}: evidence '{entry}' does not exist")

    missing = [sid for sid in ABOUT_REQUIRED_IDS if sid not in seen]
    if missing:
        problems.append(
            "about-sources: required shipped source(s) missing: " + ", ".join(missing)
        )
    return problems


def scientific_source_block(source: dict) -> str:
    evidence = "; ".join(
        f'<code>{esc(path)}</code>' for path in source.get("evidence", []) if isinstance(path, str)
    )
    return (
        f'<details data-scientific-source="{esc(source["id"])}" '
        f'data-source-kind="{esc(source["kind"])}">'
        f'<summary>{esc(source["name"])} — {esc(source["licence"])}</summary>'
        f'<p><strong>Attribution / Urheber:</strong> {esc(source["attribution"])}<br>'
        f'<strong>Version / Version:</strong> {esc(source["version"])}<br>'
        f'<strong>Licence / Lizenz:</strong> {esc(source["licence"])}<br>'
        f'<strong>Terms / Bedingungen:</strong> '
        f'<a href="{esc(source["terms_url"])}">{esc(source["terms_url"])}</a><br>'
        f'<strong>Source / Quelle:</strong> '
        f'<a href="{esc(source["source_url"])}">{esc(source["source_url"])}</a>'
        f'{"<br><strong>Evidence / Nachweis:</strong> " + evidence if evidence else ""}</p>'
        f'<p lang="en"><strong>Use in Kerotakis:</strong> {esc(source["usage_en"])}</p>'
        f'<p lang="de"><strong>Verwendung in Kerotakis:</strong> {esc(source["usage_de"])}</p>'
        f'<p lang="en"><strong>Changes and limits:</strong> {esc(source["modifications_en"])}</p>'
        f'<p lang="de"><strong>Änderungen und Grenzen:</strong> {esc(source["modifications_de"])}</p>'
        "</details>"
    )


def scientific_sources_section(document: dict) -> str:
    blocks = "".join(scientific_source_block(source) for source in document["source"])
    return (
        '<section id="scientific-sources">'
        '<h2>Scientific models and data sources / Wissenschaftliche Modelle und Datenquellen</h2>'
        '<p lang="en">The following scientific models and data sources materially supply '
        'shipped Kerotakis models or data. Each entry names attribution, licence, terms, '
        'usage and Kerotakis changes. Build-time-only tools, optional validation libraries '
        'and quarantined or refused sources are listed separately and are not part of this '
        'shipped-source attribution.</p>'
        '<p lang="de">Die folgenden wissenschaftlichen Modelle und Datenquellen liefern '
        'wesentlich die mit Kerotakis ausgelieferten Modelle oder Daten. Jeder Eintrag nennt '
        'Urheber, Lizenz, Bedingungen, Verwendung und Kerotakis-Änderungen. Reine '
        'Build-Werkzeuge, optionale Validierungsbibliotheken sowie unter Quarantäne '
        'stehende oder abgelehnte Quellen sind getrennt aufgeführt und nicht Teil dieser '
        'Attribution ausgelieferter Quellen.</p>'
        '<p lang="en" class="editorial-note">Bounded editorial teaching constants and rules '
        'are project-authored Kerotakis data licensed CC BY 4.0; they are not attributed to a '
        'third-party measurement. See <code>docs/corpus-b-t1-t7-provenance.md</code>.</p>'
        '<p lang="de" class="editorial-note">Begrenzte redaktionelle Lehrkonstanten und '
        '-regeln sind projekt-eigene Kerotakis-Daten unter CC BY 4.0; sie werden nicht als '
        'Messung Dritter attributiert. Siehe <code>docs/corpus-b-t1-t7-provenance.md</code>.</p>'
        f"{blocks}</section>"
    )


def esc(value: object) -> str:
    return html.escape(str(value), quote=True)


def notice_files(directory: Path, declared: str | None = None) -> list[Path]:
    found: list[Path] = []
    if declared:
        candidate = directory / declared
        if candidate.is_file():
            found.append(candidate)
    if directory.is_dir():
        for candidate in sorted(directory.iterdir(), key=lambda p: p.name.lower()):
            if candidate.is_file() and candidate.name.lower().startswith(NOTICE_NAMES):
                if candidate not in found:
                    found.append(candidate)
    return found


def readable(path: Path) -> str:
    # Preserve wording exactly while dropping line-ending whitespace that has
    # no legal meaning and would make the committed generated file fail the
    # repository's whitespace check.
    return "\n".join(
        line.rstrip()
        for line in path.read_text(encoding="utf-8", errors="replace").strip().splitlines()
    )


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def notice_references(files: list[Path], catalogue: dict[str, tuple[str, str]]) -> str:
    links: list[str] = []
    for path in files:
        body = readable(path)
        digest = hashlib.sha256(body.encode()).hexdigest()
        catalogue.setdefault(digest, (path.name, body))
        links.append(f'<li><a href="#notice-{digest}">{esc(path.name)}</a></li>')
    return f"<ul>{''.join(links)}</ul>" if links else ""


def package_block(
    name: str,
    version: str,
    licence: str,
    authors: list[str],
    repository: str,
    files: list[Path],
    catalogue: dict[str, tuple[str, str]],
) -> str:
    identity = f"{name} {version}".strip()
    metadata = [f"Declared licence / Angegebene Lizenz: {licence or 'not declared / nicht angegeben'}"]
    if authors:
        metadata.append("Authors/maintainers / Urheber und Maintainer: " + "; ".join(authors))
    if repository:
        metadata.append("Upstream / Quelle: " + repository)
    notices = notice_references(files, catalogue)
    if not notices:
        notices = (
            "<p class=\"missing\">The published package contains no separate licence file; "
            "its manifest declaration is reproduced above. / Das veröffentlichte Paket enthält "
            "keine separate Lizenzdatei; die Angabe aus seinem Manifest steht oben.</p>"
        )
    return (
        f'<details data-package="{esc(name)}" data-version="{esc(version)}">'
        f"<summary>{esc(identity)} — {esc(licence or 'licence not declared')}</summary>"
        f"<p>{'<br>'.join(esc(line) for line in metadata)}</p>{notices}</details>"
    )


def cargo_packages(
    registry_root: Path, catalogue: dict[str, tuple[str, str]]
) -> list[str]:
    inventory = json.loads((ROOT / "data/inventory.json").read_text(encoding="utf-8"))
    source_dirs: dict[str, Path] = {}
    if registry_root.is_dir():
        for index in registry_root.iterdir():
            if not index.is_dir():
                continue
            for package in index.iterdir():
                if package.is_dir():
                    source_dirs.setdefault(package.name, package)

    packages: dict[tuple[str, str], dict[str, str]] = {
        (item["name"], item["version"]): item
        for item in inventory["external_dependencies"]
    }
    # The Tauri shell is deliberately a separate Cargo workspace. Its lockfile
    # is therefore an independent legal input, not a subset of the root
    # inventory. Registry packages have their licence metadata recovered from
    # the exact source directory below.
    tauri_lock = ROOT / "web/app/src-tauri/Cargo.lock"
    if tauri_lock.is_file():
        for item in tomllib.loads(readable(tauri_lock)).get("package", []):
            if str(item.get("source", "")).startswith("registry+"):
                packages.setdefault(
                    (str(item["name"]), str(item["version"])),
                    {"name": str(item["name"]), "version": str(item["version"]), "license": ""},
                )

    blocks: list[str] = []
    missing: list[str] = []
    for item in sorted(
        packages.values(), key=lambda p: (p["name"], p["version"])
    ):
        key = f'{item["name"]}-{item["version"]}'
        directory = source_dirs.get(key)
        authors: list[str] = []
        repository = ""
        declared_file: str | None = None
        licence = item.get("license") or ""
        if directory:
            manifest_path = directory / "Cargo.toml"
            if manifest_path.is_file():
                manifest = tomllib.loads(readable(manifest_path)).get("package", {})
                authors = [str(a) for a in manifest.get("authors", [])]
                repository = str(manifest.get("repository", ""))
                declared_file = manifest.get("license-file")
                licence = str(manifest.get("license", licence))
        else:
            missing.append(key)
        blocks.append(
            package_block(
                item["name"],
                item["version"],
                licence,
                authors,
                repository,
                notice_files(directory, declared_file) if directory else [],
                catalogue,
            )
        )
    if missing:
        raise SystemExit(
            "Cargo source cache is missing: " + ", ".join(missing[:12])
            + (" …" if len(missing) > 12 else "")
        )
    return blocks


def npm_packages(node_modules: Path, catalogue: dict[str, tuple[str, str]]) -> list[str]:
    lock = json.loads((ROOT / "web/app/package-lock.json").read_text(encoding="utf-8"))
    blocks: list[str] = []
    missing: list[str] = []
    for key, item in sorted(lock["packages"].items()):
        if not key.startswith("node_modules/") or item.get("dev") is True:
            continue
        name = key.removeprefix("node_modules/")
        directory = node_modules / name
        manifest_path = directory / "package.json"
        if not manifest_path.is_file():
            missing.append(name)
            continue
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        authors: list[str] = []
        author = manifest.get("author")
        if isinstance(author, str):
            authors.append(author)
        elif isinstance(author, dict) and author.get("name"):
            authors.append(str(author["name"]))
        for contributor in manifest.get("contributors", []) or []:
            if isinstance(contributor, str):
                authors.append(contributor)
            elif isinstance(contributor, dict) and contributor.get("name"):
                authors.append(str(contributor["name"]))
        repository_value = manifest.get("repository", "")
        if isinstance(repository_value, dict):
            repository = str(repository_value.get("url", ""))
        else:
            repository = str(repository_value)
        blocks.append(
            package_block(
                name,
                str(item.get("version", "")),
                str(item.get("license", manifest.get("license", ""))),
                authors,
                repository,
                notice_files(directory),
                catalogue,
            )
        )
    if missing:
        raise SystemExit("npm source tree is missing: " + ", ".join(missing))
    return blocks


def manual_block(
    title: str,
    lane: str,
    licence: str,
    files: list[Path],
    catalogue: dict[str, tuple[str, str]],
    *,
    attribution: str = "",
    upstreams: list[tuple[str, str]] | None = None,
    role: str = "",
) -> str:
    missing = [str(path) for path in files if not path.is_file()]
    if missing:
        raise SystemExit("required notice file is missing: " + ", ".join(missing))
    notices = notice_references(files, catalogue)
    metadata = [f"Distribution lane / Verteilungsweg: {lane}"]
    if role:
        metadata.append(f"Role in Kerotakis / Aufgabe in Kerotakis: {role}")
    if attribution:
        metadata.append(f"Authors/copyright / Urheber: {attribution}")
    metadata_html = "<br>".join(esc(line) for line in metadata)
    if upstreams:
        links = "; ".join(
            f'<a href="{esc(url)}">{esc(label)}</a>' for label, url in upstreams
        )
        metadata_html += f"<br>Upstream / Quelle: {links}"
    return (
        f'<details data-component="{esc(title)}"><summary>{esc(title)} — {esc(licence)}</summary>'
        f"<p>{metadata_html}</p>{notices}</details>"
    )


def generate(registry_root: Path, node_modules: Path, iphreeqc_notice: Path) -> str:
    about_sources = load_about_sources()
    about_problems = validate_about_sources(about_sources)
    if about_problems:
        raise SystemExit("scientific source manifest is invalid:\n" + "\n".join(about_problems))
    catalogue: dict[str, tuple[str, str]] = {}
    project = manual_block(
        "Kerotakis",
        "application",
        "AGPL-3.0-or-later with the section 7 app-store permission",
        [ROOT / "LICENSE", ROOT / "NOTICE"],
        catalogue,
        attribution="Copyright © 2026 Christian Ströbele and contributors",
        upstreams=[
            (
                "source repository / Quellrepository",
                "https://github.com/CrispStrobe/kerotakis",
            )
        ],
        role="the application and its project-authored source code",
    )
    shipped = [
        manual_block(
            "IPhreeqc / PHREEQC",
            "runtime",
            "USGS User Rights Notice",
            [iphreeqc_notice],
            catalogue,
            attribution=(
                "IPhreeqc by S.R. Charlton and D.L. Parkhurst; PHREEQC by "
                "D.L. Parkhurst and C.A.J. Appelo; U.S. Geological Survey"
            ),
            upstreams=[
                (
                    "original USGS distribution / USGS-Original",
                    "https://www.usgs.gov/software/phreeqc-version-3",
                ),
                (
                    "Kerotakis modification fork / Kerotakis-Änderungsfork",
                    "https://github.com/CrispStrobe/iphreeqc",
                ),
            ],
            role="aqueous equilibrium, speciation, minerals, gases and redox",
        ),
        manual_block(
            "MY-BASIC",
            "runtime",
            "MIT",
            [ROOT / "vendor/my-basic/LICENSE"],
            catalogue,
            attribution="Copyright © 2011–2026 Tony Wang",
            upstreams=[
                (
                    "MY-BASIC source / MY-BASIC-Quelle",
                    "https://github.com/paladin-t/my_basic",
                )
            ],
            role="PHREEQC BASIC programs and calculated values",
        ),
        manual_block(
            "NASA CEA",
            "runtime",
            "Apache-2.0",
            [ROOT / "vendor/nasa-cea/NOTICE.txt", ROOT / "vendor/nasa-cea/LICENSE.txt"],
            catalogue,
            attribution=(
                "Copyright © 2025 United States Government as represented by the "
                "Administrator of the National Aeronautics and Space Administration"
            ),
            upstreams=[
                (
                    "NASA CEA source / NASA-CEA-Quelle",
                    "https://github.com/nasa/cea",
                )
            ],
            role="NASA-9 gas and condensed-phase thermochemistry",
        ),
    ]
    rust = cargo_packages(registry_root, catalogue)
    npm = npm_packages(node_modules, catalogue)
    manual_inputs = {
        "project-license": ROOT / "LICENSE",
        "project-notice": ROOT / "NOTICE",
        "about-sources": ABOUT_SOURCES,
        "iphreeqc-notice": iphreeqc_notice,
        "my-basic-license": ROOT / "vendor/my-basic/LICENSE",
        "nasa-cea-notice": ROOT / "vendor/nasa-cea/NOTICE.txt",
        "nasa-cea-license": ROOT / "vendor/nasa-cea/LICENSE.txt",
    }
    manual_hashes = "\n".join(
        f'<meta name="kerotakis-{name}-sha256" content="{sha256(path)}">'
        for name, path in manual_inputs.items()
    )
    notice_texts = "".join(
        f'<section id="notice-{digest}"><h3>{esc(name)} — SHA-256 {digest}</h3>'
        f"<pre>{esc(body)}</pre></section>"
        for digest, (name, body) in catalogue.items()
    )
    cargo_lock = ROOT / "web/app/src-tauri/Cargo.lock"
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<meta name="kerotakis-rust-inventory-sha256" content="{sha256(ROOT / 'data/inventory.json')}">
<meta name="kerotakis-tauri-lock-sha256" content="{sha256(cargo_lock)}">
<meta name="kerotakis-npm-lock-sha256" content="{sha256(ROOT / 'web/app/package-lock.json')}">
{manual_hashes}
<title>Kerotakis open-source licences / Open-Source-Lizenzen</title>
<style>
:root{{color-scheme:light dark;font-family:system-ui,sans-serif}}body{{max-width:76rem;margin:auto;padding:1.25rem;line-height:1.45}}
h1,h2{{line-height:1.15}}details{{border:1px solid #7894aa;border-radius:.65rem;margin:.55rem 0;padding:.65rem}}
summary{{cursor:pointer;font-weight:700}}pre{{white-space:pre-wrap;overflow-wrap:anywhere;background:#0001;padding:.75rem;border-radius:.4rem}}
.missing{{border-left:.25rem solid #c97500;padding-left:.65rem}}a{{color:inherit}}
</style></head><body>
<h1>Kerotakis open-source licences / Open-Source-Lizenzen</h1>
<p lang="en">This document is bundled with the app. It records the package versions used by the audited source tree and reproduces every available licence or notice file from those packages. A manifest declaration is shown explicitly where an upstream package contains no separate licence file.</p>
<p lang="de">Dieses Dokument ist in der App enthalten. Es nennt die im geprüften Quellbaum verwendeten Paketversionen und gibt jede dort verfügbare Lizenz- oder Hinweisedatei wieder. Wenn ein Upstream-Paket keine separate Lizenzdatei enthält, wird die Angabe aus seinem Manifest ausdrücklich angezeigt.</p>
<section id="kerotakis-license"><h2>Kerotakis licence and notice / Kerotakis-Lizenz und Hinweise</h2>{project}</section>
<h2>Vendored runtime components / Eingebundene Laufzeitkomponenten</h2>{''.join(shipped)}
{scientific_sources_section(about_sources)}
<h2>Rust dependency inventory / Rust-Abhängigkeiten ({len(rust)})</h2>{''.join(rust)}
<h2>Web runtime dependency inventory / Web-Laufzeitabhängigkeiten ({len(npm)})</h2>{''.join(npm)}
<h2>Licence and notice texts / Lizenz- und Hinweistexte ({len(catalogue)})</h2>{notice_texts}
</body></html>"""


def main() -> None:
    parser = argparse.ArgumentParser()
    default_cargo = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
    parser.add_argument("--cargo-registry-root", type=Path, default=default_cargo)
    parser.add_argument("--node-modules", type=Path, default=ROOT / "web/app/node_modules")
    # The tracked upstream copy, not the build-time one. IPhreeqc's CMake
    # copies phreeqc3-doc/NOTICE.TXT to doc/NOTICE byte-for-byte; only the
    # former exists in a checkout that has not built the engine, so reading
    # it keeps this generator runnable from a bare clone.
    parser.add_argument(
        "--iphreeqc-notice", type=Path, default=ROOT / "vendor/iphreeqc/phreeqc3-doc/NOTICE.TXT"
    )
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    generated = generate(args.cargo_registry_root, args.node_modules, args.iphreeqc_notice)
    if args.check:
        if not OUT.is_file() or OUT.read_text(encoding="utf-8") != generated:
            raise SystemExit("third-party licence bundle is stale; run tools/third-party-licenses.py")
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(generated, encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
