// GUI-001: the EngineHost protocol conformance suite, wasm-host half.
//
// crates/kerotakis-cli/tests/protocol_conformance.rs pins the step/event/
// scene shapes through the CLI's --json stream; this runs the SAME
// structural assertions against the wasm Lab — the two hosts must expose
// one shape, and a drift between them fails here before a client sees it.
//
// Usage: node tools/test-protocol-conformance.mjs <bindgen-out-dir>
// (nodejs-target wasm-bindgen output; runs the whole lessons/ corpus,
// shipped-results bench — shapes do not depend on the live engine.)

import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const [outDir, resultsPath] = process.argv.slice(2);
if (!outDir) {
    console.error("usage: node test-protocol-conformance.mjs <bindgen-out-dir> [results.postcard]");
    process.exit(2);
}
const require = createRequire(import.meta.url);
const { Lab } = require(resolve(outDir, "kerotakis_wasm.js"));

let checks = 0;
let failures = 0;
const fail = (context, what) => {
    console.error(`FAIL ${context}: ${what}`);
    failures++;
};

const VESSEL_KEYS = [
    "id", "label", "solids", "bubbling", "boundary",
    "temperature_k", "pressure_pa", "elapsed_s", "words", "badges",
];
const LIQUID_KEYS = ["volume_l", "srgb", "colour_word", "cloudiness", "path_length_cm"];
const SOLID_KEYS = ["species", "name", "moles", "srgb", "colour_word", "metallic"];

function assertScene(scene, context) {
    checks++;
    if (scene?.scene !== 1) return fail(context, "scene version is not 1");
    if (!Array.isArray(scene.vessels)) return fail(context, "scene.vessels not an array");
    for (const v of scene.vessels) {
        for (const key of VESSEL_KEYS) {
            if (v[key] === undefined) fail(context, `vessel.${key} missing`);
        }
        if (typeof v.words !== "string" || v.words.length === 0) {
            fail(context, "vessel.words empty");
        }
        if (v.liquid) {
            for (const key of LIQUID_KEYS) {
                if (v.liquid[key] === undefined) fail(context, `liquid.${key} missing`);
            }
            if (!Array.isArray(v.liquid.srgb) || v.liquid.srgb.length !== 3) {
                fail(context, "liquid.srgb not [r,g,b]");
            }
        }
        for (const s of v.solids ?? []) {
            for (const key of SOLID_KEYS) {
                if (s[key] === undefined) fail(context, `solid.${key} missing`);
            }
        }
        // Layers (GUI-058): bottom-first phase split; volumes must sum
        // to the liquid, or the drawn split lies about the computed one.
        if (v.layers !== undefined) {
            checks++;
            if (!Array.isArray(v.layers) || v.layers.length === 0) {
                fail(context, "layers present but not a non-empty array");
            } else {
                for (const l of v.layers) {
                    for (const key of ["species", "name", "volume_l", "srgb", "colour_word"]) {
                        if (l[key] === undefined) fail(context, `layer.${key} missing`);
                    }
                }
                const sum = v.layers.reduce((s, l) => s + l.volume_l, 0);
                if (v.liquid && Math.abs(sum - v.liquid.volume_l) > 1e-9) {
                    fail(context, `layer volumes ${sum} != liquid ${v.liquid.volume_l}`);
                }
            }
        }
        for (const b of v.badges ?? []) {
            for (const key of ["key", "value", "confidence"]) {
                if (b[key] === undefined) fail(context, `badge.${key} missing`);
            }
        }
    }
}

const lessons = readdirSync("lessons")
    .filter((f) => f.endsWith(".lab"))
    .sort();

for (const file of lessons) {
    const lab = new Lab();
    const text = readFileSync(resolve("lessons", file), "utf8");
    let lineno = 0;
    for (const raw of text.split("\n")) {
        lineno += 1;
        const line = raw.trim();
        if (!line || line.startsWith("#")) continue;
        const context = `${file}:${lineno}`;
        let doc;
        try {
            doc = JSON.parse(lab.runScript(line));
        } catch (e) {
            // A refusal or an engineless miss is a legitimate outcome; shape
            // conformance only asserts on what the host DOES return.
            continue;
        }
        checks++;
        if (!Array.isArray(doc.steps)) {
            fail(context, "runScript result lacks steps[]");
            continue;
        }
        for (const step of doc.steps) {
            checks++;
            if (typeof step.operator?.op !== "string") fail(context, "operator untagged");
            if (!Array.isArray(step.events)) fail(context, "events not an array");
            for (const event of step.events) {
                if (typeof event.event !== "string") {
                    fail(context, `event without tag: ${JSON.stringify(event)}`);
                }
            }
            if (!Array.isArray(step.rendered)) fail(context, "rendered not an array");
        }
        if (doc.scene !== undefined) assertScene(doc.scene, context);
    }
    // The standalone scene call conforms too.
    assertScene(JSON.parse(lab.scene()), `${file}: standalone scene`);
    // And parse never mutates: state before === after.
    const before = lab.state();
    lab.parse("add v1 water 100mL");
    lab.parse("utter nonsense &&&");
    checks++;
    if (lab.state() !== before) fail(file, "parse mutated the bench");
}

// --- snapshot / restore (O(1) undo) --------------------------------------
// A snapshot taken mid-session, restored after further work, must give
// back the exact state it captured — restore is replay's equal, or undo
// silently lies.
{
    const lab = new Lab();
    lab.runScript("new\nadd v1 water 100mL\nadd v1 NaCl 1g");
    const snap = lab.snapshot();
    const stateAt = lab.state();
    lab.runScript("add v1 KMnO4 1pinch\nnew flask");
    checks++;
    if (lab.state() === stateAt) fail("snapshot", "further work did not change state (test is vacuous)");
    lab.restore(snap);
    checks++;
    if (lab.state() !== stateAt) fail("restore", "restored state differs from the captured one");
    checks++;
    let refused = false;
    try { lab.restore("{ not json"); } catch { refused = true; }
    if (!refused) fail("restore", "a garbage snapshot must refuse, not corrupt the bench");
    // And the bench still works after the refusal.
    lab.runScript("add v1 water 10mL");
    console.log("snapshot/restore: round-trip exact, garbage refused");
}

// --- suggest (GUI-140) ----------------------------------------------------
// The engine tries additions on a copy; the bench itself must not move.
{
    const lab = new Lab();
    lab.runScript("add v1 water 100mL");
    const before = lab.state();
    for (let index = 0; ; index++) {
        const reply = JSON.parse(lab.suggest(0, index));
        if (reply.done) break;
        checks++;
        const offer = reply.suggestion;
        if (offer && !(offer.key && offer.line.startsWith("add v1 ") && offer.effects.length > 0)) {
            fail("suggest", `malformed offer ${JSON.stringify(offer)}`);
        }
        if (index > 200) { fail("suggest", "the menu never ends"); break; }
    }
    checks++;
    if (lab.state() !== before) fail("suggest", "a suggestion moved the bench");
    // The app offers only what its shelf carries, so a bottle missing from
    // the engine's list would drop a starter without a word.
    const shelf = new Set(JSON.parse(lab.species()).map((s) => s.key));
    const read = (name) => JSON.parse(readFileSync(new URL(`../web/app/src/lib/${name}`, import.meta.url), "utf8"));
    const wanted = [
        ...read("everyday.json"),
        ...read("starters.json").flatMap((s) => s.lines.map((line) => line.split(" ")[2])),
    ];
    for (const key of wanted) {
        checks++;
        if (!shelf.has(key)) fail("suggest", `the shelf has no ${key}`);
    }
    console.log("suggest: tried on a copy, bench unmoved");
}

// --- Prepare .lab files without changing the open bench ------------------
{
    const lab = new Lab();
    lab.runScript("new\nnew");
    const snapshot = lab.snapshot();
    let rejected = false;
    try { lab.prepareScript("register lv3\nnew\ninvalid-verb"); } catch { rejected = true; }
    checks++;
    if (!rejected || lab.snapshot() !== snapshot) {
        fail("prepareScript", "invalid input must leave the open bench intact");
    }
    const prepared = JSON.parse(lab.prepareScript("register lv2\nnew"));
    checks++;
    if (lab.snapshot() !== snapshot || prepared.register !== "lv2"
        || prepared.steps[0]?.source_line !== 2 || prepared.scene.vessels.length !== 2) {
        fail("prepareScript", "preparation must start on an empty bench without installing it");
    }
    lab.restore(prepared.snapshot, prepared.register);
    checks++;
    if (JSON.parse(lab.state()).vessels.length !== 2) {
        fail("prepareScript", "restore must install the prepared bench");
    }
}

// --- hello carries the pack inventory (WEB-003) --------------------------
{
    const lab = new Lab();
    const meta = JSON.parse(lab.meta());
    checks++;
    if (!Array.isArray(meta.packs) || meta.packs.length < 5) {
        fail("packs", `hello meta must list the pack inventory, got ${JSON.stringify(meta.packs)}`);
    } else {
        for (const p of meta.packs) {
            checks++;
            if (typeof p.pack_id !== "string" || typeof p.licence !== "string" || p.licence.length === 0
                || typeof p.required !== "boolean") {
                fail("packs", `malformed manifest: ${JSON.stringify(p)}`);
            }
        }
        checks++;
        if (!meta.packs.some((p) => p.required)) {
            fail("packs", "no pack is marked required — core-aqueous must be");
        }
        console.log(`packs: ${meta.packs.length} in the inventory, licences declared`);
    }
}

// --- load_pack (DATA-010): the species-breadth unlock --------------------
// A pack built here in node (magic + version + sha256 + JSON payload,
// same format as kero pack export) must add its novel species to the
// shelf AND to real chemistry; a flipped byte must refuse by hash; and
// built-ins must never be shadowed.
{
    const crypto = await import("node:crypto");
    const source = JSON.parse(readFileSync("data/registry/registry-source-v1.json", "utf8"));
    const doc = Object.fromEntries(Object.entries(source).map(([k, v]) =>
        [k, k === "sources" ? v : Array.isArray(v) ? [] : v]));
    const cloneIn = (fromId, toId) => {
        for (const section of ["identities", "compositions", "phase_thermodynamics", "optical", "model_parameters"]) {
            for (const rec of source[section]) {
                const hit = rec.species_id === fromId
                    || (section === "identities" && rec.id === fromId)
                    || (rec.subject?.kind === "species" && rec.subject?.id === fromId);
                if (!hit) continue;
                const c = JSON.parse(JSON.stringify(rec));
                if (section === "identities") { c.id = toId; c.name = `conformance double of ${fromId}`; }
                if (c.species_id !== undefined) c.species_id = toId;
                if (c.subject?.id === fromId) c.subject.id = toId;
                doc[section].push(c);
            }
        }
    };
    cloneIn("water", "conformium");
    cloneIn("betanin", "conformanin"); // a dye: its SPECTRUM must load too
    const payload = Buffer.from(JSON.stringify(doc));
    const pack = Buffer.concat([
        Buffer.from("KREG"),
        Buffer.from(Uint32Array.of(1).buffer),
        crypto.createHash("sha256").update(payload).digest(),
        payload,
    ]);
    const lab = new Lab();
    const r = JSON.parse(lab.loadPack(new Uint8Array(pack)));
    checks++;
    if (r.added !== 2) fail("load_pack", `expected 2 added, got ${JSON.stringify(r)}`);
    checks++;
    if (!JSON.parse(lab.species()).some((s) => s.key === "conformium")) {
        fail("load_pack", "loaded species missing from the shelf");
    }
    checks++;
    try {
        lab.runScript("new\nadd v1 conformium 1g");
    } catch (e) {
        fail("load_pack", `loaded species unusable in chemistry: ${e.message}`);
    }
    // DATA-011: the loaded dye's spectrum colours a solution — pack
    // species get Beer–Lambert colour exactly like built-ins.
    checks++;
    const dyeRun = JSON.parse(lab.runScript("new flask\nadd v3 water 100mL\nadd v3 conformanin 1pinch"));
    const dyed = dyeRun.scene.vessels.find((v) => v.liquid && v.liquid.colour_word !== "colourless");
    if (!dyed) fail("load_pack", "pack dye did not colour its solution (spectrum not loaded)");
    else console.log(`load_pack: pack dye colours its solution ${dyed.liquid.colour_word}`);
    checks++;
    const corrupt = Buffer.from(pack);
    corrupt[60] ^= 0xff;
    let refused = false;
    try { lab.loadPack(new Uint8Array(corrupt)); } catch { refused = true; }
    if (!refused) fail("load_pack", "corrupt pack must refuse by hash");
    console.log("load_pack: novel species to shelf + chemistry; corruption refused");
}

// --- relations / calc (GUI-027, GUI-087, GUI-096) ------------------------
// The catalogue rows must be form-buildable AND self-explaining: what the
// relation answers, where it stops holding, and who published it — in every
// language the engine ships, because the drawer shows all three before
// anything is computed. An evaluation must come back with value, unit,
// provenance, and all three registers — or an honest refusal.
{
    const lab = new Lab();
    const relations = JSON.parse(lab.relations());
    checks++;
    if (!Array.isArray(relations) || relations.length === 0) {
        fail("relations", "catalogue empty or not an array");
    }
    // The prose fields carry one `_<locale>` sibling per shipped language,
    // the unsuffixed field being English. Derived from the row rather than
    // listed here, so adding a language extends the check by itself.
    //
    // Completeness is demanded per locale, unlike the .toml catalogues where
    // a half-finished translation is the intended shipping state: these are
    // required struct fields on `RelationInfo`, so "translated for purpose
    // but not for source" is not a translation in progress, it is a row
    // somebody forgot to finish.
    const shippedLocales = [...new Set(
        relations.flatMap((r) => Object.keys(r))
                 .map((k) => /^purpose_(.+)$/.exec(k)?.[1])
                 .filter(Boolean),
    )];
    checks++;
    if (shippedLocales.length === 0) {
        fail("relations", "no translated catalogue at all — expected at least purpose_de");
    }
    for (const r of relations) {
        checks++;
        if (typeof r.name !== "string" || typeof r.equation !== "string" || typeof r.args !== "string") {
            fail("relations", `malformed row: ${JSON.stringify(r)}`);
        }
        // A formula with no stated validity range teaches a learner to apply
        // it outside that range, so an empty string is a failure here rather
        // than a cosmetic gap.
        for (const field of ["purpose", "validity", "source"]) {
            for (const key of [field, ...shippedLocales.map((l) => `${field}_${l}`)]) {
                checks++;
                if (typeof r[key] !== "string" || r[key].trim() === "") {
                    fail("relations", `${r.name}: ${key} missing or empty`);
                }
            }
        }
    }
    const good = JSON.parse(lab.calc("henderson-hasselbalch", JSON.stringify(["pKa=4.76", "cA=0.1", "cB=0.1"])));
    checks++;
    if (good.ok !== true || typeof good.value !== "number" || typeof good.unit !== "string"
        || typeof good.provenance !== "string"
        || typeof good.lv1 !== "string" || typeof good.lv2 !== "string" || typeof good.lv3 !== "string") {
        fail("calc", `evaluation missing fields: ${JSON.stringify(good)}`);
    }
    checks++;
    if (good.ok === true && Math.abs(good.value - 4.76) > 1e-9) {
        fail("calc", `equimolar buffer should sit at its pKa; got ${good.value}`);
    }
    // GUI-096: the catalogue's citation and the computed result's provenance
    // are one string, not two — a drawer that credits Henderson while the
    // answer credits somebody else is worse than one that credits nobody.
    checks++;
    const hh = relations.find((r) => r.name === "henderson-hasselbalch");
    if (good.ok === true && hh && !good.provenance.includes(hh.source)) {
        fail("relations", `catalogue cites ${JSON.stringify(hh.source)}, `
            + `the result cites ${JSON.stringify(good.provenance)}`);
    }
    const bad = JSON.parse(lab.calc("no-such-relation", JSON.stringify([])));
    checks++;
    if (bad.ok !== false || typeof bad.error !== "string") {
        fail("calc", `unknown relation must refuse with an error: ${JSON.stringify(bad)}`);
    }
    console.log(`relations: ${relations.length} in the catalogue, documented in `
        + `${["en", ...shippedLocales].join("/")}, evaluation + refusal conform`);
}

// --- balance (GUI-095) ---------------------------------------------------
// The balancing exercise is generated, not authored, so what the wire may
// and may not carry is the whole design. Three claims are pinned here.
//
// FIRST, and the reason the command was split: the exercise must carry no
// route to the answer. `coefficients` is the answer written down and
// `matrix` is the answer one null space away, and this reply is read by a
// browser, where anyone can open the network pane. A drill whose questions
// arrive with the means to solve them is not a drill.
//
// SECOND: a balanced equation must set the same question as its bare
// skeleton, or the codex's own coefficients leak the answer into the
// question.
//
// THIRD: marking still distinguishes a correct multiple from a mistake,
// which is the lesson GUI-095 exists for — moving the marking behind the
// engine must not cost the thing the marking was careful about.
{
    const lab = new Lab();
    const exercise = JSON.parse(lab.balanceExercise("Mg + O2 -> MgO"));
    checks++;
    if (exercise.ok !== true) fail("balance", `refused a balanceable skeleton: ${JSON.stringify(exercise)}`);
    for (const [field, kind] of [["species", "array"], ["reactants", "number"],
        ["reversible", "boolean"], ["trivial", "boolean"], ["family", "boolean"],
        ["skeleton", "string"]]) {
        checks++;
        const ok = kind === "array" ? Array.isArray(exercise[field]) : typeof exercise[field] === kind;
        if (!ok) fail("balance", `${field} missing or not ${kind}: ${JSON.stringify(exercise)}`);
    }
    // The leak guard. Written against the keys actually on the wire, so a
    // field put back later fails here rather than passing quietly.
    for (const forbidden of ["coefficients", "matrix", "basis", "elements"]) {
        checks++;
        if (forbidden in exercise) {
            fail("balance", `the exercise carries '${forbidden}', which answers it: ${JSON.stringify(exercise)}`);
        }
    }
    checks++;
    if (exercise.species.join(" ") !== "Mg O2 MgO" || exercise.reactants !== 2) {
        fail("balance", `species/reactants wrong: ${JSON.stringify(exercise)}`);
    }
    checks++;
    if (exercise.skeleton !== "Mg + O2 → MgO") {
        fail("balance", `the question must be the bare skeleton; got '${exercise.skeleton}'`);
    }
    checks++;
    if (exercise.trivial !== false) {
        fail("balance", "2 Mg + O2 -> 2 MgO is not a trivial question");
    }
    // Species are carried AS WRITTEN, so `O2` and `O₂` are two spellings
    // of one question; what must match is the number of blanks and which
    // side of the arrow they fall on, and what must be gone from both is
    // any coefficient.
    checks++;
    const alreadyBalanced = JSON.parse(lab.balanceExercise("2 Mg + O₂ → 2 MgO"));
    if (alreadyBalanced.ok !== true
        || alreadyBalanced.species.length !== exercise.species.length
        || alreadyBalanced.reactants !== exercise.reactants
        || alreadyBalanced.trivial !== exercise.trivial
        || /\d\s/.test(alreadyBalanced.skeleton)) {
        fail("balance", `a balanced equation must set the same question as its skeleton: `
            + `${JSON.stringify(alreadyBalanced)}`);
    }
    // Marking, engine-side: the four verdicts, and the multiple that is the
    // whole lesson.
    const marked = (equation, answer) => JSON.parse(lab.balanceMark(equation, JSON.stringify(answer)));
    checks++;
    if (marked("Mg + O2 -> MgO", [2, 1, 2]).verdict !== "correct") {
        fail("balance", "the solver's own answer must mark correct");
    }
    checks++;
    const multiple = marked("Mg + O2 -> MgO", [4, 2, 4]);
    if (multiple.verdict !== "multiple" || multiple.factor !== 2) {
        fail("balance", `a correct multiple must be named as one: ${JSON.stringify(multiple)}`);
    }
    checks++;
    const wrong = marked("Mg + O2 -> MgO", [1, 1, 1]);
    if (wrong.verdict !== "unbalanced" || wrong.misses[0]?.element !== "O") {
        fail("balance", `an unbalanced answer must name what is out: ${JSON.stringify(wrong)}`);
    }
    checks++;
    if (marked("Mg + O2 -> MgO", [2, 0, 2]).verdict !== "incomplete") {
        fail("balance", "a zero coefficient is not yet an answer");
    }
    // Charge is marked as well as the atoms.
    checks++;
    const charge = marked("Ag+ + Cl- -> AgCl", [2, 1, 1]);
    if (charge.verdict !== "unbalanced" || !charge.misses.some((m) => m.element === "charge")) {
        fail("balance", `a charge error must be caught: ${JSON.stringify(charge)}`);
    }
    // Underdetermined: C + O2 -> CO + CO2 admits two independent reactions,
    // announced up front without saying which member is meant.
    const family = JSON.parse(lab.balanceExercise("C + O2 -> CO + CO2"));
    checks++;
    if (family.ok !== true || family.family !== true) {
        fail("balance", `an underdetermined skeleton must announce its family: ${JSON.stringify(family)}`);
    }
    checks++;
    const inFamily = marked("C + O2 -> CO + CO2", [3, 2, 2, 1]);
    if (inFamily.verdict !== "correct" || inFamily.family !== true) {
        fail("balance", `a primitive member of the family is correct: ${JSON.stringify(inFamily)}`);
    }
    // The reveal is the one reply that gives the answer up, and it gives it
    // as a sentence rather than as a vector a client could mark against.
    checks++;
    const answer = JSON.parse(lab.balanceReveal("Mg + O2 -> MgO"));
    if (answer.ok !== true || answer.equation !== "2 Mg + O2 → 2 MgO") {
        fail("balance", `the reveal must write the answer out: ${JSON.stringify(answer)}`);
    }
    checks++;
    if ("coefficients" in answer) {
        fail("balance", "the reveal must not hand back a coefficient vector");
    }
    // Prose is refused rather than balanced — on every entry point, since a
    // refusal on one and an answer on another would be a way in.
    checks++;
    for (const [name, reply] of [
        ["balance_exercise", JSON.parse(lab.balanceExercise("CH₃COOH / CH₃COO⁻ buffer"))],
        ["balance_mark", marked("CH₃COOH / CH₃COO⁻ buffer", [1])],
        ["balance_reveal", JSON.parse(lab.balanceReveal("CH₃COOH / CH₃COO⁻ buffer"))],
    ]) {
        if (reply.ok !== false || typeof reply.error !== "string") {
            fail("balance", `${name} must refuse prose with an error: ${JSON.stringify(reply)}`);
        }
    }
    console.log(`balance: ${exercise.species.length}-species question carries no answer, `
        + `multiple/unbalanced/incomplete marked engine-side, family announced, prose refused`);
}

// --- The chart contract on the wire (GUI-021/CAP-12) ---------------------
// A titration must EARN its chart: the titrate step carries a charts
// array in the CAP-3 shape — axes with labels, a line series of [x,y]
// pairs, and a provenance line. Absence here means the emitter regressed.
// Computing pH per increment needs solver states: the pre-warmed results
// supply them (CI passes lessons.postcard). Without them the check is
// SKIPPED AND SAYS SO — never silently green.
if (!resultsPath) {
    console.log("charts: SKIPPED (no results.postcard argument — pH per increment needs pre-warmed states)");
} else {
    const lab = new Lab();
    lab.loadResults(readFileSync(resultsPath));
    const script = readFileSync("lessons/titration.lab", "utf8");
    const [baseline, titration] = script.trimEnd().split(/\n(?=titrate )/);
    lab.runScript(baseline);
    const fork = lab.snapshot();
    const op = JSON.parse(lab.parse(titration)).operator;
    const trial = JSON.parse(lab.previewTitration(JSON.stringify(op)));
    checks++;
    if (lab.snapshot() !== fork) fail("preview_titration", "the preview changed the active bench");
    const run = JSON.parse(lab.step(JSON.stringify(op)));
    checks++;
    if (!trial.charts?.length || JSON.stringify(trial.charts) !== JSON.stringify(run.charts)) {
        fail("preview_titration", "preview and live titration from the same fork returned different curves");
    }
    lab.reset();
    // The exact pre-warmed lesson, so every increment's state is cached.
    const doc = JSON.parse(lab.runScript(script));
    const withCharts = doc.steps.filter((s) => Array.isArray(s.charts) && s.charts.length > 0);
    checks++;
    if (withCharts.length === 0) {
        fail("charts", "the titrate step carried no chart");
    } else {
        const chart = withCharts.at(-1).charts[0];
        checks++;
        if (typeof chart.title !== "string" || typeof chart.provenance !== "string"
            || typeof chart.x?.label !== "string" || typeof chart.y?.label !== "string") {
            fail("charts", `chart missing contract fields: ${JSON.stringify(chart).slice(0, 200)}`);
        }
        const series = chart.series?.[0];
        checks++;
        if (series?.kind !== "line" || !Array.isArray(series.points) || series.points.length < 2
            || series.points.some((pt) => !Array.isArray(pt) || pt.length !== 2)) {
            fail("charts", "titration series is not a line of [x,y] pairs");
        }
        console.log(`charts: titration curve on the wire (${series?.points?.length ?? 0} points)`);
    }
}

// --- The routing contract on the wire (GUI-052) -------------------------
// The other half of the parity assertion in `web/app/src-tauri/src/lib.rs`
// (`steps_carry_solver_routes_without_leaking`). The browser does not call
// `SolverStack::equilibrate` at all — the wasm `CombinedSolver` splices the
// cached aqueous engine into the middle of the stack by hand — so a step
// that routes on the desktop and reports nothing here is exactly the bug
// this check exists to catch. Same key, same shape, same leak rule.
{
    const lab = new Lab();
    const doc = JSON.parse(lab.runScript("new\nadd v1 water 100mL"));
    checks++;
    if (!Array.isArray(doc.steps?.[0]?.routes) || doc.steps[0].routes.length !== 0) {
        fail("routes", "`new` equilibrates nothing and must report no routes: "
            + JSON.stringify(doc.steps?.[0]?.routes));
    }
    const routes = doc.steps?.[1]?.routes;
    checks++;
    if (!Array.isArray(routes) || routes.length === 0) {
        fail("routes", `a step that equilibrates must carry routing; got ${JSON.stringify(routes)}`);
    } else {
        checks++;
        for (const route of routes) {
            if (typeof route.solver !== "string"
                || typeof route.chemistry !== "boolean"
                || !["computed", "curated", "qualitative"].includes(route.kind)
                || !(typeof route.outcome === "string" || typeof route.outcome === "object")) {
                fail("routes", `route missing contract fields: ${JSON.stringify(route)}`);
            }
            if ("reason" in route && typeof route.reason !== "string") {
                fail("routes", `reason present but not a sentence: ${JSON.stringify(route)}`);
            }
        }
        checks++;
        if (!routes.some((route) => route.outcome?.succeeded?.event_count !== undefined)) {
            fail("routes", `no solver answered a water addition: ${JSON.stringify(routes)}`);
        }
        const answered = routes.filter((route) => route.outcome?.succeeded).length;
        console.log(`routes: ${routes.length} solvers asked, ${answered} answered `
            + `(${routes.map((route) => route.solver).join(", ")})`);
    }
}

// --- The ionic contract on the wire (GUI-092) ---------------------------
// Silver nitrate met by table salt must carry a net ionic equation derived
// from the solved speciation — and it must not name the spectators, which
// is the entire point of the derivation. A bench with no aqueous solver
// cannot say this at all, so the check states which case it is rather than
// passing quietly either way.
{
    const lab = new Lab();
    // `hello()` belongs to the EngineHost protocol, which merges this
    // wasm engine's `meta()` into the host response. The raw bindgen Lab
    // exposes the capability directly as `canSolve()`.
    const canSolve = lab.canSolve();
    const doc = JSON.parse(lab.runScript(
        "new\nadd v1 water 100mL\nadd v1 NaCl 0.5g\nadd v1 AgNO3 1g\n",
    ));
    const entries = doc.steps.flatMap((s) => (Array.isArray(s.ionic) ? s.ionic : []));
    checks++;
    for (const step of doc.steps) {
        if (step.ionic !== undefined && !Array.isArray(step.ionic)) {
            fail("ionic", "ionic present but not an array");
        }
    }
    if (!canSolve) {
        console.log("ionic: SKIPPED (no aqueous solver in this build — nothing to derive from)");
    } else if (entries.length === 0) {
        fail("ionic", "the silver chloride precipitation carried no net ionic equation");
    } else {
        const net = entries.at(-1);
        checks++;
        if (typeof net.equation !== "string" || !net.equation.includes("→")
            || !["precipitation", "neutralisation"].includes(net.basis)
            || !Array.isArray(net.reactants) || !Array.isArray(net.products)
            || !Array.isArray(net.spectators)) {
            fail("ionic", `entry missing contract fields: ${JSON.stringify(net).slice(0, 200)}`);
        }
        checks++;
        const named = [...net.reactants, ...net.products].map((t) => t.species);
        if (named.includes("Na+") || named.includes("NO3-")) {
            fail("ionic", `the spectators are in the equation: ${net.equation}`);
        }
        checks++;
        for (const term of [...net.reactants, ...net.products, ...net.spectators]) {
            if (typeof term.species !== "string" || typeof term.label !== "string"
                || typeof term.coefficient !== "number" || typeof term.charge !== "number"
                || typeof term.phase !== "string") {
                fail("ionic", `term missing contract fields: ${JSON.stringify(term)}`);
            }
        }
        // The complete ionic equation (GUI-092, 2026-09-21). ABSENT is a
        // correct answer and is not failed here: the spectators'
        // coefficients are solved and verified, and where they cannot be
        // the engine draws nothing rather than a half-balanced line. What
        // is checked is that a `complete` which IS present keeps its
        // promises — the spectators stand on both sides at the same
        // counts, and each side is electrically neutral, because each side
        // is a statement about bottles.
        checks++;
        if (net.complete !== undefined) {
            const c = net.complete;
            if (typeof c.equation !== "string" || !Array.isArray(c.reactants)
                || !Array.isArray(c.products)) {
                fail("ionic", `complete missing contract fields: ${JSON.stringify(c).slice(0, 200)}`);
            }
            const charge = (side) => side.reduce((n, t) => n + t.charge * t.coefficient, 0);
            if (charge(c.reactants) !== 0 || charge(c.products) !== 0) {
                fail("ionic", `a complete ionic side carries net charge: ${c.equation}`);
            }
            const struck = (side) => side.filter((t) => t.spectator === true)
                .map((t) => `${t.coefficient} ${t.species}`).sort().join(" + ");
            if (struck(c.reactants) !== struck(c.products)) {
                fail("ionic", `spectators differ across the arrow: ${c.equation}`);
            }
            if (struck(c.reactants) === "") {
                fail("ionic", `a complete equation with nothing struck through: ${c.equation}`);
            }
            console.log(`ionic (complete): ${c.equation}`);
        } else {
            console.log("ionic (complete): absent — the spectators did not solve, "
                + "and the net line is the honest fallback");
        }
        console.log(`ionic: ${net.equation} `
            + `(spectators: ${net.spectators.map((t) => t.label).join(", ") || "none"})`);
    }
}

// --- The sandbox-completeness invariant (GUI-029) -----------------------
// Every grammar verb must have an affordance-manifest entry; a verb the
// parser gains without a GUI decision fails here. Planned rows are
// reported, not failed — the invariant is tracked until GUI-033 flips
// them to real components.
{
    const lab = new Lab();
    const grammar = JSON.parse(lab.grammar());
    const manifest = JSON.parse(
        readFileSync(resolve("web/app/src/lib/affordances.json"), "utf8"),
    );
    let planned = 0;
    for (const { verb, example } of grammar) {
        checks++;
        const entry = manifest[verb];
        if (entry === undefined) {
            fail("affordances", `grammar verb '${verb}' (${example}) has no manifest entry`);
        } else if (String(entry).startsWith("planned:")) {
            planned++;
        }
    }
    for (const key of Object.keys(manifest)) {
        if (key.startsWith("_")) continue;
        checks++;
        if (!grammar.some((g) => g.verb === key)) {
            fail("affordances", `manifest names '${key}', which the grammar does not have`);
        }
    }
    console.log(
        `affordances: ${grammar.length} verbs, ${grammar.length - planned} with GUI form, ${planned} planned (GUI-033)`,
    );
}

// --- The disposal verb on the wire (the waste ledger) -------------------
// The wasm half of `a_discard_reports_the_same_disposal_the_browser_reports`
// in crates/kerotakis-cli/tests/protocol_conformance.rs, over the SAME
// fixture. `discard` is the one operation a learner performs expecting the
// matter to be gone, so it is the one that most needs to prove it is not:
// the event names the bin, weighs what went in, and lists it species by
// species. A host that reports a different disposal from the desktop is
// the bug this pair exists to catch.
{
    const lab = new Lab();
    const script = readFileSync(resolve("tools/fixtures/discard-parity.lab"), "utf8");
    const doc = JSON.parse(lab.runScript(script));
    const events = (doc.steps ?? []).flatMap((step) => step.events ?? []);
    const discarded = events.filter((event) => event?.event === "discarded");
    checks++;
    if (discarded.length !== 1) {
        fail("discard", `expected one discarded event, got ${discarded.length}`);
    } else {
        const event = discarded[0];
        checks++;
        if (event.vessel !== 0 || event.into?.surface !== "waste") {
            fail("discard", `the disposal does not name its bin: ${JSON.stringify(event)}`);
        }
        checks++;
        if (!(event.grams_total >= 95 && event.grams_total <= 105)) {
            fail("discard", `100 mL of water is about 100 g, not ${event.grams_total} g`);
        }
        checks++;
        if (!(event.moles_total >= 5.2 && event.moles_total <= 5.9)) {
            fail("discard", `100 g of water is about 5.55 mol, not ${event.moles_total} mol`);
        }
        const species = Array.isArray(event.species) ? event.species : [];
        checks++;
        if (!species.some((portion) => portion?.species === "water")) {
            fail("discard", `the ledger does not say what it swallowed: ${JSON.stringify(event)}`);
        }
        const summed = species.reduce((total, portion) => total + Number(portion?.moles ?? 0), 0);
        checks++;
        if (Math.abs(summed - Number(event.moles_total)) > 1e-9) {
            fail("discard", `the per-species lines do not add up: ${summed} vs ${event.moles_total}`);
        }
        checks++;
        const amounts = species.map((portion) => Number(portion?.moles ?? 0));
        if (!amounts.every((value, index) => index === 0 || amounts[index - 1] >= value)) {
            fail("discard", `the ledger is not ordered largest-first: ${JSON.stringify(amounts)}`);
        }
        // The vessel is still on the bench, and it is empty. A disposal is
        // not a tidy-up: nobody took the beaker away.
        const vessel = (doc.scene?.vessels ?? []).find((v) => v.id === 0);
        checks++;
        if (!vessel) {
            fail("discard", "the discarded vessel left the bench");
        } else if ((vessel.solids ?? []).length > 0 || (vessel.liquid?.volume_l ?? 0) > 1e-9) {
            fail("discard", `the vessel kept something back: ${JSON.stringify(vessel.liquid)}`);
        }
        console.log(`discard: ${event.grams_total.toFixed(3)} g `
            + `(${event.moles_total.toFixed(3)} mol) into the waste ledger, `
            + `${species.length} species named`);
    }
}

if (failures > 0) {
    console.error(`\n${failures} conformance failure(s) in ${checks} checks`);
    process.exit(1);
}
console.log(`protocol conformance (wasm host): ${checks} checks over ${lessons.length} lessons, all clean`);
