# Experiment audit protocol

Status: protocol v1 (2026-11-24). Schema: [`schemas/experiment-audit.schema.json`](schemas/experiment-audit.schema.json),
example: [`schemas/experiment-audit.example.json`](schemas/experiment-audit.example.json),
validator: `python3 tools/experiment-audit.py <file.json>`.

## Purpose

Kerotakis is measured against real experiments — from school curricula,
teaching manuals and chemistry kits — not against prompts written to suit the
engine. An experiment audit asks one question per expected observation: *does
the engine, driven by an ordinary script, show what the experiment shows?*
Every negative answer becomes a tracked gap. The audit is a measurement, so it
must not be steered by the result it is measuring.

## Roles and clean-room separation

The pipeline uses separate agents (or people). Each sees only what its role
needs; separation is what keeps the expectations honest.

| role | sees | produces |
|---|---|---|
| **outliner** | the source manual | List A (components, devices, paraphrased procedure, the principle shown) and List B (expected observations). Writes `source`, `title`, `components`, `procedure`, `expectations`. |
| **scripter** | List A only — never List B | a `.lab` script per experiment, the run, and `kero` (support, library match, script, binary, run log, exit). |
| **grader** | List B + scripter output | one `verdicts` entry per expectation and a `gaps` entry for every non-`MATCH` that is not `NOT_APPLICABLE`. |
| **fixer(s)** | the gap list | engine/data/script fixes through the normal PR workflow, then a rerun of every affected experiment. |

The scripter must not see List B: a scripter who knows the expected answer
tends to write the script (or pick the reagent amounts) that produces it.
The grader must not edit scripts or expectations.

## The record

One JSON object per experiment; a file is a JSON array of records. The
schema is normative; summary:

- `id` — `<kit>-<edition>-<expno>`, e.g. `An audited script`.
- `source` — `kit`, `edition`, optional `section`, `url`, `linked_files`
  (references only; never the text).
- `title` — an own short paraphrase.
- `components.reagents[]` — `name`, optional `formula`, `amount`, `unit`
  (`g|mL|mol|drops|pinch|piece`), `form` (`solid|solution|gas|liquid`),
  `concentration`; `components.devices[]` — plain names.
- `procedure[]` — paraphrased steps, one action each.
- `expectations[]` — `id` (`X1`, `X2`, …), `kind`
  (`observation|quantity|absence|equation`), `text`, optional `tolerance`.
- `kero` — `support` (`full|partial|none`), `library_match` (an existing
  lesson/example/curiosity prompt that already covers it, or `null`),
  `script`, `binary` (version + SHA), `run_log`, `exit`.
- `verdicts[]` — `expectation`, `verdict`, `evidence` (short quote of engine output).
- `gaps[]` — `expectation`, `class`, `detail`, `gap_list_id`.

Outlines may omit run data. Once a record has verdicts, include the script, binary identity, run log and exit status. Use unique expectation IDs within each record. Link each discrepancy to its own expectation, even when several share one gap-list entry.

To check a private bundle before review, run
`python3 tools/experiment-audit.py --evidence-root DIR --binary PATH records.json`.
This requires nonempty scripts and logs inside DIR and compares the SHA-256 of
PATH with the current `kero.binary` suffix `sha256:<64 hex digits>`. The example
uses a placeholder. Schema-only checks cannot establish whether the files exist.
Review the log contents and archived runs separately, including earlier binary IDs.

### Support grading

Support is the scripter's coverage grade for the experiment, not the
expectation verdict:

- `full` — every expectation is demonstrated by a generic state-, inventory-,
  phase-, transport-, optics- or thermal mechanism (including a declared,
  domain-bounded editorial teaching rule where no measured value or rate is
  claimed), and no caveat marks the core observed result itself as
  provisional, missing or stranded. Shared side caveats do not erase a
  computed observed result.
- `partial` — at least one core observation is matched while the governing
  process, residue state, material yield or intermediate chemistry is still
  provisional, missing or not represented.
- `none` — no meaningful engine support for the experiment.

Support may be re-reviewed only against fresh run logs and must never be
raised to silence a discrepancy or to bend an expectation.

### Basis: what a `full` rests on

`support` says the script showed the expected observation. It does not say a
model predicted it. `kero.basis` records that separately, and every summary
reports the two together:

- `predicted` — the core observation follows from a general model on sourced
  data, **and** at least one held-out variant of it passes. `kero.heldout`
  lists IDs from [the held-out suite](../tests/heldout/README.md). Bare IDs refer to `cases.toml`. Prefix other IDs with `independent:` or `foundations:`. Only `holds` cases qualify. The validator checks eligibility. The grader still verifies the actual result on the recorded binary and relevance to this observation.
- `editorial` — a declared rule or an unsourced estimate decides the core
  observation, within its stated domain.
- `scripted` — it matches only because a name, label or amount from this
  experiment is written into the engine. This is a defect to replace.

Rewording a caveat never raises `support` or `basis`. The author of an engine
fix does not grade the experiments it affects. "Exit 0" is not a verdict.

### Verdict vocabulary

| verdict | meaning |
|---|---|
| `MATCH` | engine output shows the expectation |
| `ENGINE_DISCREPANCY` | script is faithful; engine output differs or is absent |
| `SCRIPT_DISCREPANCY` | script does not reproduce the procedure; fix the script and rerun |
| `NOT_APPLICABLE` | expectation is outside chemistry simulation (technique, handling, safety) — say why in `evidence` |
| `UNSUPPORTED` | the engine refuses or cannot express a needed step, species or device |

A `MATCH` that was not actually run (only inferred from `library_match`) is
not a `MATCH`; run the script or leave the verdict out.

### Gap classes

`missing-species`, `missing-device`, `missing-reaction`, `wrong-observation`,
`wrong-quantity`, `crash`, `syntax`. Aggregations may group gaps by a finer
topic (e.g. one missing indicator affecting twelve experiments) with an
acceptance check and the list of affected ids; rank by count × teaching importance.

## Rules

1. **Paraphrase only.** Manual or kit text, figures and wiki text never enter
   the repository. Raw sources stay in private storage; records hold own-words
   paraphrase and references.
2. **Never bend an expectation** to match the engine. A wrong expectation may be
   corrected only from the source, with the change and reason recorded.
3. **Every discrepancy becomes a gap.** `ENGINE_DISCREPANCY`, `SCRIPT_DISCREPANCY`
   and `UNSUPPORTED` each need a `gaps` entry (the validator enforces this),
   and each gap a line in the maintained gap list under a dated heading
   for the audit. Append; never rewrite other audits' lines.
4. **Unsupported is a coverage limit, not a pass.** Report counts per verdict.
5. **Rerun after fix.** A fix closes a gap only when the affected experiments
   are rerun on a binary containing it and regraded; keep the first verdict
   and append the new one with the new `binary`.
6. **Preserve evidence.** Script, binary identity and run log are kept for
   every verdict.

## Scripting checklist

Before writing or grading a kit script, read [Kero scripting pitfalls](kero-scripting-pitfalls.md). It records the recurring usage errors (indicator concentration, vessel creation, gas-test semantics, `test litmus` vs litmus solution, pressure units, titration verbs and available material recipes) that otherwise look like engine gaps. A capability gap is only recorded after checking existing lessons, ingredients and commands.

## Running scripts

Build the CLI once (`cargo build --release -p kerotakis-cli`) and run each
`.lab` script with it, capturing stdout/stderr and the exit code into the run
log; record the binary version and SHA-256. Use bounded per-script time and
memory limits. For large batches or when the local build host is busy, run on
a hosted CPU runner the same way the full gate does (see [PR-WORKFLOW](PR-WORKFLOW.md)).
Engine fixes arising from gaps follow the normal PR workflow.
