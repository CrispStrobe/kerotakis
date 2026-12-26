# Bench and melt measurements on 2026-12-26

This is a focused run before later integration. It grants no release or
experiment qualification. All runs used Linux x86-64, Rust 1.101.0, dev
opt-level 1, debug info 0, and the same dependency resolution. Cargo.lock
SHA-256 was `091f77697fda061fe8bc686f156f84f5a7147231b9cb740109df794c8f578d50`.
Submodules were IPhreeqc `47b459c4a5e3e20b9990fa304e207eca0dcc6ff1` and
SUNDIALS bindings `8f2e16e6d6f00926ea28cda9b6ccb3cf2538b5fa`.

Base engine `90a8b57a1fb4dcba25f3d9149f95661315bac73a` with the gas test and
replay example and workload file from `9c1fd54fb148c2dc66294be0cee6e2241fbab238`.
The original mixed melt tests ran unchanged. The fixed core and allocation
measurements used the Rust sources at `4f7d7d31d0166e71b764fc5fc8f94275651e0bdc`.
The second PHREEQC suite used the Rust sources and separate published zinc
fixture at `8f374ea8a6c96acae9d395f829442705bf111875`. The presentation
benchmark ran at `3ab790ff99e50e934954dc137b5735375c73f0f2`.

| Executable | SHA-256 |
| --- | --- |
| First core suite | `80a3b2639ffcfa2332b9f54d05f46d53ea01685ebc83fe9ab4f7539bee516222` |
| Fixed core suite | `d7776f6ea7cd1a5bc6e5685712af1de2f90c587bb4dcfc1d0809e24931f0e48e` |
| First PHREEQC suite | `e366f8092882a43ce2253321a794031777f4316c1af54f25b4a028bb1b0cd286` |
| Second PHREEQC suite | `5f7d9a795cad8fc4a4add3e5c9c7461402331191ca8485062e0ef43e4b0dff99` |
| First replay profile | `5e50b3ec77db2a799906cc26f521aaac3277d93fcc56679d8dc467b7972875dd` |
| Second replay profile | `8cc3195cec914796703334a98a8726330620e2b557eb535abf037a7f7246e6e7` |

The logs start at test execution or benchmark output. Build paths are omitted.
`first-suite.log` records the loss of the gas reading. `gas-fixed.log` verifies
both removal and a true wait. The timing runs had different concurrent CPU
loads, so compare allocation totals only. The animation probe ran alone.
`melts-new.log` records signed residuals. The research trial is an activity
correction applied only in this test. All 37 production RMS values reproduce
the baseline at its printed precision. The zinc controls test disclosure
and gas evolution. The quantitative classroom gap remains open.
