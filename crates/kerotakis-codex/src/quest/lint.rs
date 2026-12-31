//! Quest directory loader and schema/mechanism linter.

use std::collections::BTreeSet;

use kerotakis_core::{species, SpeciesId};

use super::{parse_quantity, ClaimKind, QuestSpec, Registers};

/// Load every `*.toml` quest in a directory, sorted by id.
pub fn load_dir(dir: &std::path::Path) -> Result<Vec<QuestSpec>, String> {
    let mut specs = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let spec: QuestSpec =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        specs.push(spec);
    }
    specs.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(specs)
}

/// The reaction id a `reacted:` trigger names and the registry does not.
///
/// `None` for a trigger that is not a `reacted:` one, and for one whose id
/// is real. Only the dangling case is a problem, and only that case is
/// returned.
fn dangling_reaction(trigger: &str) -> Option<&str> {
    let id = trigger.strip_prefix("reacted:")?;
    (!crate::mechanism::reaction_exists(id)).then_some(id)
}

/// Run the mechanism check over one set of registers.
///
/// Every register is checked, not only `lv3`: a lv1 sentence is the one a
/// nine-year-old reads, and it is no less a claim about the engine for
/// being short.
fn mechanism_problems(
    quest: &str,
    at: &str,
    bound: Option<&str>,
    registers: &Registers,
    problems: &mut Vec<String>,
) {
    for (level, text) in [
        ("lv1", &registers.lv1),
        ("lv2", &registers.lv2),
        ("lv3", &registers.lv3),
    ] {
        for detail in crate::mechanism::problems(bound, text) {
            problems.push(format!("{quest}: {at} {level} {detail}"));
        }
    }
}

/// The lint: a quest that could lie, block, or corridor fails here.
pub fn lint(specs: &[QuestSpec]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut ids = BTreeSet::new();
    for spec in specs {
        let q = &spec.id;
        if !ids.insert(q.clone()) {
            problems.push(format!("{q}: duplicate quest id"));
        }
        if spec.claims.len() < 2 {
            problems.push(format!(
                "{q}: fewer than two claims — a single-claim quest is a \
                 corridor with a door at the end"
            ));
        }
        for (alias, real) in &spec.unknowns {
            if species::lookup(&SpeciesId::new(real)).is_none() {
                problems.push(format!(
                    "{q}: unknown '{alias}' maps to '{real}', not in the registry"
                ));
            }
            if species::lookup(&SpeciesId::new(alias)).is_some() {
                problems.push(format!(
                    "{q}: alias '{alias}' collides with a real registry species"
                ));
            }
        }
        let mut claim_ids = BTreeSet::new();
        for claim in &spec.claims {
            if !claim_ids.insert(claim.id.clone()) {
                problems.push(format!("{q}: duplicate claim id '{}'", claim.id));
            }
            match &claim.kind {
                ClaimKind::Event { matches } => {
                    let kind = matches.split(':').next().unwrap_or("");
                    if !crate::KNOWN_EVENT_KINDS.contains(&kind) {
                        problems.push(format!(
                            "{q}: claim '{}' matches unknown event kind '{kind}'",
                            claim.id
                        ));
                    }
                }
                ClaimKind::Value {
                    tolerance,
                    quantity,
                    vessel,
                    ..
                } => {
                    if *tolerance <= 0.0 {
                        problems.push(format!(
                            "{q}: claim '{}' has a non-positive tolerance — a \
                             value claim without slack is a lie about precision",
                            claim.id
                        ));
                    }
                    if let Err(e) = parse_quantity(quantity) {
                        problems.push(format!("{q}: claim '{}': {e}", claim.id));
                    }
                    if kerotakis_core::script::parse_vessel(vessel).is_err() {
                        problems.push(format!(
                            "{q}: claim '{}' names bad vessel '{vessel}'",
                            claim.id
                        ));
                    }
                }
                ClaimKind::Identify { alias } => {
                    if !spec.unknowns.contains_key(alias) {
                        problems.push(format!(
                            "{q}: claim '{}' identifies '{alias}' but the quest \
                             seals no such unknown",
                            claim.id
                        ));
                    }
                }
                // ── WORLD-005: the new objective kinds ──────────────────
                ClaimKind::Produce { produce, .. } => {
                    if species::lookup(&SpeciesId::new(produce)).is_none() {
                        problems.push(format!(
                            "{q}: claim '{}' asks for '{produce}', not in the registry",
                            claim.id
                        ));
                    }
                }
                ClaimKind::Separate { separate } => {
                    if *separate < 2 {
                        problems.push(format!(
                            "{q}: claim '{}' separates into {separate} — a \
                             separation of fewer than two components is not one",
                            claim.id
                        ));
                    }
                }
                ClaimKind::Compare {
                    compare, between, ..
                } => {
                    if between.len() != 2 {
                        problems.push(format!(
                            "{q}: claim '{}' compares {} vessels, not two",
                            claim.id,
                            between.len()
                        ));
                    }
                    for word in between {
                        if kerotakis_core::script::parse_vessel(word).is_err() {
                            problems.push(format!(
                                "{q}: claim '{}' names bad vessel '{word}'",
                                claim.id
                            ));
                        }
                    }
                    if let Err(e) = parse_quantity(compare) {
                        problems.push(format!("{q}: claim '{}': {e}", claim.id));
                    }
                }
                ClaimKind::Design { design } => {
                    if *design < 2 {
                        problems.push(format!(
                            "{q}: claim '{}' designs {design} stages — a train \
                             of fewer than two is not connected apparatus",
                            claim.id
                        ));
                    }
                }
                ClaimKind::Explain { explain } => {
                    if !spec.explanations.contains_key(explain) {
                        problems.push(format!(
                            "{q}: claim '{}' explains '{explain}', which has no \
                             entry in [explanations] — nothing could ever answer it",
                            claim.id
                        ));
                    }
                }
            }
        }
        for nudge in &spec.nudges {
            let kind = nudge.when.split(':').next().unwrap_or("");
            if !crate::KNOWN_EVENT_KINDS.contains(&kind) {
                problems.push(format!(
                    "{q}: nudge '{}' fires on unknown event kind '{kind}'",
                    nudge.id
                ));
            }
            // A `reacted:` trigger names a rate law by id, and until now
            // nothing checked that the id exists. A renamed law leaves a
            // nudge that can never fire, saying something about chemistry
            // nothing is any longer bound to — which is the same failure
            // as the stale sentence below, one layer down.
            if let Some(stale) = dangling_reaction(&nudge.when) {
                problems.push(format!(
                    "{q}: nudge '{}' fires on `reacted:{stale}`, which names no \
                     reaction in the kinetics registry — it can never fire, and \
                     its text is anchored to nothing",
                    nudge.id
                ));
            }
            mechanism_problems(
                q,
                &format!("nudge '{}'", nudge.id),
                crate::mechanism::bound_reaction(&nudge.when),
                &nudge.say,
                &mut problems,
            );
        }
        // Prose with no reaction behind it is still checked for a written
        // rate law, because writing one out is itself a claim that the
        // engine runs it.
        mechanism_problems(q, "title", None, &spec.title, &mut problems);
        mechanism_problems(q, "goal", None, &spec.goal, &mut problems);
        for claim in &spec.claims {
            let bound = match &claim.kind {
                ClaimKind::Event { matches } => crate::mechanism::bound_reaction(matches),
                _ => None,
            };
            mechanism_problems(
                q,
                &format!("claim '{}'", claim.id),
                bound,
                &claim.title,
                &mut problems,
            );
        }
        for (topic, answer) in &spec.explanations {
            for detail in crate::mechanism::problems(None, answer) {
                problems.push(format!("{q}: explanation '{topic}' {detail}"));
            }
        }
        for topic in spec.explanations.keys() {
            if !spec
                .claims
                .iter()
                .any(|c| matches!(&c.kind, ClaimKind::Explain { explain } if explain == topic))
            {
                problems.push(format!(
                    "{q}: [explanations] answers '{topic}', which no claim asks"
                ));
            }
        }

        // ── WORLD-004: schema v2. A route or discovery naming a claim
        // that does not exist is a mission that can never be finished, and
        // it must fail here rather than in front of a learner. ──────────
        let mut route_ids = BTreeSet::new();
        for route in &spec.routes {
            if !route_ids.insert(route.id.clone()) {
                problems.push(format!("{q}: duplicate route id '{}'", route.id));
            }
            if route.claims.is_empty() {
                problems.push(format!(
                    "{q}: route '{}' names no claims — an empty route is \
                     satisfied by doing nothing",
                    route.id
                ));
            }
            for id in &route.claims {
                if !claim_ids.contains(id) {
                    problems.push(format!(
                        "{q}: route '{}' names claim '{id}', which does not exist",
                        route.id
                    ));
                }
            }
        }
        // Every claim should be reachable through some route, or the quest
        // asks for work that can never count.
        if !spec.routes.is_empty() {
            let routed: BTreeSet<&String> =
                spec.routes.iter().flat_map(|r| r.claims.iter()).collect();
            for claim in &spec.claims {
                if !routed.contains(&claim.id) && !spec.discoveries.contains(&claim.id) {
                    problems.push(format!(
                        "{q}: claim '{}' belongs to no route and is not a \
                         discovery — it can never count toward completion",
                        claim.id
                    ));
                }
            }
        }
        for id in &spec.discoveries {
            if !claim_ids.contains(id) {
                problems.push(format!("{q}: discovery '{id}' names no such claim"));
            }
        }
        if spec.discoveries.len() == spec.claims.len() && !spec.claims.is_empty() {
            problems.push(format!(
                "{q}: every claim is a discovery — nothing is required, so the \
                 quest completes before it starts"
            ));
        }
        let mut constraint_ids = BTreeSet::new();
        for constraint in &spec.constraints {
            if !constraint_ids.insert(constraint.id.clone()) {
                problems.push(format!("{q}: duplicate constraint id '{}'", constraint.id));
            }
            let kind = constraint.forbid.split(':').next().unwrap_or("");
            if !crate::KNOWN_EVENT_KINDS.contains(&kind) {
                problems.push(format!(
                    "{q}: constraint '{}' forbids unknown event kind '{kind}'",
                    constraint.id
                ));
            }
            if let Some(stale) = dangling_reaction(&constraint.forbid) {
                problems.push(format!(
                    "{q}: constraint '{}' forbids `reacted:{stale}`, which names \
                     no reaction — it forbids nothing",
                    constraint.id
                ));
            }
        }
        for reward in &spec.rewards {
            if !matches!(reward.kind.as_str(), "equipment" | "reagent") {
                problems.push(format!(
                    "{q}: reward '{}' has unknown kind '{}' (equipment, reagent)",
                    reward.id, reward.kind
                ));
            }
            if reward.kind == "reagent" && species::lookup(&SpeciesId::new(&reward.id)).is_none() {
                problems.push(format!(
                    "{q}: reward reagent '{}' is not in the registry",
                    reward.id
                ));
            }
        }
    }
    problems
}
