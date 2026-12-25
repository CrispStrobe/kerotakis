//! OPT-5: Allocation profiling for the solve hot path.
//!
//! Run with: cargo test -p kerotakis-core --test allocation_profile -- --nocapture
//!
//! Reports allocation counts for key operations. Use dhat-viewer for
//! detailed call-site attribution.

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

use kerotakis_core::species::{Phase, SpeciesId};
use kerotakis_core::units::{Kelvin, Moles};
use kerotakis_core::vessel::{Vessel, VesselId};

fn make_vessel() -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.temperature = Kelvin(298.15);
    v.deposit(SpeciesId::new("water"), Moles(5.5), Phase::Liquid);
    v.deposit(SpeciesId::new("S2O3-2"), Moles(0.1), Phase::Aqueous);
    v.deposit(SpeciesId::new("Na+"), Moles(0.2), Phase::Aqueous);
    v.solution = Some(kerotakis_core::vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: None,
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 1.7,
        ionic_strength: 0.02,
        species: Vec::new(),
        provenance: None,
    });
    v
}

#[test]
fn allocation_budget() {
    let _profiler = dhat::Profiler::builder().testing().build();

    // 1. Species lookups (should be cheap after OPT-4 HashMap)
    for _ in 0..100 {
        let _ = kerotakis_core::species::lookup_key("water");
        let _ = kerotakis_core::species::lookup_key("NaCl");
    }

    // 2. Kinetics integration (the main hot path)
    let mut v = make_vessel();
    let _ = kerotakis_core::kinetics::advance(&mut v, 0.1);

    // 3. Conservation audit
    for _ in 0..10 {
        let _ = kerotakis_core::ledger::ConservedLedger::from_vessel(&v);
    }

    let stats = dhat::HeapStats::get();
    let mut again = make_vessel();
    let before_second = dhat::HeapStats::get().total_blocks;
    let _ = kerotakis_core::kinetics::advance(&mut again, 0.1);
    let second = dhat::HeapStats::get().total_blocks - before_second;

    eprintln!("\n=== OPT-5: Combined allocation profile ===");
    eprintln!("  Total allocations:  {}", stats.total_blocks);
    eprintln!("  Second advance:     {second}");
    eprintln!("  Total bytes:        {}", stats.total_bytes);
    eprintln!("  Peak blocks:        {}", stats.max_blocks);
    eprintln!("  Peak bytes:         {}", stats.max_bytes);

    // Budget gate: this number should decrease as OPT-5 progresses.
    // Baseline 2026-08-23: ~500 blocks for the combined workload.
    // 2026-11-10: 5008 blocks after the flame, iodine and partition tables.
    // 2026-11-25: 5510 once the registry reached 221 species (chlorine #917
    // plus the C1 metal sulfides); the growth is registry tables built once,
    // not per-step work.
    // 2026-11-25, profiled with dhat on a Kaggle CPU kernel: of 5520 blocks,
    // 4934 were the FIRST kinetics::advance and 10 the second. The first
    // call builds `registered_proton_donor_amount`'s one-time cache by
    // parsing every registry formula, which is why the count scales with
    // the registry size. stoich::strip_states allocated on every one of its
    // seven str::replace calls even with nothing to replace (2136 blocks);
    // guarding them brought the workload to 3643 (3742 after #922 added five
    // species). Budget tightened to match. 4050 after the complex-salts lane
    // added seven species and #926 eight more (the same once-built registry
    // tables). The chromium(VI) ions (2026-11-26) measured 4012 on their own
    // branch (+270 over the shared base); summed with the 4050 that is about
    // 4320, so the budget moved past it. Sweep D (2026-12-02) added two
    // registry species and measured 4404 on the Kaggle gate: the same
    // once-built registry tables, so the budget moves to 4500. WS-A
    // (2026-12-03) added the 177-row bulk reagent set, which is on the shelf
    // (`all_species`) and therefore in the same one-time proton-donor
    // formula cache: 8094 blocks on CI, about 21 per new species, all built
    // once on the first kinetics call. Budget moves to 8500. Six metal
    // oxalates (2026-12-23) add their share of the same table: 8638.
    // Dolomite, formic acid and the Coast Guard and boiling tables: 9260.
    // The liquid expansion and mixing tables are read on the first volume:
    // 11622. The measured strong solutions (58 rows of points) are read there
    // too: 33818, and with the solubility curves of molecules and borax 36884. All of it is built once, so the second call has its own,
    // tight budget.
    assert!(second < 30, "a repeated advance allocated {second} blocks");
    assert!(
        stats.total_blocks < 40_000,
        "combined workload allocated {} blocks — investigate hot spots",
        stats.total_blocks
    );
}
