//! CLI entry point and terminal report formatter for `kero provenance upstreams`.

use std::collections::BTreeMap;
use std::path::Path;

use super::{Audit, Finding, Surface, Upstream, Verdict};

// ----------------------------------------------------------------- command --

pub(crate) fn upstreams_command(audit_path: &str, root: &str, fail: bool) -> ! {
    let text = std::fs::read_to_string(audit_path).unwrap_or_else(|error| {
        eprintln!("kero provenance upstreams: cannot read {audit_path}: {error}");
        std::process::exit(1);
    });
    let audit = Audit::parse(&text).unwrap_or_else(|error| {
        eprintln!("kero provenance upstreams: {audit_path}: {error}");
        std::process::exit(1);
    });
    let problems = audit.problems();
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("kero provenance upstreams: {audit_path}: {problem}");
        }
        eprintln!(
            "kero provenance upstreams: {} problem{} in the audit itself",
            problems.len(),
            if problems.len() == 1 { "" } else { "s" }
        );
        std::process::exit(1);
    }

    let report = audit.scan(Path::new(root));
    let stale = audit.stale_judgements(&report);
    for problem in &stale {
        eprintln!("kero provenance upstreams: {audit_path}: {problem}");
    }

    let refused: Vec<&Upstream> = audit
        .upstreams
        .iter()
        .filter(|u| u.verdict.refuses_claims())
        .collect();
    let open: Vec<&Upstream> = audit
        .upstreams
        .iter()
        .filter(|u| u.verdict == Verdict::DecisionRequired)
        .collect();

    println!(
        "provenance upstreams: {} audited sources ({} refused, {} open questions), checked {}",
        audit.upstreams.len(),
        refused.len(),
        open.len(),
        audit.checked
    );

    // Per surface, then per upstream, then the strings. A count with no names
    // beside it cannot be worked down, and working it down is the point.
    for surface in [Surface::Rust, Surface::Registry] {
        let here: Vec<&Finding> = report
            .findings
            .iter()
            .filter(|f| f.surface == surface)
            .collect();
        let scanned = report.scanned.get(surface.label()).copied().unwrap_or(0);
        println!(
            "\n  {} surface: {} of {} value-bound provenance strings name a refused upstream",
            surface.label(),
            here.len(),
            scanned
        );
        let mut by_upstream: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
        for finding in &here {
            by_upstream
                .entry(finding.upstream.as_str())
                .or_default()
                .push(finding);
        }
        for (upstream, findings) in &by_upstream {
            println!(
                "    {upstream} ({}): {}",
                findings[0].verdict,
                findings.len()
            );
            let mut by_subject: BTreeMap<(&str, &str), usize> = BTreeMap::new();
            for finding in findings {
                *by_subject
                    .entry((finding.kind.label(), finding.subject.as_str()))
                    .or_default() += 1;
            }
            for ((kind, subject), count) in &by_subject {
                println!("      {count:4}  [{kind}] {subject}");
            }
        }
        if surface == Surface::Registry && report.unjudged > 0 {
            println!(
                "    (blind spot: {} of {scanned} citations name no audited source at all — \
                 unjudged, not clean)",
                report.unjudged
            );
        }
    }

    if !report.mentioned.is_empty() {
        let total: usize = report.mentioned.values().sum();
        println!(
            "\n  cleared as role = \"mentioned\" by a reviewed [[citation]] row ({total}) — \
             named as commentary, not claimed:"
        );
        for (what, count) in &report.mentioned {
            println!("    {count:4}  {what}");
        }
    }

    if !report.attributed.is_empty() {
        let total: usize = report.attributed.values().map(Vec::len).sum();
        println!(
            "\n  attributed dependence ({total}) — role = \"claims\" with a locator, on a work \
             refused for BULK. Not an offence under the 2026-09-14 rule; itemised anyway, \
             because this is what the project leans on:"
        );
        for (key, rows) in &report.attributed {
            let ceiling = key
                .split_once(" / ")
                .and_then(|(_, id)| audit.upstreams.iter().find(|u| u.id == id))
                .map_or(0, |u| u.cite_at_most);
            println!(
                "    {key}: {} of a declared cite_at_most = {ceiling}",
                rows.len()
            );
            for row in rows {
                println!("      - {row}");
            }
        }
    }

    if !report.oracle_mentions.is_empty() || !report.open_questions.is_empty() {
        println!("\n  named but not refused (reported apart from the headline):");
        for (id, count) in &report.oracle_mentions {
            println!("    {id} (oracle-only): {count} — may CHECK a number, never BE one");
        }
        for (id, count) in &report.open_questions {
            println!("    {id} (decision-required): {count} — licence question still open");
        }
    }

    let total = report.findings.len();
    println!();
    if total > 0 {
        let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
        for finding in &report.findings {
            *by_kind.entry(finding.kind.label()).or_default() += 1;
        }
        let parts: Vec<String> = by_kind
            .iter()
            .map(|(kind, count)| format!("{count} {kind}"))
            .collect();
        println!(
            "provenance upstreams: findings by kind — {}",
            parts.join(", ")
        );
    }
    if total == 0 && stale.is_empty() {
        println!(
            "provenance upstreams ok: no value-bound provenance string names a refused source"
        );
        std::process::exit(0);
    }
    let denominator: usize = report.scanned.values().sum();
    println!(
        "provenance upstreams: {total} finding{} over {denominator} value-bound provenance \
         strings examined.",
        if total == 1 { "" } else { "s" }
    );
    println!(
        "provenance upstreams: the figure to watch to zero is {total}. It is a COUNT, not a \
         rate, so adding well-sourced rows cannot move it; the surfaces overlap, so it is a \
         number of findings and not of distinct values; and if {denominator} falls alongside \
         it, citations are being deleted rather than values re-sourced."
    );
    let hard_fail = fail || std::env::var("KERO_PROVENANCE_UPSTREAMS_FAIL").is_ok_and(|v| v == "1");
    if hard_fail {
        eprintln!("provenance upstreams: failing, because --fail was asked for");
        std::process::exit(1);
    }
    println!(
        "provenance upstreams: REPORTING ONLY (exit 0). Pass --fail, or set \
         KERO_PROVENANCE_UPSTREAMS_FAIL=1, to make this a gate."
    );
    std::process::exit(0);
}
