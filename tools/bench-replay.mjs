// Node bindings exercise the same portable Lab as the offline browser.
// Include serialization and JSON parsing in this client-facing measurement.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import assert from "node:assert/strict";

const { Lab } = createRequire(import.meta.url)(resolve(process.argv[2], "kerotakis_wasm.js"));
const workloads = JSON.parse(readFileSync(new URL("./bench-workloads.json", import.meta.url), "utf8"));
for (const [name, { setup, repeat, count }] of Object.entries(workloads)) {
    const script = [setup, ...Array(count).fill(repeat)].join("\n");
    const samples = [];
    for (let i = 0; i <= 11; i++) {
        const start = performance.now();
        const lab = new Lab();
        try {
            const { steps } = JSON.parse(lab.runScript(script));
            const elapsed = performance.now() - start;
            assert.equal(steps.length, script.split("\n").length);
            assert.ok(!steps.some(s => s.events.some(e => ["solver_failed", "safety_veto"].includes(e.event))));
            if (i) samples.push(elapsed);
        } finally {
            lab.free();
        }
    }
    samples.sort((a, b) => a - b);
    console.log(JSON.stringify({ name, median_ms: samples[5], max_ms: samples.at(-1) }));
}
