/** The credits screen says what NOTICE says.
 *
 * NOTICE is the legal source of truth for what this app embeds. The About
 * dialog is the only place a reader will ever see that list, and a
 * hand-kept copy of it would drift — silently, because nobody diffs a
 * credits screen against a licence file.
 *
 * So the dialog reads a generated file, and this fails when regenerating
 * would change it. Adding a component to NOTICE and forgetting the dialog
 * is a red test rather than a quiet omission.
 */
import { describe, expect, it } from "vitest";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { COPYRIGHT, NOTICE_SECTIONS, THIRD_PARTY_LICENSES } from "./about";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");

describe("the About dialog's third-party list", () => {
  it("is current with NOTICE", () => {
    // The generator exits non-zero when the committed file is stale, and
    // prints the command that fixes it.
    expect(() =>
      execFileSync("node", [join(ROOT, "tools/about-notice.mjs")], { cwd: ROOT }),
    ).not.toThrow();
  });

  it("carries every component NOTICE lists", () => {
    // Counted from NOTICE directly rather than from the generated file:
    // a generator that silently dropped a section would otherwise agree
    // with itself.
    const notice = readFileSync(join(ROOT, "NOTICE"), "utf8");
    const bullets = notice.split("\n").filter((l) => l.startsWith("- ")).length;
    const shown = NOTICE_SECTIONS.reduce((n, s) => n + s.entries.length, 0);
    expect(shown).toBe(bullets);
  });

  it("names the things a reader would look for", () => {
    const all = NOTICE_SECTIONS.flatMap((s) => s.entries).join("\n");
    // IPhreeqc is the one that does the chemistry, and its licence is the
    // unusual one — a USGS notice rather than an SPDX identifier.
    expect(all).toContain("IPhreeqc");
    expect(all).toContain("USGS User Rights Notice");
    for (const name of ["MY-BASIC", "NASA CEA", "diffsol", "chematic", "Svelte"]) {
      expect(all).toContain(name);
    }
    expect(all).not.toContain("CoolProp");
    expect(all).not.toContain("xtb / CREST");
  });

  it("identifies the copyright holder and bundled licence document", () => {
    expect(COPYRIGHT).toContain("Christian Ströbele");
    expect(THIRD_PARTY_LICENSES).toContain("legal/third-party-licenses.html");
  });

  it("bundles every locked runtime dependency and principal vendored notice", () => {
    const bundled = readFileSync(
      join(ROOT, "web/app/public/legal/third-party-licenses.html"),
      "utf8",
    );
    const packageKeys = new Set(
      [...bundled.matchAll(/data-package="([^"]+)" data-version="([^"]+)"/g)].map(
        ([, name, version]) => `${name}@${version}`,
      ),
    );
    const inventory = JSON.parse(readFileSync(join(ROOT, "data/inventory.json"), "utf8"));
    for (const item of inventory.external_dependencies) {
      expect(packageKeys.has(`${item.name}@${item.version}`)).toBe(true);
    }

    const npmLock = JSON.parse(readFileSync(join(ROOT, "web/app/package-lock.json"), "utf8"));
    for (const [path, item] of Object.entries<any>(npmLock.packages)) {
      if (!path.startsWith("node_modules/") || item.dev === true) continue;
      const name = path.replace(/^node_modules\//, "");
      expect(packageKeys.has(`${name}@${item.version}`)).toBe(true);
    }

    const tauriLock = readFileSync(join(ROOT, "web/app/src-tauri/Cargo.lock"), "utf8");
    for (const block of tauriLock.split("[[package]]").slice(1)) {
      if (!/^\s*source = "registry\+/m.test(block)) continue;
      const name = block.match(/^name = "([^"]+)"/m)?.[1];
      const version = block.match(/^version = "([^"]+)"/m)?.[1];
      expect(name && version && packageKeys.has(`${name}@${version}`)).toBe(true);
    }

    for (const component of ["IPhreeqc / PHREEQC", "MY-BASIC", "NASA CEA"]) {
      expect(bundled).toContain(`data-component="${component}"`);
    }
  });

  it("records the exact dependency inputs used to generate the bundle", () => {
    const bundled = readFileSync(
      join(ROOT, "web/app/public/legal/third-party-licenses.html"),
      "utf8",
    );
    for (const [marker, path] of [
      ["rust-inventory", "data/inventory.json"],
      ["tauri-lock", "web/app/src-tauri/Cargo.lock"],
      ["npm-lock", "web/app/package-lock.json"],
      ["project-license", "LICENSE"],
      ["project-notice", "NOTICE"],
      ["about-sources", "provenance/about-sources.toml"],
      // The USGS notice is hashed at its TRACKED location. The IPhreeqc
      // build copies the same bytes to vendor/iphreeqc/doc/NOTICE (see
      // vendor/iphreeqc/doc/CMakeLists.txt), so at the pinned submodule
      // commit that copy does not exist until the engine has been built,
      // and this suite must pass without building the engine. Same file,
      // same sha256, no build dependency — but it does live inside the
      // `vendor/iphreeqc` submodule, so the job running this suite checks
      // submodules out. `npm ci` alone is not enough.
      ["iphreeqc-notice", "vendor/iphreeqc/phreeqc3-doc/NOTICE.TXT"],
      ["my-basic-license", "vendor/my-basic/LICENSE"],
      ["nasa-cea-notice", "vendor/nasa-cea/NOTICE.txt"],
      ["nasa-cea-license", "vendor/nasa-cea/LICENSE.txt"],
    ] as const) {
      const hash = createHash("sha256").update(readFileSync(join(ROOT, path))).digest("hex");
      expect(bundled).toContain(`name="kerotakis-${marker}-sha256" content="${hash}"`);
    }
    expect(bundled).toContain('id="kerotakis-license"');
    expect(bundled).toContain('data-component="Kerotakis"');
  });

  it("names the principal upstream authors, roles and sources", () => {
    const bundled = readFileSync(
      join(ROOT, "web/app/public/legal/third-party-licenses.html"),
      "utf8",
    );
    for (const expected of [
      "S.R. Charlton and D.L. Parkhurst",
      "D.L. Parkhurst and C.A.J. Appelo",
      "Copyright © 2011–2026 Tony Wang",
      "Administrator of the National Aeronautics and Space Administration",
      "https://github.com/CrispStrobe/iphreeqc",
      "https://github.com/paladin-t/my_basic",
      "https://github.com/nasa/cea",
      "Role in Kerotakis / Aufgabe in Kerotakis",
    ]) {
      expect(bundled).toContain(expected);
    }
  });


  it("names every shipped scientific model and data source and marks editorial data", () => {
    const bundled = readFileSync(
      join(ROOT, "web/app/public/legal/third-party-licenses.html"),
      "utf8",
    );
    const start = bundled.indexOf('<section id="scientific-sources">');
    const end = bundled.indexOf("</section>", start);
    expect(start).toBeGreaterThanOrEqual(0);
    expect(end).toBeGreaterThan(start);
    const section = bundled.slice(start, end);
    expect(section).toContain(
      "Scientific models and data sources / Wissenschaftliche Modelle und Datenquellen",
    );
    expect(section).toContain("Bounded editorial teaching constants and rules are project-authored");
    for (const expected of [
      "Use in Kerotakis:",
      "Verwendung in Kerotakis:",
      "Changes and limits:",
      "Änderungen und Grenzen:",
      "Terms / Bedingungen:",
      "Attribution / Urheber:",
      "Licence / Lizenz:",
      'data-scientific-source="iphreeqc-phreeqc"',
      'data-scientific-source="usgs-phreeqc-databases"',
      'data-scientific-source="my-basic"',
      'data-scientific-source="nasa-cea"',
      'data-scientific-source="diffsol"',
      'data-scientific-source="chematic"',
      'data-scientific-source="usbm-ic9429"',
      'data-scientific-source="sander-2023-hbr"',
      'data-scientific-source="goldberg-parker-1985-so2"',
      'data-scientific-source="uscg-chris"',
      'data-scientific-source="van-ede-2024"',
      'data-scientific-source="usda-fooddata-central"',
      'data-scientific-source="sander-2015-henry"',
      'data-scientific-source="mpi-mainz-uv-vis-atlas"',
      'data-scientific-source="usgs-robie-hemingway-1995"',
      'data-scientific-source="nbs-thermochemical-tables"',
      'data-scientific-source="kerotakis-editorial-data"',
      "https://creativecommons.org/licenses/by/4.0/",
      "https://creativecommons.org/licenses/by/3.0/",
      "https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits",
      "https://fdc.nal.usda.gov/api-guide/",
    ]) {
      expect(section).toContain(expected);
    }
    for (const excluded of ["ChEBI", "PubChem", "CAMEO Chemicals", "SUNDIALS", "Han et al."]) {
      expect(section).not.toContain(excluded);
    }
  });

  it("names the reviewed corpus B and public-domain sources in NOTICE", () => {
    const all = NOTICE_SECTIONS.flatMap((s) => s.entries).join("\n");
    for (const expected of [
      "Goldberg and V. B. Parker",
      "USDA FoodData Central",
      "CC0 1.0",
      "Sander (2015)",
      "Creative Commons Attribution 3.0",
      "MPI-Mainz UV/VIS Spectral Atlas",
      "Robie and B. S. Hemingway",
      "docs/corpus-b-t1-t7-provenance.md",
      "project-authored Kerotakis data licensed CC BY 4.0",
    ]) {
      expect(all).toContain(expected);
    }
  });

  it("puts the AGPL notice in the interactive UI in both languages", () => {
    const dialog = readFileSync(
      join(ROOT, "web/app/src/lib/components/AboutDialog.svelte"),
      "utf8",
    );
    const de = readFileSync(join(ROOT, "web/app/src/locales/de.json"), "utf8");
    for (const phrase of ["no warranty", "use, share and modify", "corresponding source"]) {
      expect(dialog).toContain(phrase);
    }
    for (const phrase of ["ohne Gewährleistung", "teilen und verändern", "zugehörigen Quellcode"]) {
      expect(de).toContain(phrase);
    }
  });

  it("keeps all shipped privacy documents honest about the macOS entitlement", () => {
    const en = readFileSync(join(ROOT, "web/privacy.html"), "utf8");
    const de = readFileSync(join(ROOT, "web/privacy.de.html"), "utf8");
    const fr = readFileSync(join(ROOT, "web/privacy.fr.html"), "utf8");
    expect(en).toContain("com.apple.security.network.client");
    expect(de).toContain("com.apple.security.network.client");
    expect(fr).toContain("com.apple.security.network.client");
    expect(de).not.toContain("besitzt nicht einmal eine Netzwerkberechtigung");
  });

  it("does not invent licences the file never claims", () => {
    // An earlier generator split each bullet into {name, licence} and got
    // "Apache-2.0" wrong, called serde a licence, and turned two prose
    // paragraphs into components. Entries are verbatim now; this pins that.
    const notice = readFileSync(join(ROOT, "NOTICE"), "utf8").replace(/\s+/g, " ");
    for (const entry of NOTICE_SECTIONS.flatMap((s) => s.entries)) {
      expect(notice).toContain(entry.replace(/\s+/g, " "));
    }
  });
});
