import test from "node:test";
import assert from "node:assert/strict";
import { PhreeqcPool, openLab } from "./kerotakis.mjs";

function nativeDouble() {
    const loaded = [];
    const runs = [];
    let nextId = 0;
    return {
        loaded, runs,
        module: {
            HEAPU8: new Uint8Array(8),
            cwrap(name) {
                return (...args) => {
                    if (name === "CreateIPhreeqc") return nextId++;
                    if (name === "LoadDatabaseString") loaded.push(args);
                    if (name === "RunString") runs.push(args);
                    return 0;
                };
            },
        },
    };
}

test("prepared databases and pinned definitions use isolated engine instances", async () => {
    const native = nativeDouble();
    const prepared = [];
    const pool = await PhreeqcPool.create(
        async () => native.module,
        async () => { throw new Error("must not load raw upstream database"); },
        (tag) => { prepared.push(tag); return `prepared:${tag}`; },
    );
    assert.equal(prepared.length, 4);
    assert.equal(native.loaded.length, 3);
    const ordinary = "SOLUTION 1\nEND\n";
    const pinned = "SOLUTION_SPECIES\nFe+2 = Fe+3 + e-\n log_k 50\nEND\n";
    pool.solve("wateq4f", ordinary);
    pool.solve("wateq4f", pinned);
    pool.solve("wateq4f", ordinary);
    const computations = native.runs.filter(([, input]) => !input.startsWith("DELETE"));
    assert.equal(computations.length, 3);
    assert.equal(computations[0][0], computations[2][0]);
    assert.notEqual(computations[0][0], computations[1][0]);
});

test("a database is loaded when first needed, and an unknown one is refused", async () => {
    const native = nativeDouble();
    const pool = await PhreeqcPool.create(
        async () => native.module, undefined, (tag) => `prepared:${tag}`,
    );
    const texts = () => native.loaded.map(([, text]) => text);
    assert.ok(!texts().includes("prepared:sit"));
    pool.solve("sit", "SOLUTION 1\nEND\n");
    pool.solve("sit", "SOLUTION 1\nEND\n");
    assert.equal(texts().filter((text) => text === "prepared:sit").length, 1);
    assert.throws(() => pool.solve("llnl", "SOLUTION 1\nEND\n"), /no database llnl/);
});

test("water held back from oxidising stays out of the other solves", async () => {
    const native = nativeDouble();
    const pool = await PhreeqcPool.create(
        async () => native.module, undefined, (tag) => tag,
    );
    pool.solve("wateq4f", "SOLUTION_SPECIES\n Fe+2 = Fe+3 + e-\nEND\n");
    pool.solve("wateq4f",
        "SOLUTION_SPECIES\n 2 H2O = O2 + 4 H+ + 4 e-\n log_k -300 # water oxidation held\nEND\n");
    const ids = native.runs.filter(([, input]) => !input.startsWith("DELETE")).map(([id]) => id);
    assert.notEqual(ids[0], ids[1]);
});

test("pins of one solve never reach another with other pins", async () => {
    const native = nativeDouble();
    const pool = await PhreeqcPool.create(
        async () => native.module, undefined, (tag) => tag,
    );
    const pins = (k) => `SOLUTION_SPECIES\n    Fe+2 = Fe+3 + e-\n    log_k ${k}\nSOLUTION 1\nEND\n`;
    const manganese = "SOLUTION_SPECIES\n    Mn+2 = Mn+3 + e-\n    log_k -50\nSOLUTION 1\nEND\n";
    for (const input of [pins(1), manganese, pins(1)]) pool.solve("wateq4f", input);
    const ids = native.runs.filter(([, input]) => !input.startsWith("DELETE")).map(([id]) => id);
    assert.equal(ids[0], ids[2]);
    assert.notEqual(ids[0], ids[1]);
    // The number of instances stays bounded, and one taken over is reloaded.
    for (let k = 2; k < 30; k++) pool.solve("wateq4f", pins(k));
    assert.equal(pool.redefined.size, 8);
    const loads = native.loaded.length;
    pool.solve("wateq4f", manganese);
    assert.equal(native.loaded.length, loads + 1);
    assert.equal(new Set(native.loaded.map(([id]) => id)).size, 3 + 8);
});

test("a vessel with two liquids has engines of its own", async () => {
    const native = nativeDouble();
    const pool = await PhreeqcPool.create(
        async () => native.module, undefined, (tag) => tag,
    );
    const pinned = "SOLUTION_SPECIES\n Fe+2 = Fe+3 + e-\nEND\n";
    const layers = "SOLUTION_SPECIES # beside an organic layer\n H(Phenolate) = (Phenolate)H\n";
    pool.solve("minteq.v4", "SOLUTION 1\nEND\n");
    pool.solve("minteq.v4", pinned);
    pool.solve("minteq.v4", `${layers}END\n`);
    pool.solve("minteq.v4", layers + pinned);
    const ids = native.runs.filter(([, input]) => !input.startsWith("DELETE")).map(([id]) => id);
    assert.equal(new Set(ids).size, 4);
});

test("openLab obtains the namespace from the Rust host", async () => {
    const native = nativeDouble();
    class Lab {
        aqueousDatabase(tag) { return `rust:${tag}`; }
        setSolver(callback) { this.solve = callback; }
    }
    const lab = await openLab(Lab, { createIPhreeqc: async () => native.module });
    assert.ok(native.loaded.every(([, text]) => text.startsWith("rust:")));
    assert.deepEqual(JSON.parse(lab.solve("wateq4f", "SOLUTION 1\nEND")), {
        selected: [], report: "",
    });
});
