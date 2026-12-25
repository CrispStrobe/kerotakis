// The browser bench and the desktop bench must tell a script the same way.
//
// `test-wasm-bridge.mjs` compares one salt solution. These scripts reach what
// it does not: each database, the solvers that run around the aqueous one,
// ice under a flame, and definitions that must not leak from one solve into
// the next.
//
// Usage:
//   node tools/test-browser-parity.mjs <bindgen-nodejs-dir> <iphreeqc-build-dir> <kero>
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { openLab } from "../web/kerotakis.mjs";

const [outDir, engineDir, kero] = process.argv.slice(2);
if (!outDir || !engineDir || !kero) {
    console.error("usage: node test-browser-parity.mjs <bindgen-dir> <iphreeqc-dir> <kero>");
    process.exit(2);
}

const SCRIPTS = {
    "sit: cobalt chloride in strong acid": "add v1 water 50mL\nadd v1 HCl 0.4mol\nadd v1 CoCl2 0.005mol",
    "pitzer: brine and washing soda": "add v1 water 100mL\nadd v1 NaCl 25g\nadd v1 Na2CO3 5g",
    "minteq: vinegar and soda": "add v1 water 100mL\nadd v1 white_vinegar_5_percent 20mL\nadd v1 NaHCO3 2g",
    "wateq4f: lime water": "add v1 water 100mL\nadd v1 Ca(OH)2 1g",
    "corrosion reads this step's solution": "add v1 water 100mL\nadd v1 Cu(NO3)2 0.05mol\nelectrolyse v1 0.5A 193s",
    "ice melts before anything boils": "add v1 water 50mL\nadd v1 KNO3 5g\ncool v1 26kJ\nheat v1 26kJ",
    "a heat pack melts, waits and is seeded":
        "add v1 NaCH3COO·3H2O 50g\nheat v1 18kJ\nwait 2h\nadd v1 NaCH3COO·3H2O 0.1g\nwait 20min",
    "hot saltpetre left to stand": "add v1 water 100mL\nadd v1 KNO3 60g\nheat v1 35kJ\nwait 5h",
    "zinc in acid": "add v1 water 100mL\nadd v1 HCl 0.05mol\nadd v1 Zn 1g\nwait 10min",
    "permanganate, then iron again":
        "add v1 water 100mL\nadd v1 H2SO4 0.02mol\nadd v1 KMnO4 0.001mol\nadd v1 FeSO4 0.004mol\nadd v1 FeSO4 0.004mol",
};

const require = createRequire(import.meta.url);
const { Lab } = require(resolve(outDir, "kerotakis_wasm.js"));
const createIPhreeqc = (await import(resolve(engineDir, "iphreeqc.mjs"))).default;

/// The desktop also writes net ionic equations and vessel tables, and names
/// its solver without the browser's suffix.
const told = (text) => text
    .split("\n")
    .map((line) => line.replace(" (shipped results)", "").trim())
    .filter((line) => /^(v\d+: |⚠|v\d+ \w)/.test(line) && !line.includes("net ionic"));

const scratch = mkdtempSync(join(tmpdir(), "kero-parity-"));
let failures = 0;
for (const [name, script] of Object.entries(SCRIPTS)) {
    const file = join(scratch, "script.lab");
    writeFileSync(file, script + "\n");
    const native = spawnSync(resolve(kero), ["run", file], { encoding: "utf8" });
    const lab = await openLab(Lab, {
        createIPhreeqc,
        loadDatabase: async (db) =>
            readFileSync(resolve("vendor/iphreeqc/database", db), "latin1"),
    });
    const doc = JSON.parse(lab.runScript(script + "\n"));
    const browser = told((doc.steps ?? []).flatMap((step) => step.rendered ?? []).join("\n"));
    const desktop = told(native.stdout);
    const onlyDesktop = desktop.filter((line) => !browser.includes(line));
    const onlyBrowser = browser.filter((line) => !desktop.includes(line));
    if (native.status === 0 && desktop.length > 0 && !onlyDesktop.length && !onlyBrowser.length) {
        console.log(`ok   ${name}`);
        continue;
    }
    failures++;
    console.error(`FAIL ${name} (kero exit ${native.status}) ${native.stderr}`);
    for (const line of onlyDesktop) console.error(`  desktop: ${line}`);
    for (const line of onlyBrowser) console.error(`  browser: ${line}`);
}
rmSync(scratch, { recursive: true });
process.exit(failures ? 1 : 0);
