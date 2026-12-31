//! Upstream audit validation, repository scanning, and stale-judgement checks.

use std::collections::BTreeSet;
use std::path::Path;

use super::scanner::{excerpt, flatten, names_source, scan_rust};
use super::{
    Audit, Finding, Kind, Report, Role, Surface, Upstream, Verdict, POLICY, SCHEMA_VERSION,
};

impl Audit {
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|error| format!("could not parse audit: {error}"))
    }

    /// Problems with the audit FILE. These always fail, reporting mode or not:
    /// the file is this change's own, and nothing else is waiting on it.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.schema != SCHEMA_VERSION {
            problems.push(format!(
                "schema: expected {SCHEMA_VERSION}, found {}",
                self.schema
            ));
        }
        if self.policy != POLICY {
            problems.push(format!(
                "policy: expected '{POLICY}', found '{}'",
                self.policy
            ));
        }
        if self.checked.trim().is_empty() {
            problems.push("checked: the audit must say when it was checked".to_string());
        }
        let mut ids = BTreeSet::new();
        for upstream in &self.upstreams {
            let id = &upstream.id;
            if id.trim().is_empty() {
                problems.push("upstream: empty id".to_string());
                continue;
            }
            if !ids.insert(id.clone()) {
                problems.push(format!("upstream '{id}': duplicate id"));
            }
            for (field, value) in [
                ("name", &upstream.name),
                ("licence", &upstream.licence),
                ("terms", &upstream.terms),
                ("note", &upstream.note),
            ] {
                if value.trim().is_empty() {
                    problems.push(format!("upstream '{id}': {field} must not be empty"));
                }
            }
            if upstream.names.iter().all(|n| n.trim().is_empty()) {
                problems.push(format!(
                    "upstream '{id}': names must carry at least one spelling, or the lint cannot see it"
                ));
            }
            // The rule, as a structural invariant: a refused row may not have a
            // surface it is allowed to touch.
            if upstream.verdict.refuses_claims() && !upstream.may_touch.is_empty() {
                problems.push(format!(
                    "upstream '{id}': verdict is {} but may_touch lists {:?}",
                    upstream.verdict.label(),
                    upstream.may_touch
                ));
            }
            if (upstream.verdict.may_support_a_shipped_claim() || upstream.verdict.is_oracle_only())
                && upstream.may_touch.is_empty()
            {
                problems.push(format!(
                    "upstream '{id}': verdict is {} but may_touch is empty — say what it may touch",
                    upstream.verdict.label()
                ));
            }
            // A build-time oracle may check a number; it may not BE one. If a
            // row says oracle-only and then lists a shipping surface, the
            // verdict and the permission disagree and the verdict is the one
            // that was reviewed.
            if upstream.verdict.is_oracle_only()
                && upstream
                    .may_touch
                    .iter()
                    .any(|surface| !matches!(surface.as_str(), "build-oracle" | "template-mining"))
            {
                problems.push(format!(
                    "upstream '{id}': oracle-only may touch only build-oracle/template-mining, not {:?}",
                    upstream.may_touch
                ));
            }
            // A declared ceiling is legal ONLY where the refusal is about
            // bulk dependence. Otherwise a row could be cleared by deciding
            // to accept N claims on a source nobody has permission to use at
            // all, which is the `may_touch` failure mode wearing a number.
            if upstream.cite_at_most > 0 && !upstream.verdict.refuses_for_bulk() {
                problems.push(format!(
                    "upstream '{id}': cite_at_most is {} but the verdict is {} — a ceiling is \
                     only meaningful where the refusal is bulk dependence, and attribution \
                     cannot create a permission",
                    upstream.cite_at_most,
                    upstream.verdict.label()
                ));
            }
            if upstream.cite_at_most > 0 && upstream.cite_at_most_reason.trim().len() < 40 {
                problems.push(format!(
                    "upstream '{id}': cite_at_most is {} and must say, in a sentence, how many \
                     claims this project accepts on this work and why",
                    upstream.cite_at_most
                ));
            }
            if upstream.cite_at_most == 0 && !upstream.cite_at_most_reason.trim().is_empty() {
                problems.push(format!(
                    "upstream '{id}': cite_at_most_reason is set but cite_at_most is 0 — a \
                     reason for a ceiling nobody declared"
                ));
            }
            // A row inherited from PLAN.md's table asserts a date the terms
            // were read. A row proposed HERE deliberately has none, and says so.
            if upstream.in_plan_table && upstream.retrieved.trim().is_empty() {
                problems.push(format!(
                    "upstream '{id}': in_plan_table rows must carry the date their terms were read"
                ));
            }
        }
        for (index, citation) in self.citations.iter().enumerate() {
            if citation.upstreams.is_empty() {
                problems.push(format!(
                    "citation[{index}] for '{}': lists no upstream",
                    citation.subject
                ));
            }
            for named in &citation.upstreams {
                if !ids.contains(named) {
                    problems.push(format!("citation[{index}]: unknown upstream '{named}'"));
                } else if let Some(up) = self.upstreams.iter().find(|u| &u.id == named) {
                    if !up.verdict.refuses_claims() {
                        problems.push(format!(
                            "citation[{index}]: upstream '{}' is {}, which refuses nothing — the judgement judges nothing",
                            up.id,
                            up.verdict.label()
                        ));
                    }
                    // A locator is the instrument that makes an attributed
                    // claim ordinary practice, and it only does that where
                    // the refusal is about bulk. Set anywhere else it is
                    // inert, and inert-looking-like-diligence is the thing
                    // this file refuses everywhere else.
                    if !citation.locator.trim().is_empty() && !up.verdict.refuses_for_bulk() {
                        problems.push(format!(
                            "citation[{index}] for '{}': locator is set for '{}', which is {} — \
                             a page cannot cure a permission, so the locator would do nothing",
                            citation.subject,
                            up.id,
                            up.verdict.label()
                        ));
                    }
                }
            }
            if citation.role != Role::Claims && !citation.locator.trim().is_empty() {
                problems.push(format!(
                    "citation[{index}] for '{}': locator is only meaningful on role = \"claims\", \
                     not on \"{}\"",
                    citation.subject,
                    citation.role.label()
                ));
            }
            if citation.reason.trim().len() < 40 {
                problems.push(format!(
                    "citation[{index}] for '{}': reason must say WHY this role is the right one, \
                     in a sentence",
                    citation.subject
                ));
            }
        }
        problems
    }

    /// The reviewed judgement covering this (surface, subject, upstream), if
    /// one exists. `matching`, when set, narrows the row to strings that
    /// contain it — which is how a Rust judgement stops covering a whole file.
    pub(super) fn judgement_for(
        &self,
        surface: Surface,
        subject: &str,
        upstream: &str,
        text: &str,
    ) -> Option<usize> {
        self.citations.iter().position(|c| {
            c.surface == surface
                && c.subject == subject
                && c.upstreams.iter().any(|u| u == upstream)
                && (c.matching.trim().is_empty() || text.contains(c.matching.trim()))
        })
    }

    /// Every upstream that `text` names, refused or not.
    pub(super) fn named_by(&self, text: &str) -> Vec<&Upstream> {
        self.upstreams
            .iter()
            .filter(|u| u.names.iter().any(|n| names_source(text, n)))
            .collect()
    }

    /// Apply the reviewed judgement, if any, to one match. `None` means the
    /// match is cleared and is not a finding.
    ///
    /// Everything the 2026-09-14 rule added to this lint is in these fifteen
    /// lines, and it is worth saying what they do NOT do: nothing here reads
    /// the citation. A role is a human judgement recorded in data, exactly as
    /// an excuse was, and the lint can check that it still matches a real
    /// string and never that it is true.
    pub(super) fn judge(
        &self,
        report: &mut Report,
        surface: Surface,
        subject: &str,
        upstream: &Upstream,
        text: &str,
    ) -> Option<Kind> {
        let Some(index) = self.judgement_for(surface, subject, &upstream.id, text) else {
            return Some(Kind::Undeclared);
        };
        report.used_citations.insert(index);
        let citation = &self.citations[index];
        match citation.role {
            Role::Mentioned => {
                *report
                    .mentioned
                    .entry(format!("{subject} / {}", upstream.id))
                    .or_default() += 1;
                None
            }
            Role::Via => Some(Kind::Via),
            Role::Claims => {
                // Two ways an attributed claim fails to be ordinary practice:
                // the refusal is not about bulk, so no page can cure it; or
                // there is no page, so it is not attribution.
                if !upstream.verdict.refuses_for_bulk() || citation.locator.trim().is_empty() {
                    return Some(Kind::Claimed);
                }
                report
                    .attributed
                    .entry(format!("{} / {}", surface.label(), upstream.id))
                    .or_default()
                    .push(format!("{subject} — {}", citation.locator.trim()));
                None
            }
        }
    }

    /// Scan the Rust surface and the registry export.
    pub(crate) fn scan(&self, root: &Path) -> Report {
        let mut report = Report::default();
        let mut rust_files: Vec<std::path::PathBuf> = Vec::new();
        collect_rust(&root.join("crates"), &mut rust_files);
        rust_files.sort();
        let mut rust_scanned = 0usize;
        for path in rust_files {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            for bound in scan_rust(&text) {
                rust_scanned += 1;
                let flat = flatten(&bound.text);
                for upstream in self.named_by(&flat) {
                    if !upstream.verdict.refuses_claims() {
                        if upstream.verdict.is_oracle_only() {
                            *report
                                .oracle_mentions
                                .entry(upstream.id.clone())
                                .or_default() += 1;
                        } else if upstream.verdict == Verdict::DecisionRequired {
                            *report
                                .open_questions
                                .entry(upstream.id.clone())
                                .or_default() += 1;
                        }
                        continue;
                    }
                    let Some(kind) =
                        self.judge(&mut report, Surface::Rust, &relative, upstream, &flat)
                    else {
                        continue;
                    };
                    report.findings.push(Finding {
                        kind,
                        surface: Surface::Rust,
                        subject: relative.clone(),
                        line: bound.line,
                        upstream: upstream.id.clone(),
                        verdict: upstream.verdict.label(),
                        excerpt: excerpt(&bound.text),
                    });
                }
            }
        }
        report.scanned.insert("rust", rust_scanned);

        let registry = root.join("data/registry/registry-source-v1.json");
        let mut registry_scanned = 0usize;
        if let Ok(text) = std::fs::read_to_string(&registry) {
            if let Ok(doc) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(sources) = doc.get("sources").and_then(|s| s.as_array()) {
                    for source in sources {
                        let id = source.get("id").and_then(|v| v.as_str()).unwrap_or("");
                        let citation = source
                            .get("citation")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        registry_scanned += 1;
                        let flat = flatten(citation);
                        let named = self.named_by(&flat);
                        if named.is_empty() {
                            report.unjudged += 1;
                        }
                        for upstream in named {
                            if !upstream.verdict.refuses_claims() {
                                if upstream.verdict.is_oracle_only() {
                                    *report
                                        .oracle_mentions
                                        .entry(upstream.id.clone())
                                        .or_default() += 1;
                                } else if upstream.verdict == Verdict::DecisionRequired {
                                    *report
                                        .open_questions
                                        .entry(upstream.id.clone())
                                        .or_default() += 1;
                                }
                                continue;
                            }
                            let Some(kind) =
                                self.judge(&mut report, Surface::Registry, id, upstream, &flat)
                            else {
                                continue;
                            };
                            report.findings.push(Finding {
                                kind,
                                surface: Surface::Registry,
                                subject: id.to_string(),
                                line: 0,
                                upstream: upstream.id.clone(),
                                verdict: upstream.verdict.label(),
                                excerpt: excerpt(citation),
                            });
                        }
                    }
                }
            }
        }
        report.scanned.insert("registry", registry_scanned);

        // Bulk dependence, computed last because it is a property of the
        // whole surface rather than of any one string. ONE finding per
        // (surface, source) that is over its declared ceiling, not one per
        // citation: the offence is the leaning, and counting each lean would
        // make a single decision read as twenty.
        for surface in [Surface::Rust, Surface::Registry] {
            for upstream in &self.upstreams {
                let key = format!("{} / {}", surface.label(), upstream.id);
                // Take the count, not the Vec: the push below needs `report`
                // mutably and a live borrow of `attributed` would forbid it.
                let Some(count) = report.attributed.get(&key).map(Vec::len) else {
                    continue;
                };
                if count <= upstream.cite_at_most {
                    continue;
                }
                report.findings.push(Finding {
                    kind: Kind::Bulk,
                    surface,
                    subject: format!("({count} attributed claims on this work)"),
                    line: 0,
                    upstream: upstream.id.clone(),
                    verdict: upstream.verdict.label(),
                    excerpt: format!(
                        "{count} attributed claims rest on this work; the row declares \
                         cite_at_most = {}",
                        upstream.cite_at_most
                    ),
                });
            }
        }

        report.findings.sort();
        report
    }

    /// A judgement that covers nothing is a claim of diligence with nothing
    /// behind it, so it expires loudly rather than quietly.
    pub(super) fn stale_judgements(&self, report: &Report) -> Vec<String> {
        self.citations
            .iter()
            .enumerate()
            .filter(|(index, _)| !report.used_citations.contains(index))
            .map(|(index, citation)| {
                format!(
                    "citation[{index}]: '{}' / {:?} as {} on the {} surface matched nothing — \
                     delete it or fix its subject",
                    citation.subject,
                    citation.upstreams,
                    citation.role.label(),
                    citation.surface.label()
                )
            })
            .collect()
    }
}

fn collect_rust(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name == "target" || name == "vendor" || name.starts_with('.') {
                continue;
            }
            collect_rust(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}
