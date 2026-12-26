//! Run with --example replay_profile. Set KERO_ALLOCATIONS=1 for a separate
//! heap profile. Timings under allocation instrumentation are meaningless.
use kerotakis_core::{script::parse_op, Bench, Event};
use serde::Deserialize;
use std::{collections::BTreeMap, hint::black_box, time::Instant};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

#[derive(Deserialize)]
struct Workload {
    setup: String,
    repeat: String,
    count: usize,
}

fn replay(text: &str) {
    let mut bench = Bench::new();
    for line in text.lines() {
        let events = bench.step(parse_op(line).unwrap().unwrap()).unwrap();
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::SolverFailed { .. } | Event::SafetyVeto { .. })),
            "{line}: {events:?}"
        );
    }
    black_box(bench);
}

fn main() {
    let cases: BTreeMap<String, Workload> =
        serde_json::from_str(include_str!("../../../tools/bench-workloads.json")).unwrap();
    let profile = std::env::var_os("KERO_ALLOCATIONS").is_some();
    let _profiler = profile.then(|| dhat::Profiler::builder().testing().build());
    for (name, case) in cases {
        let text = format!(
            "{}\n{}",
            case.setup,
            format!("{}\n", case.repeat).repeat(case.count)
        );
        replay(&text);
        if profile {
            let start = dhat::HeapStats::get();
            replay(&text);
            let end = dhat::HeapStats::get();
            println!(
                "{name} blocks={} bytes={}",
                end.total_blocks - start.total_blocks,
                end.total_bytes - start.total_bytes
            );
        } else {
            let mut timings = [0; 11];
            for time in &mut timings {
                let start = Instant::now();
                replay(&text);
                *time = start.elapsed().as_micros();
            }
            timings.sort_unstable();
            println!("{name} median_us={} max_us={}", timings[5], timings[10]);
        }
    }
}
