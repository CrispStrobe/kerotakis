use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(test)]
use kerotakis_codex::curiosity::CuriosityPrompt;
use kerotakis_codex::curiosity::{load_manifest, ActionFamily, AgeBand, Disposition};
#[cfg(test)]
use kerotakis_core::script::parse_op_typed;
#[cfg(test)]
use kerotakis_core::{Bench, PermissiveScreen, SolverRouteKind, SolverRouteOutcome};
use kerotakis_core::{Event, SolverRoute, SolverStack};
use serde::{Deserialize, Serialize};

const DEFAULT_MANIFEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/coverage/curiosity-v1/manifest.toml"
);
const DEFAULT_BASELINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/coverage/curiosity-v1/baseline.toml"
);
const BASELINE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize)]
pub(crate) struct CuriosityReport {
    schema_version: u32,
    corpus: String,
    smoke_only: bool,
    prompts: Vec<PromptResult>,
    by_observed: BTreeMap<Disposition, usize>,
    by_action: BTreeMap<ActionFamily, BTreeMap<Disposition, usize>>,
    by_material_class: BTreeMap<String, BTreeMap<Disposition, usize>>,
    by_age_band: BTreeMap<AgeBand, BTreeMap<Disposition, usize>>,
    by_owning_task: BTreeMap<String, BTreeMap<Disposition, usize>>,
    unmet_requirements: usize,
    /// WORLD/coverage: the unmet-requirement count split into the two
    /// populations it conflates. One number cannot be acted on; these two
    /// have different owners and opposite meanings.
    unmet_split: RequirementSplit,
    failures: Vec<PromptFailure>,
    baseline_drift: Vec<BaselineDrift>,
}

/// An unmet requirement is two different things wearing one label.
///
/// A prompt's `expected` is a REQUIREMENT on the engine: the grade its
/// answer must at least reach. Two populations can fail one, and they are
/// not the same event, so they are never summed.
///
/// There used to be a third — `engine_gained`, for a corpus that said
/// `missing` where the engine now answers. It is gone because its cause is
/// gone: `expected` was doing double duty as a prediction, and `missing`
/// only ever made sense in that reading. As a requirement it says the
/// engine must stay silent, which nothing does. `lint` rejects it at load
/// now, so this bucket cannot be reached; what the engine actually does is
/// the baseline's job, and the baseline is drift-gated.
#[derive(Debug, Default, Serialize)]
struct RequirementSplit {
    /// Corpus claimed an answer; the engine stood aside. Named for what was
    /// OBSERVED, not for a cause: the reason is not established here, and
    /// early evidence says these are not one thing either. A script may
    /// never reach the capability it names (four gas-test prompts test an
    /// open vessel, so the gas has left before the test runs), the
    /// capability may genuinely be absent, or the honest answer may be a
    /// negative that the engine is right to give and wrong to call
    /// `not-yet-modeled`. This is the tail worth WORKING, not a count of
    /// missing features.
    engine_stood_aside: usize,
    /// The engine answered, and the answer does not reach the grade the
    /// row requires: a required quantity came back as a hand-wave, or a
    /// required answer came back as a refusal. NOT a route difference —
    /// two answers of the same grade by different routes now MEET the
    /// requirement and are not counted at all.
    below_required_grade: usize,
}

impl RequirementSplit {
    /// Record one unmet requirement. Which population it belongs to is
    /// decided by where `Missing` sits: the engine stood aside if the
    /// requirement got nothing, and otherwise it answered below the grade
    /// the row required.
    fn record(&mut self, required: Disposition, observed: Disposition) {
        debug_assert_ne!(
            required,
            Disposition::Missing,
            "`expected` is a requirement and cannot require silence; lint rejects it at load"
        );
        match (required, observed) {
            (_, Disposition::Missing) => self.engine_stood_aside += 1,
            _ => self.below_required_grade += 1,
        }
    }
}

#[derive(Debug, Serialize)]
struct PromptResult {
    id: String,
    owning_task: String,
    expected: Option<Disposition>,
    observed: Disposition,
    reason_code: String,
    routes: Vec<SolverRoute>,
    /// Actual model-limit events, retained beside observations and routes.
    /// A qualitative phase observation must not hide an unsupported burn.
    limitations: Vec<Event>,
}

#[derive(Debug, Clone, Serialize)]
struct PromptFailure {
    id: String,
    owning_task: String,
    outcome: BaselineOutcome,
    reason_code: String,
    detail: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum BaselineOutcome {
    Computed,
    Curated,
    Qualitative,
    Boundary,
    Missing,
    SolverFailure,
    ExecutionFailure,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct BaselineObservation {
    id: String,
    owning_task: String,
    outcome: BaselineOutcome,
    reason_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct CuriosityBaseline {
    schema_version: u32,
    corpus: String,
    engine_profile: String,
    observation: Vec<BaselineObservation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
enum BaselineDriftKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, Serialize)]
struct BaselineDrift {
    id: String,
    kind: BaselineDriftKind,
    baseline: Option<BaselineObservation>,
    observed: Option<BaselineObservation>,
}

fn parse_phases_args(args: &[String]) -> Option<(&str, Option<f64>)> {
    let parse_finite = |raw: &str| raw.parse::<f64>().ok().filter(|v| v.is_finite());
    match args {
        [_, key] => Some((key.as_str(), None)),
        [_, key, flag, value] if flag == "--curve-c" => {
            Some((key.as_str(), Some(parse_finite(value)?)))
        }
        [_, key, flag_value] => {
            let value = flag_value.strip_prefix("--curve-c=")?;
            Some((key.as_str(), Some(parse_finite(value)?)))
        }
        _ => None,
    }
}

pub(crate) fn command(args: &[String], build_stack: fn() -> SolverStack) {
    if args.first().map(String::as_str) == Some("phases") {
        use kerotakis_phreeqc::phase_selection::{selection, selection_at_curve_c};
        let report = parse_phases_args(args).and_then(|(key, curve_c)| match curve_c {
            Some(c) => selection_at_curve_c(key, c),
            None => selection(key),
        });
        if let Some(report) = report {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).expect("phase report serializes")
            );
            return;
        }
        eprintln!(
            "usage: kero coverage phases SOLID [--curve-c CELSIUS] (within the salt curve range)"
        );
        std::process::exit(2);
    }
    if args.first().map(String::as_str) != Some("curiosity") {
        eprintln!(
            "usage: kero coverage curiosity [--json] [--smoke] [--check] \
             [--manifest FILE] [--baseline FILE] [--emit-baseline]"
        );
        std::process::exit(2);
    }
    let json = args.iter().any(|arg| arg == "--json");
    let smoke_only = args.iter().any(|arg| arg == "--smoke");
    let check = args.iter().any(|arg| arg == "--check");
    let emit_baseline = args.iter().any(|arg| arg == "--emit-baseline");
    let manifest = flag_value(args, "--manifest")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_MANIFEST));
    let baseline_path = flag_value(args, "--baseline")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BASELINE));
    let mut report = run(&manifest, smoke_only, build_stack()).unwrap_or_else(|error| {
        eprintln!("kero coverage curiosity: {error}");
        std::process::exit(1);
    });

    if emit_baseline {
        if smoke_only {
            eprintln!("kero coverage curiosity: --emit-baseline requires the full corpus");
            std::process::exit(2);
        }
        println!(
            "{}",
            toml::to_string_pretty(&report.baseline()).expect("baseline serializes")
        );
        return;
    }

    match load_baseline(&baseline_path) {
        Ok(baseline) => match compare_baseline(&baseline, &report) {
            Ok(drift) => report.baseline_drift = drift,
            Err(error) => {
                eprintln!("kero coverage curiosity: {error}");
                std::process::exit(1);
            }
        },
        Err(error) if check => {
            eprintln!("kero coverage curiosity: {error}");
            std::process::exit(1);
        }
        Err(_) => {}
    }

    if json {
        println!(
            "{}",
            serde_json::to_string(&report).expect("coverage report serializes")
        );
    } else {
        println!(
            "curiosity {}: {} prompts{}",
            report.corpus,
            report.prompts.len(),
            if smoke_only { " (smoke)" } else { "" }
        );
        for disposition in Disposition::ALL {
            println!(
                "  {:<12} {}",
                disposition_name(disposition),
                report.by_observed[&disposition]
            );
        }
        println!("  unmet requirements: {}", report.unmet_requirements);
        // Split, because the two are not the same event: one is a
        // capability the corpus asserts and the engine does not have, the
        // other is an answer that does not reach the grade the row asks
        // for.
        println!(
            "    engine stood aside (corpus claimed it): {}",
            report.unmet_split.engine_stood_aside
        );
        println!(
            "    answered below the required grade:     {}",
            report.unmet_split.below_required_grade
        );
        // Both columns are backlog now, so both are worth naming row by
        // row. Under equality this list was seven populations long and
        // could not be read; under a floor it is short enough that the
        // reader of a CI log can see the whole tail without re-running 500
        // prompts to find out which rows it means.
        for result in report.prompts.iter().filter(|r| {
            r.expected
                .is_some_and(|required| !meets_requirement(required, r.observed))
        }) {
            println!(
                "      {} [{}] requires {}, observed {} ({})",
                result.id,
                result.owning_task,
                result.expected.map(disposition_name).unwrap_or("nothing"),
                disposition_name(result.observed),
                result.reason_code
            );
        }
        println!("  solver/runtime failures: {}", report.failures.len());
        for failure in &report.failures {
            println!(
                "    {} [{}]: {}",
                failure.id, failure.reason_code, failure.detail
            );
        }
        println!("  baseline drift: {}", report.baseline_drift.len());
        for drift in &report.baseline_drift {
            println!("    {}: {:?}", drift.id, drift.kind);
            // Both rows in full, because the reader of this line is
            // usually a CI log: the box that ran the corpus is not the
            // box the maintainer is sitting at, and a drift line that
            // names only the id sends them off to re-run 500 prompts to
            // learn what changed.
            if let Some(baseline) = &drift.baseline {
                println!(
                    "      baseline: {}",
                    serde_json::to_string(baseline).unwrap_or_default()
                );
            }
            if let Some(observed) = &drift.observed {
                println!(
                    "      observed: {}",
                    serde_json::to_string(observed).unwrap_or_default()
                );
            }
        }
    }
    if check && !report.baseline_drift.is_empty() {
        std::process::exit(1);
    }
}

pub(crate) fn run(
    manifest_path: &Path,
    smoke_only: bool,
    mut stack: SolverStack,
) -> Result<CuriosityReport, String> {
    let corpus = load_manifest(manifest_path)?;
    let problems = corpus.lint();
    if !problems.is_empty() {
        return Err(format!("corpus lint failed:\n{}", problems.join("\n")));
    }

    let mut results = Vec::new();
    let mut by_observed = Disposition::ALL
        .into_iter()
        .map(|disposition| (disposition, 0))
        .collect::<BTreeMap<_, _>>();
    let mut unmet_requirements = 0;
    let mut unmet_split = RequirementSplit::default();
    let mut failures = Vec::new();
    let mut by_action = BTreeMap::new();
    let mut by_material_class = BTreeMap::new();
    let mut by_age_band = BTreeMap::new();
    let mut by_owning_task = BTreeMap::new();
    for prompt in corpus
        .prompts
        .iter()
        .filter(|prompt| !smoke_only || corpus.is_smoke(prompt))
    {
        match execute_prompt(prompt, &mut stack) {
            Ok(result) => {
                *by_observed.entry(result.observed).or_default() += 1;
                increment_group(&mut by_action, prompt.action, result.observed);
                increment_group(
                    &mut by_material_class,
                    prompt.material_class.clone(),
                    result.observed,
                );
                increment_group(&mut by_age_band, prompt.age_band, result.observed);
                increment_group(
                    &mut by_owning_task,
                    prompt.owning_task.clone(),
                    result.observed,
                );
                // A prompt that states no requirement cannot fail to meet
                // one. Before `expected` became prescriptive, 202 prompts
                // carried `missing` here and 64 of them counted as
                // mismatches against a requirement nobody had made.
                if let Some(required) = result.expected {
                    if !meets_requirement(required, result.observed) {
                        unmet_requirements += 1;
                        unmet_split.record(required, result.observed);
                    }
                }
                results.push(result);
            }
            Err(error) => failures.push(error),
        }
    }

    Ok(CuriosityReport {
        schema_version: corpus.manifest.schema_version,
        corpus: corpus.manifest.id,
        smoke_only,
        prompts: results,
        by_observed,
        by_action,
        by_material_class,
        by_age_band,
        by_owning_task,
        unmet_requirements,
        unmet_split,
        failures,
        baseline_drift: Vec::new(),
    })
}

impl CuriosityReport {
    fn baseline(&self) -> CuriosityBaseline {
        let mut observations = BTreeMap::new();
        for prompt in &self.prompts {
            observations.insert(
                prompt.id.clone(),
                BaselineObservation {
                    id: prompt.id.clone(),
                    owning_task: prompt.owning_task.clone(),
                    outcome: prompt.observed.into(),
                    reason_code: prompt.reason_code.clone(),
                },
            );
        }
        for failure in &self.failures {
            observations.insert(
                failure.id.clone(),
                BaselineObservation {
                    id: failure.id.clone(),
                    owning_task: failure.owning_task.clone(),
                    outcome: failure.outcome,
                    reason_code: failure.reason_code.clone(),
                },
            );
        }
        CuriosityBaseline {
            schema_version: BASELINE_SCHEMA_VERSION,
            corpus: self.corpus.clone(),
            engine_profile: "kerotakis-native-v1".to_string(),
            observation: observations.into_values().collect(),
        }
    }
}

impl From<Disposition> for BaselineOutcome {
    fn from(value: Disposition) -> Self {
        match value {
            Disposition::Computed => Self::Computed,
            Disposition::Curated => Self::Curated,
            Disposition::Qualitative => Self::Qualitative,
            Disposition::Boundary => Self::Boundary,
            Disposition::Missing => Self::Missing,
        }
    }
}

fn load_baseline(path: &Path) -> Result<CuriosityBaseline, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("reading baseline {}: {error}", path.display()))?;
    let baseline: CuriosityBaseline = toml::from_str(&text)
        .map_err(|error| format!("parsing baseline {}: {error}", path.display()))?;
    if baseline.schema_version != BASELINE_SCHEMA_VERSION {
        return Err(format!(
            "baseline schema {} is unsupported (expected {BASELINE_SCHEMA_VERSION})",
            baseline.schema_version
        ));
    }
    if baseline.observation.len() != 500 {
        return Err(format!(
            "baseline has {} observations; expected exactly 500",
            baseline.observation.len()
        ));
    }
    let ids = baseline
        .observation
        .iter()
        .map(|observation| &observation.id)
        .collect::<std::collections::BTreeSet<_>>();
    if ids.len() != baseline.observation.len() {
        return Err("baseline contains duplicate prompt ids".to_string());
    }
    Ok(baseline)
}

fn compare_baseline(
    baseline: &CuriosityBaseline,
    report: &CuriosityReport,
) -> Result<Vec<BaselineDrift>, String> {
    if baseline.corpus != report.corpus {
        return Err(format!(
            "baseline corpus '{}' does not match report '{}'",
            baseline.corpus, report.corpus
        ));
    }
    let baseline_by_id = baseline
        .observation
        .iter()
        .map(|observation| (observation.id.as_str(), observation))
        .collect::<BTreeMap<_, _>>();
    let observed = report.baseline();
    let observed_by_id = observed
        .observation
        .iter()
        .map(|observation| (observation.id.as_str(), observation))
        .collect::<BTreeMap<_, _>>();
    let mut drift = Vec::new();
    for (id, observation) in &observed_by_id {
        match baseline_by_id.get(id) {
            None => drift.push(BaselineDrift {
                id: (*id).to_string(),
                kind: BaselineDriftKind::Added,
                baseline: None,
                observed: Some((*observation).clone()),
            }),
            Some(expected) if *expected != *observation => drift.push(BaselineDrift {
                id: (*id).to_string(),
                kind: BaselineDriftKind::Changed,
                baseline: Some((*expected).clone()),
                observed: Some((*observation).clone()),
            }),
            Some(_) => {}
        }
    }
    if !report.smoke_only {
        for (id, observation) in baseline_by_id {
            if !observed_by_id.contains_key(id) {
                drift.push(BaselineDrift {
                    id: id.to_string(),
                    kind: BaselineDriftKind::Removed,
                    baseline: Some(observation.clone()),
                    observed: None,
                });
            }
        }
    }
    drift.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(drift)
}

fn increment_group<K: Ord>(
    groups: &mut BTreeMap<K, BTreeMap<Disposition, usize>>,
    key: K,
    disposition: Disposition,
) {
    *groups
        .entry(key)
        .or_insert_with(|| Disposition::ALL.into_iter().map(|kind| (kind, 0)).collect())
        .entry(disposition)
        .or_default() += 1;
}

mod execute;
#[cfg(test)]
use execute::{
    curated_event_routes, observed_phase_change, single_substance_phase_observation,
    unsupported_observation,
};
use execute::{disposition_name, execute_prompt, meets_requirement};

fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .map(String::as_str)
}

#[cfg(test)]
mod tests;
