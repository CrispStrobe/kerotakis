use super::*;

const SAMPLE: &str = r#"
[[reaction]]
id = "test"
progress = "starter"
summary = "a placeholder, deliberately not a chemical equation"
concepts = ["thing"]

[reaction.setup]
script = "add v1 water 100mL"

[reaction.expect]
events = ["added:water"]

[reaction.registers]
lv1 = "c"
lv2 = "s"
lv3 = "e"

[reaction.provenance]
source = "textbook"
"#;

#[test]
fn parses_and_validates() {
    let codex = Codex::parse(SAMPLE).expect("parses");
    assert_eq!(codex.reactions.len(), 1);
    assert!(codex.structural_problems().is_empty());
    assert_eq!(codex.concept_index()[0].0, "thing");
}

#[test]
fn catches_an_entry_that_claims_nothing() {
    let text = SAMPLE.replace("events = [\"added:water\"]", "events = []");
    let codex = Codex::parse(&text).expect("parses");
    let problems = codex.structural_problems();
    assert!(
        problems
            .iter()
            .any(|p| p.contains("claims nothing checkable")),
        "{problems:?}"
    );
}

const MODEL: &str = r#"
[[model]]
id = "teilchenmodell"
name = "Particle model (Teilchenmodell)"
power = "lets you predict that a dissolved solid is still there"
fails_at = ["cannot say why two substances react"]
superseded_by = "dalton"

[model.registers]
lv1 = "c"
lv2 = "s"
lv3 = "e"

[model.provenance]
source = "standard curriculum"

[[model]]
id = "dalton"
name = "Dalton's atomic model"
power = "lets you balance an equation"
fails_at = ["has no electrons, so it cannot explain ions"]
requires = ["teilchenmodell"]

[model.registers]
lv1 = "c"
lv2 = "s"
lv3 = "e"

[model.provenance]
source = "Dalton, A New System of Chemical Philosophy (1808)"
"#;

#[test]
fn models_parse_and_chain() {
    let codex = Codex::parse(MODEL).expect("parses");
    assert_eq!(codex.models.len(), 2);
    assert!(codex.structural_problems().is_empty());
    assert_eq!(codex.model_chains(), vec![vec!["teilchenmodell", "dalton"]]);
}

#[test]
fn catches_a_model_with_no_boundary() {
    let text = MODEL.replace(
        "fails_at = [\"cannot say why two substances react\"]",
        "fails_at = []",
    );
    let codex = Codex::parse(&text).expect("parses");
    assert!(
        codex
            .structural_problems()
            .iter()
            .any(|p| p.contains("states no boundary")),
        "a model without fails_at must not pass"
    );
}

#[test]
fn catches_a_dangling_prerequisite() {
    let text = SAMPLE.replace(
        "concepts = [\"thing\"]",
        "concepts = [\"thing\"]\nrequires = [\"nowhere\"]",
    );
    let codex = Codex::parse(&text).expect("parses");
    assert!(codex
        .structural_problems()
        .iter()
        .any(|p| p.contains("which no entry teaches")));
}

#[test]
fn an_unbalanced_equation_fails_the_build() {
    let toml = r#"
[[reaction]]
id = "wrong"
progress = "starter"
equation = "Mg + O₂ → MgO"
concepts = ["thing"]

[reaction.setup]
script = "add v1 water 100mL"

[reaction.expect]
events = []

[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"

[reaction.provenance]
source = "test"
"#;
    let codex: Codex = toml::from_str(toml).expect("parse");
    let problems = codex.structural_problems();
    assert!(
        problems.iter().any(|p| p.contains("does not balance")),
        "an equation claiming to be balanced must be checked: {problems:?}"
    );
}

#[test]
fn atoms_balancing_is_not_enough_charge_is_checked_too() {
    let toml = r#"
[[reaction]]
id = "charged"
progress = "starter"
equation = "Fe²⁺ → Fe³⁺"
concepts = ["thing"]

[reaction.setup]
script = "add v1 water 100mL"

[reaction.expect]
events = []

[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"

[reaction.provenance]
source = "test"
"#;
    let codex: Codex = toml::from_str(toml).expect("parse");
    let problems = codex.structural_problems();
    assert!(
        problems.iter().any(|p| p.contains("not charge")),
        "{problems:?}"
    );
}

#[test]
fn prose_in_the_equation_field_is_counted_not_ignored() {
    let toml = r#"
[[reaction]]
id = "prose"
progress = "starter"
summary = "CH₃COOH / CH₃COO⁻ buffer"
concepts = ["thing"]

[reaction.setup]
script = "add v1 water 100mL"

[reaction.expect]
events = []

[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"

[reaction.provenance]
source = "test"
"#;
    let codex: Codex = toml::from_str(toml).expect("parse");
    // Not an equation error — the field is used for summaries too —
    // but it must show up in the audit rather than passing as verified.
    assert!(
        !codex
            .structural_problems()
            .iter()
            .any(|p| p.contains("balance")),
        "prose is not an unbalanced equation: {:?}",
        codex.structural_problems()
    );
    let audit = codex.equation_audit();
    assert_eq!(audit.balanced, 0);
    assert_eq!(audit.summary_only, 1);
}

#[test]
fn a_chain_of_equilibria_is_checked_pairwise() {
    let clauses = equation_clauses("H₃PO₄ ⇌ H⁺ + H₂PO₄⁻ ⇌ 2 H⁺ + HPO₄²⁻");
    assert_eq!(clauses.len(), 2, "{clauses:?}");
    for c in clauses {
        let eq = kerotakis_core::stoich::parse_equation(&c).expect("parses");
        assert!(eq.is_balanced(), "{c}: {:?}", eq.element_imbalance());
    }
}

#[test]
fn prose_in_the_equation_field_is_now_an_error() {
    // The point of splitting the fields: declaring something an
    // equation is a claim, so an entry that puts prose there is told to
    // use `summary` rather than being quietly waved through.
    let toml = r#"
[[reaction]]
id = "confused"
progress = "starter"
equation = "CH₃COOH / CH₃COO⁻ buffer"
concepts = ["thing"]

[reaction.setup]
script = "add v1 water 100mL"

[reaction.expect]
events = []

[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"

[reaction.provenance]
source = "test"
"#;
    let codex: Codex = toml::from_str(toml).expect("parse");
    let problems = codex.structural_problems();
    assert!(
        problems.iter().any(|p| p.contains("does not parse")),
        "{problems:?}"
    );
}

#[test]
fn an_entry_must_say_something() {
    let toml = r#"
[[reaction]]
id = "silent"
progress = "starter"
concepts = ["thing"]

[reaction.setup]
script = "add v1 water 100mL"

[reaction.expect]
events = []

[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"

[reaction.provenance]
source = "test"
"#;
    let codex: Codex = toml::from_str(toml).expect("parse");
    assert!(codex
        .structural_problems()
        .iter()
        .any(|p| p.contains("neither an equation nor a summary")));
}

fn with_predict(extra: &str) -> Codex {
    let toml = format!(
        r#"
[[reaction]]
id = "p"
progress = "starter"
summary = "a test"
concepts = ["thing"]

[reaction.setup]
script = "add v1 water 100mL"

[reaction.expect]
events = []

[reaction.expect.predict]
question = "what happens?"
options = ["right", "wrong one", "wrong two"]
answer = 0
{extra}

[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"

[reaction.provenance]
source = "test"
"#
    );
    toml::from_str(&toml).expect("parse")
}

#[test]
fn a_diagnosis_must_point_at_a_real_option() {
    let codex =
        with_predict("[[reaction.expect.predict.diagnosis]]\noption = 7\nreveals = \"nope\"");
    assert!(codex
        .structural_problems()
        .iter()
        .any(|p| p.contains("points at option 7")));
}

#[test]
fn a_diagnosis_may_not_be_attached_to_the_right_answer() {
    // A diagnosis explains what believing a *wrong* answer reveals.
    // Attaching one to the correct option means the entry has its
    // answer index wrong, or has misunderstood the field.
    let codex =
        with_predict("[[reaction.expect.predict.diagnosis]]\noption = 0\nreveals = \"nope\"");
    assert!(codex
        .structural_problems()
        .iter()
        .any(|p| p.contains("is the right one")));
}

#[test]
fn two_diagnoses_for_one_option_is_an_error() {
    let codex = with_predict(
        "[[reaction.expect.predict.diagnosis]]\noption = 1\nreveals = \"a\"\n\n[[reaction.expect.predict.diagnosis]]\noption = 1\nreveals = \"b\"",
    );
    assert!(codex
        .structural_problems()
        .iter()
        .any(|p| p.contains("two diagnoses")));
}

#[test]
fn the_audit_counts_distractors_not_options() {
    let codex = with_predict("[[reaction.expect.predict.diagnosis]]\noption = 1\nreveals = \"a\"");
    let a = codex.prediction_audit();
    assert_eq!(a.predictions, 1);
    assert_eq!(a.distractors, 2, "three options, one of them right");
    assert_eq!(a.diagnosed, 1);
}

#[test]
fn learning_progress_is_required_and_rejects_unknown_values() {
    assert!(Codex::parse("[[reaction]]\nid = \"missing\"").is_err());
    assert!(Codex::parse("[[reaction]]\nid = \"wrong\"\nprogress = \"expert\"").is_err());
}

#[test]
fn a_prerequisite_must_have_a_provider_no_later_than_its_consumer() {
    let text = r#"
[[reaction]]
id = "late-provider"
progress = "advanced"
summary = "provider"
concepts = ["foundation"]
[reaction.setup]
script = "add v1 water 1mL"
[reaction.expect]
events = ["added:water"]
[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"
[reaction.provenance]
source = "test"

[[reaction]]
id = "early-consumer"
progress = "starter"
summary = "consumer"
concepts = ["next"]
requires = ["foundation"]
[reaction.setup]
script = "add v1 water 1mL"
[reaction.expect]
events = ["added:water"]
[reaction.registers]
lv1 = "a"
lv2 = "b"
lv3 = "c"
[reaction.provenance]
source = "test"
"#;
    let codex = Codex::parse(text).expect("schema parses");
    assert!(codex
        .structural_problems()
        .iter()
        .any(|problem| problem.contains("every teaching entry is later")));
}
