# Bench verification on 2026-12-27

The parent of this evidence commit is the tested revision. The source,
toolchain, resolved lock and binary digests are recorded in [bindings](bindings.txt).
The two submodules were at the gitlinks of the parent. See the
[reproduction guide](../../docs/scientific-dashboard.md) for the commands.

Download [the offline report](index.html) and open it locally to filter the
tables. [Full precision results](report.json) include the Rust workspace log
digest. [Classroom grades](grades.json) preserve every criterion. The offline
grader does not assign a deployment revision. These runs used the local release
binary named in the report.

All 77 fleet steps passed. The 702 executions include 143 cases with at least
one model boundary. Of the 145 separate classroom cases, 129 met the original
expectations and 16 did not. The zinc case e09 remains among the misses.
No new calibration or qualification is claimed.

The [WebAssembly results](wasm-replays.txt) cover replay with precomputed
native states in a debug WebAssembly build on a Linux CPU worker. They exclude
preparation and cache import. The initial empty-cache benchmark failed on the
first salt. All measured steps now require a solver result whenever requested
and reject safety vetoes.

[Earlier focused evidence](https://github.com/CrispStrobe/kerotakis/tree/27ac2e7b6fec663632da4c4c7a60bd3985c57a2f/audits/bench-reliability-20261226)
contains the original gas failure, controls and allocation measurements.
