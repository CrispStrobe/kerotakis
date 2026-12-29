//! Unit tests for `crate::upstreams`.

use super::*;

// Test fixtures build their field-and-literal text with `format!` rather
// than writing it out, so that running this lint over the repository does
// not count its own tests as findings. The lint reading itself would be
// the exact "reads stronger than it is" failure the module docs are about.
fn bound(field: &str, body: &str) -> String {
    format!("Row {{ value: 1.0, {field}: \"{body}\" }}")
}

fn audit() -> Audit {
    Audit::parse(
        r#"
schema = 1
policy = "scientific-upstream-audit-v1"
checked = "2026-08-18"

[[upstream]]
id = "nist-webbook"
name = "NIST Chemistry WebBook"
licence = "LicenseRef-NIST-SRD-Permission-Required"
terms = "https://webbook.nist.gov/chemistry/copyrght/"
retrieved = "2026-08-18"
verdict = "permission-required"
may_touch = []
names = ["NIST Chemistry WebBook", "webbook.nist.gov"]
in_plan_table = true
note = "NIST SRD, permission required."

[[upstream]]
id = "echa-cl"
name = "ECHA C&L exports"
licence = "LicenseRef-IP-Encumbered"
terms = "https://echa.europa.eu/legal-notice"
retrieved = "2026-08-18"
verdict = "avoid"
may_touch = []
names = ["ECHA"]
in_plan_table = true
note = "IP-encumbered."

[[upstream]]
id = "pubchem"
name = "PubChem"
licence = "LicenseRef-US-Public-Domain"
terms = "https://www.ncbi.nlm.nih.gov/home/about/policies/"
retrieved = "2026-08-18"
verdict = "primary"
may_touch = ["identity"]
names = ["PubChem"]
in_plan_table = true
note = "Cleared."

[[upstream]]
id = "a-textbook"
name = "A copyrighted textbook"
licence = "LicenseRef-No-Licence-Granted"
terms = "https://example.invalid/book"
retrieved = "2026-09-15"
verdict = "avoid"
may_touch = []
cite_at_most = 1
cite_at_most_reason = "One value with a page is citing a book; a second would be the start of leaning on it."
names = ["A Textbook"]
in_plan_table = true
note = "Refused for bulk dependence, citable once with a page."
"#,
    )
    .expect("fixture parses")
}

#[test]
fn the_shipped_audit_is_well_formed() {
    let text = std::fs::read_to_string("../../provenance/upstreams.toml")
        .expect("provenance/upstreams.toml is present");
    let audit = Audit::parse(&text).expect("the shipped audit parses");
    assert_eq!(audit.problems(), Vec::<String>::new());
    // The rows the rule exists for must actually be refused, or the lint
    // is a no-op that looks like a gate.
    for id in ["nist-webbook", "nist-janaf", "cameo-crw4", "cantera-data"] {
        let row = audit
            .upstreams
            .iter()
            .find(|u| u.id == id)
            .unwrap_or_else(|| panic!("{id} is audited"));
        assert!(row.verdict.refuses_claims(), "{id} must refuse claims");
        assert!(row.may_touch.is_empty(), "{id} may touch nothing");
    }
    // The two NIST SRD rows are refused for PERMISSION, not for bulk, so
    // no amount of attribution may clear them and no ceiling is legal.
    for id in ["nist-webbook", "nist-janaf"] {
        let row = audit
            .upstreams
            .iter()
            .find(|u| u.id == id)
            .unwrap_or_else(|| panic!("{id} is audited"));
        assert!(
            !row.verdict.refuses_for_bulk(),
            "{id} is refused until a written grant exists; a page cannot cure that"
        );
        assert_eq!(row.cite_at_most, 0, "{id} may declare no ceiling");
    }
}

#[test]
fn a_word_boundary_is_what_separates_echa_from_mechanism() {
    // The regression this whole matcher exists for: an unanchored "ECHA"
    // reported `legacy/CO` because its citation says "the gas mechanism
    // packs deposit CO by name".
    assert!(!names_source("the gas mechanism packs deposit CO", "ECHA"));
    assert!(!names_source(
        "colour and its mechanism - a weak field",
        "ECHA"
    ));
    assert!(names_source("ECHA C&L exports are IP-encumbered", "ECHA"));
    assert!(names_source("avoid ECHA, use EUR-Lex", "ECHA"));
    // Punctuation is a boundary, so URLs and comma-terminated phrases work.
    assert!(names_source(
        "phase-change data, https://webbook.nist.gov/cgi/cbook.cgi?ID=C64175",
        "webbook.nist.gov"
    ));
    assert!(names_source("CRC Handbook, 97th ed.", "CRC Handbook"));
    // Case-insensitive, but still anchored.
    assert!(names_source("crc handbook of chemistry", "CRC Handbook"));
    assert!(!names_source("NONECHAFOO", "ECHA"));
}

#[test]
fn a_comment_is_commentary_and_a_field_is_a_claim() {
    // This is the rule, stated as a test. Both lines below carry the same
    // phrase; `nonaqueous.rs` really does carry both.
    let claim = bound(
        "source",
        "CRC Handbook, 97th ed.: NaCl in ethanol 0.065 g/100 mL",
    );
    let comment = "// CRC Handbook / Tanaka 2001 Table 1\nlet x = 1.0;";
    assert_eq!(scan_rust(&claim).len(), 1);
    assert_eq!(scan_rust(comment).len(), 0);
    // Doc comments and module docs are commentary too.
    assert_eq!(
        scan_rust("/// Fitted against the CRC Handbook.\nfn f() {}").len(),
        0
    );
    assert_eq!(scan_rust("/* CRC Handbook, block comment */").len(), 0);
}

#[test]
fn a_refused_upstream_in_a_value_bound_field_is_a_finding() {
    let audit = audit();
    let text = bound(
        "provenance",
        "Ethanol enthalpy of fusion 4.93 kJ/mol: NIST Chemistry WebBook, SRD 69",
    );
    let bounds = scan_rust(&text);
    assert_eq!(bounds.len(), 1);
    let named = audit.named_by(&flatten(&bounds[0].text));
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].id, "nist-webbook");
    assert!(named[0].verdict.refuses_claims());
}

#[test]
fn a_cleared_upstream_in_the_same_position_is_not() {
    let audit = audit();
    let text = bound("provenance", "PubChem CID 702 identity crosswalk");
    let bounds = scan_rust(&text);
    let named = audit.named_by(&flatten(&bounds[0].text));
    assert_eq!(named.len(), 1);
    assert!(!named[0].verdict.refuses_claims());
}

#[test]
fn source_id_is_not_a_provenance_field() {
    // `source_id: "legacy/HBr"` must not be read as `source: ...`, or every
    // registry-shaped struct in the tree becomes a false finding.
    let text = format!("Evidence {{ {}: \"NIST Chemistry WebBook\" }}", "source_id");
    assert_eq!(scan_rust(&text).len(), 0);
}

#[test]
fn a_citation_wrapped_across_lines_still_reads_as_one_sentence() {
    let text = format!(
        "Row {{ {}: \"CRC \\\n        Handbook, 97th ed.\" }}",
        "source"
    );
    let bounds = scan_rust(&text);
    assert_eq!(bounds.len(), 1);
    assert!(names_source(&flatten(&bounds[0].text), "CRC Handbook"));
}

fn judgement(
    surface: Surface,
    subject: &str,
    upstream: &str,
    role: Role,
    locator: &str,
) -> Citation {
    Citation {
        surface,
        subject: subject.to_string(),
        matching: String::new(),
        upstreams: vec![upstream.to_string()],
        role,
        locator: locator.to_string(),
        reason: "A reason long enough to satisfy the minimum length rule for reasons.".to_string(),
    }
}

#[test]
fn a_judgement_covers_exactly_one_subject_and_upstream() {
    let mut audit = audit();
    audit.citations.push(judgement(
        Surface::Registry,
        "us-federal/nasa-cea-thermo-inp-v1",
        "nist-webbook",
        Role::Mentioned,
        "",
    ));
    assert_eq!(audit.problems(), Vec::<String>::new());
    assert_eq!(
        audit.judgement_for(
            Surface::Registry,
            "us-federal/nasa-cea-thermo-inp-v1",
            "nist-webbook",
            "any text at all"
        ),
        Some(0)
    );
    // Different subject, different upstream, different surface: no cover.
    assert_eq!(
        audit.judgement_for(Surface::Registry, "legacy/I2", "nist-webbook", ""),
        None
    );
    assert_eq!(
        audit.judgement_for(
            Surface::Registry,
            "us-federal/nasa-cea-thermo-inp-v1",
            "echa-cl",
            ""
        ),
        None
    );
    assert_eq!(
        audit.judgement_for(
            Surface::Rust,
            "us-federal/nasa-cea-thermo-inp-v1",
            "nist-webbook",
            ""
        ),
        None
    );
}

#[test]
fn matching_narrows_a_judgement_from_a_file_to_a_string() {
    // The limit `phase_route.rs`'s own excuse stated against itself: a
    // Rust subject is a whole FILE, so one judgement covered every string
    // in it. `matching` is how that is closed.
    let mut audit = audit();
    let mut row = judgement(
        Surface::Rust,
        "crates/kerotakis-core/src/phase_route.rs",
        "nist-webbook",
        Role::Mentioned,
        "",
    );
    row.matching = "NSRDS-NBS 37".to_string();
    audit.citations.push(row);
    assert_eq!(
        audit.judgement_for(
            Surface::Rust,
            "crates/kerotakis-core/src/phase_route.rs",
            "nist-webbook",
            "JANAF Thermochemical Tables, second edition, NSRDS-NBS 37"
        ),
        Some(0)
    );
    // A genuinely different citation in the SAME file is not covered.
    assert_eq!(
        audit.judgement_for(
            Surface::Rust,
            "crates/kerotakis-core/src/phase_route.rs",
            "nist-webbook",
            "Benzene enthalpy of fusion from the NIST Chemistry WebBook"
        ),
        None
    );
}

#[test]
fn a_judgement_that_covers_nothing_is_reported() {
    let mut audit = audit();
    audit.citations.push(judgement(
        Surface::Registry,
        "a/source/that/does/not/exist",
        "nist-webbook",
        Role::Mentioned,
        "",
    ));
    let report = Report::default();
    let stale = audit.stale_judgements(&report);
    assert_eq!(stale.len(), 1);
    assert!(stale[0].contains("matched nothing"), "{stale:?}");
}

#[test]
fn a_judgement_for_a_cleared_upstream_judges_nothing() {
    let mut audit = audit();
    audit.citations.push(judgement(
        Surface::Registry,
        "legacy/water",
        "pubchem",
        Role::Mentioned,
        "",
    ));
    let problems = audit.problems();
    assert!(
        problems.iter().any(|p| p.contains("judges nothing")),
        "{problems:?}"
    );
}

// ------------------------------------------------ the 2026-09-14 rule --

#[test]
fn an_attributed_claim_on_a_book_is_ordinary_practice() {
    // The whole point. One value, one page, a work refused for BULK
    // dependence: the owner's rule calls this ordinary and the lint now
    // agrees. Before this vocabulary existed it was a finding.
    let mut audit = audit();
    audit.citations.push(judgement(
        Surface::Registry,
        "legacy/thing",
        "a-textbook",
        Role::Claims,
        "4th ed., Table 3-2, p. 118",
    ));
    assert_eq!(audit.problems(), Vec::<String>::new());
    let mut report = Report::default();
    let book = audit
        .upstreams
        .iter()
        .find(|u| u.id == "a-textbook")
        .expect("fixture row");
    assert_eq!(
        audit.judge(&mut report, Surface::Registry, "legacy/thing", book, ""),
        None,
        "an attributed claim within the ceiling is not a finding"
    );
    assert_eq!(report.attributed["registry / a-textbook"].len(), 1);
}

#[test]
fn the_same_claim_without_a_page_is_still_a_finding() {
    // "Citing a book" means author, title, edition and page. A bare
    // "CRC Handbook, 97th ed." names a work and no place in it, which is
    // the state 58 of the 60 registry findings are in.
    let mut audit = audit();
    audit.citations.push(judgement(
        Surface::Registry,
        "legacy/thing",
        "a-textbook",
        Role::Claims,
        "",
    ));
    let mut report = Report::default();
    let book = audit
        .upstreams
        .iter()
        .find(|u| u.id == "a-textbook")
        .expect("fixture row");
    assert_eq!(
        audit.judge(&mut report, Surface::Registry, "legacy/thing", book, ""),
        Some(Kind::Claimed)
    );
}

#[test]
fn a_page_cannot_cure_a_permission() {
    // `legacy/liquid_nitrogen` cites the WebBook with a CAS number and a
    // deep link carrying the record id — a better locator than any CRC
    // citation in the tree — and it is still a transcription out of
    // Standard Reference Data. Attribution is the answer to compilation
    // copyright, never to "nobody granted permission".
    let mut audit = audit();
    audit.citations.push(judgement(
        Surface::Registry,
        "legacy/liquid_nitrogen",
        "nist-webbook",
        Role::Claims,
        "SRD 69 nitrogen (CAS 7727-37-9)",
    ));
    let problems = audit.problems();
    assert!(
        problems
            .iter()
            .any(|p| p.contains("cannot cure a permission")),
        "a locator on a permission-required row must be refused outright: {problems:?}"
    );
    // And even if the file were somehow accepted, the match is a finding.
    let mut report = Report::default();
    let webbook = audit
        .upstreams
        .iter()
        .find(|u| u.id == "nist-webbook")
        .expect("fixture row");
    assert_eq!(
        audit.judge(
            &mut report,
            Surface::Registry,
            "legacy/liquid_nitrogen",
            webbook,
            ""
        ),
        Some(Kind::Claimed)
    );
}

#[test]
fn via_names_the_right_work_and_is_still_a_finding() {
    // Four strings in the tree say the value was read through the
    // WebBook's RENDERING of a clean primary. The citation names the
    // right publication; the bytes still came through the refused source.
    let mut audit = audit();
    audit.citations.push(judgement(
        Surface::Rust,
        "crates/kerotakis-thermo/src/vle.rs",
        "nist-webbook",
        Role::Via,
        "",
    ));
    let mut report = Report::default();
    let webbook = audit
        .upstreams
        .iter()
        .find(|u| u.id == "nist-webbook")
        .expect("fixture row");
    assert_eq!(
        audit.judge(
            &mut report,
            Surface::Rust,
            "crates/kerotakis-thermo/src/vle.rs",
            webbook,
            ""
        ),
        Some(Kind::Via)
    );
}

#[test]
fn attributed_claims_past_the_ceiling_are_one_finding_not_many() {
    // Forty properly cited values out of one book is not forty offences;
    // it is one decision to depend on a book, and the count should say so.
    let mut audit = audit();
    for subject in ["legacy/a", "legacy/b", "legacy/c"] {
        audit.citations.push(judgement(
            Surface::Registry,
            subject,
            "a-textbook",
            Role::Claims,
            "4th ed., p. 118",
        ));
    }
    let mut report = Report::default();
    let book = audit
        .upstreams
        .iter()
        .find(|u| u.id == "a-textbook")
        .expect("fixture row");
    for subject in ["legacy/a", "legacy/b", "legacy/c"] {
        assert_eq!(
            audit.judge(&mut report, Surface::Registry, subject, book, ""),
            None
        );
    }
    assert_eq!(report.attributed["registry / a-textbook"].len(), 3);
    // The fixture declares cite_at_most = 1, so three is over it. The
    // bulk pass in `scan` turns that into exactly one finding; here the
    // shape of the decision is what is asserted.
    assert!(3 > book.cite_at_most);
}

#[test]
fn a_ceiling_is_only_legal_where_the_refusal_is_about_bulk() {
    // The `may_touch` failure mode wearing a number: a future edit must
    // not be able to clear a permission-required source by deciding to
    // accept N claims on it.
    let mut audit = audit();
    let index = audit
        .upstreams
        .iter()
        .position(|u| u.id == "nist-webbook")
        .expect("fixture row");
    audit.upstreams[index].cite_at_most = 5;
    audit.upstreams[index].cite_at_most_reason =
        "A reason long enough to satisfy the minimum length rule for reasons.".to_string();
    let problems = audit.problems();
    assert!(
        problems.iter().any(|p| p.contains("only meaningful where")),
        "{problems:?}"
    );
}

#[test]
fn a_ceiling_must_say_why_it_is_that_number() {
    let mut audit = audit();
    let index = audit
        .upstreams
        .iter()
        .position(|u| u.id == "a-textbook")
        .expect("fixture row");
    audit.upstreams[index].cite_at_most_reason = String::new();
    let problems = audit.problems();
    assert!(
        problems.iter().any(|p| p.contains("how many")),
        "{problems:?}"
    );
}

#[test]
fn a_refused_row_may_not_be_allowed_to_touch_anything() {
    // The rule as an invariant on the table, so that a future edit cannot
    // clear a source by widening `may_touch` and leaving the verdict.
    let mut audit = audit();
    audit.upstreams[0].may_touch = vec!["property".to_string()];
    let problems = audit.problems();
    assert!(
        problems.iter().any(|p| p.contains("but may_touch lists")),
        "{problems:?}"
    );
}

#[test]
fn an_inherited_row_must_say_when_its_terms_were_read() {
    let mut audit = audit();
    audit.upstreams[0].retrieved = String::new();
    let problems = audit.problems();
    assert!(
        problems.iter().any(|p| p.contains("terms were read")),
        "{problems:?}"
    );
    // A row PROPOSED here, not inherited, may say it has no date — that is
    // the honest state of `crc-handbook` and `merck-index`.
    audit.upstreams[0].in_plan_table = false;
    assert_eq!(audit.problems(), Vec::<String>::new());
}

#[test]
fn scanning_the_repository_finds_the_known_offenders() {
    // A reach test with real numbers in it, so that a scanner that
    // silently stops finding things fails instead of passing.
    let text = std::fs::read_to_string("../../provenance/upstreams.toml")
        .expect("provenance/upstreams.toml is present");
    let audit = Audit::parse(&text).expect("parses");
    let report = audit.scan(Path::new("../.."));
    let rust_scanned = report.scanned.get("rust").copied().unwrap_or(0);
    let registry_scanned = report.scanned.get("registry").copied().unwrap_or(0);
    // Denominators: if the scanner breaks, these collapse and the test
    // fails rather than reporting a clean tree.
    assert!(
        rust_scanned > 150,
        "the Rust surface should carry ~210 value-bound strings, found {rust_scanned}"
    );
    assert!(
        registry_scanned > 150,
        "the registry carries ~185 citations, found {registry_scanned}"
    );
    // `phase_route.rs` cites the NIST WebBook for enthalpies of fusion and
    // vaporisation. If that stops being found, the scanner is broken — or
    // the values were re-sourced, and this assertion is the place to say so.
    let webbook: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|f| f.upstream == "nist-webbook" && f.surface == Surface::Rust)
        .collect();
    assert!(
        !webbook.is_empty(),
        "expected NIST WebBook findings on the Rust surface; if they are gone, \
         lower this assertion and raise the gate"
    );
    // Every judgement must still be earning its place. A stale one is a
    // claim of diligence with nothing behind it, and this is the assertion
    // that stops one being left behind after a citation is rewritten.
    assert_eq!(
        audit.stale_judgements(&report),
        Vec::<String>::new(),
        "a [[citation]] judgement matched nothing"
    );
    assert!(
        report.mentioned.values().sum::<usize>() >= 4,
        "expected the NASA CEA lineage row and the three 2026-09-13 \
         withdrawals to be clearing real matches, found {:?}",
        report.mentioned
    );
    // The registry surface is where the bulk dependence lives and this
    // change deliberately does not touch it: 46 CRC citations naming an
    // edition and no page stay exactly as they were. If this number
    // falls, either somebody re-sourced them — in which case lower it and
    // say so — or a role was declared that should not have been.
    let registry: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|f| f.surface == Surface::Registry)
        .collect();
    assert!(
        registry.len() >= 60,
        "the registry surface carried 60 findings when the role vocabulary \
         landed and this change was not supposed to move it, found {}",
        registry.len()
    );
    // Nothing in the shipped tree has been declared an attributed claim
    // that CLEARS, because no refused row declares a ceiling. Populating
    // that is a judgement, not an instrument change; if this fires, read
    // the `cite_at_most` rows before lowering it.
    assert!(
        report.attributed.is_empty(),
        "no work has a declared ceiling yet, so nothing should clear as \
         attributed dependence, found {:?}",
        report.attributed
    );
}
