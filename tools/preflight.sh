#!/usr/bin/env bash
# Everything CI checks that can be checked without emscripten or a browser.
#
# Written because three pushes in one week went out green on `cargo test`
# and red on CI, every one of them for the same reason: the workspace has
# builds that native testing never touches. `kerotakis-phreeqc` compiles
# with and without its `engine` feature, and the featureless build is what
# the browser runs — so a helper taking `&mut Phreeqc`, or a struct field
# the JS bridge cannot supply, breaks a target that `cargo test` is not
# looking at.
#
# The wasm32 target was installed on this machine the whole time. Knowing
# that CI builds for wasm is not the same as building for wasm.
#
# Not a substitute for CI: the emscripten IPhreeqc build, the wasm-bindgen
# bridge test and the headless demo still only run there.
set -euo pipefail
cd "$(dirname "$0")/.."

# One heavy gate at a time on this box: 7.6 GiB of RAM does not hold
# three sessions' full preflights, and stacking them is how the
# 2026-08-25 near-OOM happened. The lock lives on the shared volume, so
# every session (and only this machine — CI runners have no
# /mnt/volume1 and skip it) queues here instead of thrashing swap.
if [ -d /mnt/volume1 ]; then
    # The lock fd is inherited by every child, and a compile daemon that
    # outlives this script then holds the gate forever — observed
    # 2026-08-29, when a preflight-spawned sccache server kept the flock
    # and every later session queued behind a script that had long since
    # exited. Two defences: start the daemon FIRST so no child of ours
    # ever becomes it, and close the fd for each step's children via the
    # step() wrapper below.
    command -v sccache >/dev/null && sccache --start-server >/dev/null 2>&1 || true
    exec 9>/mnt/volume1/.kero-build-lock
    if ! flock -n 9; then
        echo "preflight: another session holds the build gate — waiting…"
        flock 9
    fi
fi

LIGHT=false
# Clippy is on by default: a preflight that checks less than CI is how the
# "green locally, red on CI" problem this script exists to prevent comes
# back. CI passes --no-clippy because its own `Test (native)` matrix
# already runs the identical command on both platforms, so preflight's
# run is a third pass that buys nothing.
CLIPPY=true
# Likewise --no-tests: CI's `Test (native)` runs the identical workspace suite
# on this same runner image, and both jobs are required.
TESTS=true
for arg in "$@"; do
  case "$arg" in
    --light) LIGHT=true ;;
    --no-clippy) CLIPPY=false ;;
    --no-tests) TESTS=false ;;
  esac
done

step() { printf '\n\033[1m== %s\033[0m\n' "$1"; }

# A gate whose precondition is missing must SAY so, and in CI it must
# fail.
#
# The icon check sat behind `if command -v rsvg-convert` and printed
# "skipping" on every CI run there has ever been, so the one gate that
# would notice the shipped artwork drifting from its source never once
# executed. The same shape guards cargo-deny and the provenance
# checksums. Both happen to run today — and both would disappear without
# a word the day a tool moved or a file was renamed, which is the same
# hole waiting for a different afternoon.
#
# On a developer's machine a missing optional tool is not a failure: a
# checkout without librsvg should still run the rest. In CI it is a hole
# in the gate, so it is an error there.
needed() {
  local what="$1" how="$2"
  if [ -n "${CI:-}" ]; then
    echo "::error::$what is missing, so its gate cannot run. $how"
    exit 1
  fi
  echo "   ($what absent, skipping its check)"
}

# Run a gate step with the lock fd closed for its children, so nothing a
# step spawns can inherit — and outlive us holding — the build gate.
gated() { "$@" 9>&-; }

step "fmt";           gated cargo fmt --check
if $CLIPPY; then
  step "clippy";      gated cargo clippy --workspace --all-targets -- -D warnings
else
  step "clippy";      echo "skipped (--no-clippy; the Test matrix runs it on both platforms)"
fi
step "no-engine";     gated cargo check -p kerotakis-phreeqc --no-default-features
step "portable deps"; gated python3 tools/portable-dependency-lint.py
step "portable deps self-test"; gated python3 -m unittest tools.tests.test_portable_dependency_lint
step "lesson coverage index self-test"; gated python3 -m unittest tools.tests.test_lessons_index
step "curiosity capability index self-test"; gated python3 -m unittest tools/test_curiosity_index.py
step "curiosity prose"; gated python3 tools/curiosity-prose.py --check
step "curiosity prose self-test"; gated python3 -m unittest tools.tests.test_curiosity_prose
step "kids experiment catalog self-test"; gated python3 -m unittest tools.tests.test_kids_catalog
step "per-step prose self-test"; gated python3 -m unittest tools.tests.test_step_prose
step "experiment audit schema self-test"; gated python3 tools/experiment-audit.py --self-test docs/schemas/experiment-audit.example.json
step "release packages"; gated python3 -m unittest tools.tests.test_stage_release tools.tests.test_release_dashboard
step "scientific dashboard"; gated python3 -m unittest tools.tests.test_scientific_dashboard tools.tests.test_foam_oracles tools.tests.test_acceptance_corpus tools.tests.test_metal_loss
# I18N-9. In the --light block with the curiosity prose gate and for the
# same reason: a lesson whose German is missing is a content hole a reader
# meets, not a build failure a compiler finds — and it costs milliseconds.
step "lesson prose"; gated python3 tools/lesson-prose-lint.py --check
step "lesson prose self-test"; gated python3 -m unittest tools.tests.test_lesson_prose_lint
step "GPU release tools self-test"; gated bash tools/test-gpu-release-tools.sh
step "about sources self-test"; gated python3 -m unittest tools/tests/test_about_sources.py

if $LIGHT; then
  printf '\n\033[1;32mpreflight --light clean\033[0m\n'
  exit 0
fi

if $TESTS; then

  step "tests";         gated cargo test --workspace

else

  step "tests (skipped: --no-tests)"

fi
step "wasm32";        gated cargo build -p kerotakis-wasm -p kerotakis-scene-physics --target wasm32-unknown-unknown
step "BRD-071 evaluator"; python3 -m unittest tools.tests.test_brd071_evaluate
step "BRD-072 evaluator"; python3 -m unittest tools.tests.test_brd072_evaluate
# The i18n gates. Seconds each, and each one caught something real while
# this was being built: a key shared by two different sentences (which
# renders the WRONG sentence, not a missing one), a placeholder nothing
# fills (which renders as literal `{name}` on screen), a catalogue drifting
# behind the source it translates, and a codex slug the map de-slugs into a
# dictionary that has no word for it (which renders English inside German).
# The curiosity prose gate runs in the --light block above, because a
# half-translated corpus is a content hole a reader sees, not a build
# failure a compiler finds.
step "i18n catalogue"; python3 tools/codex-locale-lint.py --check
step "i18n catalogue self-test"; python3 -m unittest tools.tests.test_codex_locale_lint
step "i18n engine";    python3 tools/engine-locale-lint.py --check
step "i18n engine self-test"; python3 -m unittest tools.tests.test_engine_locale_lint
step "separation coverage"; python3 tools/separation_coverage.py --check
step "flame emission coverage"; python3 tools/flame_emission_coverage.py --check
step "redox respeciation coverage"; python3 tools/redox_respeciation_coverage.py --check
step "melting-range latent heat coverage"; python3 tools/melting_range_latent_heat_coverage.py --check
step "thermometer latent-heat qualifier coverage"; python3 tools/thermometer_latent_qualifier_coverage.py --check
step "solid-vs-melt density coverage"; python3 tools/phase_density_coverage.py --check
step "free-solute partition coverage"; python3 tools/free_solute_partition_coverage.py --check
step "starch amylase coverage"; python3 tools/starch_amylase_coverage.py --check
step "transport ledger coverage"; python3 tools/transport_ledger_coverage.py --check
step "transport source-withdrawal coverage"; python3 tools/transport_source_withdrawal_coverage.py --check
step "solid reagent / ion partition coverage"; python3 tools/solid_reagent_ion_partition_coverage.py --check
step "activity-model range coverage"; python3 tools/activity_range_coverage.py --check
step "chromophore coverage"; python3 tools/chromophore_coverage.py --check
step "halogen redox coverage"; python3 tools/halogen_redox_coverage.py --check
step "iodine clock kinetics coverage"; python3 tools/iodine_clock_kinetics_coverage.py --check
step "peroxide-iodide-acid partition coverage"; python3 tools/peroxide_iodide_acid_partition_coverage.py --check
step "stocking phase coverage"; python3 tools/stocking_phase_coverage.py --check
step "iodine observables coverage"; python3 tools/iodine_observables_coverage.py --check
step "mineral rate table"; python3 tools/mineral_rates.py --check
step "transition-point coverage"; python3 tools/transition_point_coverage.py --check
step "organic partition coverage"; python3 tools/organic_partition_coverage.py --check
step "registry-solid coverage"; python3 tools/registry_solid_coverage.py --check
step "iodine chemistry coverage"; python3 tools/iodine_chemistry_coverage.py --check
step "uvvis absorptivity coverage"; python3 tools/uvvis_absorptivity_coverage.py --check
step "iodide redox route coverage"; python3 tools/iodide_redox_coverage.py --check
step "iodine inventory coverage"; python3 tools/iodine_inventory_coverage.py --check
step "sulfur(IV) coupling coverage"; python3 tools/sulfur_iv_coupling_coverage.py --check
step "non-aqueous solution coverage"; python3 tools/nonaqueous_solution_coverage.py --check
step "rest api aliases"; python3 tools/gen_api_multiword_aliases.py --check
step "i18n vocabulary"; python3 tools/i18n-engine-vocabulary-lint.py --check
step "i18n vocabulary self-test"; python3 -m unittest tools/test_i18n_engine_vocabulary.py
step "i18n holes";     python3 tools/i18n-holes-lint.py --check
step "i18n surfaces";  python3 tools/i18n-surface-lint.py --check
# The static console page (web/index.html) carries its own inline
# dictionary, because it is hand-written and has no build step to reach
# web/app/src/locales/. Nothing in tools/ read it until 2026-09-20, and
# two German rows for the link to the bench app had been sitting there
# unreachable ever since they were written.
step "i18n console";   python3 tools/console-locale-lint.py --check
step "i18n console self-test"; python3 -m unittest tools.tests.test_console_locale_lint
step "i18n slugs";     python3 tools/i18n-slug-lint.py --check
step "i18n collisions"; python3 tools/locale-collision-lint.py --check
step "py encoding";    python3 tools/python-encoding-lint.py --check tools .github
step "payload python"; python3 tools/payload-toolchain-lint.py --check
step "workflow inputs"; python3 tools/workflow-step-lint.py --check
step "i18n collisions self-test"; python3 -m unittest tools.tests.test_locale_collision_lint
step "codex lint";    cargo run --release -p kerotakis-cli -- codex lint
step "provenance";    cargo run --release -p kerotakis-cli -- provenance lint
# The scientific-upstream audit. REPORTING ONLY: it counts and names the
# values sourced from a refused upstream and exits zero. Add --fail here to
# promote it to a gate once the count is nil; see crates/kerotakis-cli/src/upstreams.rs.
step "prov upstreams"; cargo run --release -p kerotakis-cli -- provenance upstreams
step "sweep";         cargo run --release -p kerotakis-cli -- sweep
# CAP-13: every curated structure's InChIKey recomputed by the official
# IUPAC library must reproduce the registry key. The C build is cached,
# so the steady-state cost is seconds.
step "inchi identity"; cargo test -q -p kerotakis-org --features native-inchi --test native_identity
# BRD-010: the same library re-derives the pinned PubChem fixture's identities.
# `cargo test -p kerotakis-data` reads the checked-in verdict; this is what
# proves the verdict came from the reference implementation.
step "pubchem identity"; cargo test -q -p kerotakis-org --features native-inchi --test pubchem_identity
# EXP-0: a quest that could lie, block, or corridor fails the gate.
step "quest lint";     cargo run --release -p kerotakis-cli -- quest lint

# CAP-14: licence bar as cargo-deny lint (2026-08-23)
if command -v cargo-deny >/dev/null 2>&1; then
  step "cargo-deny";  cargo deny check
else
  needed "cargo-deny" "cargo install cargo-deny --locked"
fi

# Provenance checksums (vendored files)
if [ -f tools/provenance-lint.sh ]; then
  step "provenance checksums"; bash tools/provenance-lint.sh
else
  needed "tools/provenance-lint.sh" "it was renamed or removed; restore it, or delete this gate deliberately"
fi

# The committed icons must still match the mark they were drawn from —
# every store, browser tab and home screen reads these, and a hand-edited
# PNG that no longer matches its source is invisible until an upload is
# rejected.
#
# Local only, deliberately. It needs librsvg, which CI does not install,
# and pinning committed bytes against a differently-versioned rasteriser on
# another platform would fail for reasons that have nothing to do with the
# artwork. Whoever regenerates the icons has librsvg by definition, and
# this is the gate on them.
if command -v rsvg-convert >/dev/null 2>&1; then
  step "icons"; python3 tools/gen-icons.py --check
else
  needed "rsvg-convert" "apt-get install -y librsvg2-bin"
fi

printf '\n\033[1;32mpreflight clean\033[0m\n'
