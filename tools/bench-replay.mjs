// Exercise the portable Lab with the same pre-warmed states as a guided lesson.
// Include serialization and JSON parsing in this client-facing measurement.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import assert from "node:assert/strict";

const { Lab } = createRequire(import.meta.url)(resolve(process.argv[2], "kerotakis_wasm.js"));
const kero = resolve(process.argv[3] ?? "target/release/kero");
const workloads = JSON.parse(readFileSync(new URL("./bench-workloads.json", import.meta.url), "utf8"));
const scripts = Object.entries(workloads).map(([name, { setup, repeat, count }]) =>
    [name, [setup, ...Array(count).fill(repeat)].join("\n")]);

// A cache-only Lab must decline an unseen mixture. Generate exactly the states
// we need before timing and retain the scripts and cache alongside the bindings.
const directory = mkdtempSync(resolve(process.argv[2], "replay-"));
const files = scripts.map(([name, script]) => {
    const file = resolve(directory, name + ".lab");
    writeFileSync(file, script + "\n");
    return file;
});
const cache = resolve(directory, "results.postcard");
execFileSync(kero, ["prewarm", ...files, "-o", cache], { stdio: ["ignore", 2, 2] });
const results = readFileSync(cache);
console.error("Cache SHA-256", createHash("sha256").update(results).digest("hex"));

for (const [name, script] of scripts) {
    const samples = [];
    const lab = new Lab();
    try {
        assert.ok(lab.loadResults(results) > 0, "no native results loaded");
        for (let i = 0; i <= 11; i++) {
            lab.reset();
            const start = performance.now();
            const { steps } = JSON.parse(lab.runScript(script));
            const elapsed = performance.now() - start;
            assert.equal(steps.length, script.split("\n").length);
            for (const step of steps) {
                const failure = step.events.find(e => ["solver_failed", "safety_veto"].includes(e.event));
                assert.equal(failure, undefined, name + " line " + step.source_line + ": " + JSON.stringify(failure));
            }
            if (i) samples.push(elapsed);
        }
    } finally {
        lab.free();
    }
    samples.sort((a, b) => a - b);
    console.log(JSON.stringify({ name, median_ms: samples[5], max_ms: samples.at(-1) }));
}
