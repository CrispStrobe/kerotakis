//! A temperature dependence for hydroxo complexes whose database row has none.
//!
//! wateq4f.dat and minteq.v4.dat state log K of `M + n H2O = M(OH)n + n H+`
//! at 25 °C for zincate, plumbate, cuprate and their kin, and either no
//! `delta_h` or a zero that means "unknown". PHREEQC then holds log K fixed
//! while water's own ionisation keeps rising with temperature, so the complex
//! falls apart as its solution warms: zinc hydroxide in 2 mol/L alkali, which
//! heats itself past 50 °C while the alkali dissolves, came back out of
//! solution.
//!
//! The hydrogen ions on the right carry most of that enthalpy, so it runs
//! nearly in proportion to their number. The anionic complexes these same
//! databases do price give 33 to 44 kJ per hydroxide
//! ([`PRICED_NEIGHBOURS`]); the unpriced ones are given their mean.
//!
//! It is an estimate and is used for the equilibrium only. Heat ledgers go on
//! treating the enthalpy of these species as unknown: the line carries
//! [`MARK`], and `dbindex` skips it.

/// Estimated reaction enthalpy per hydroxide, kJ/mol.
pub const KJ_PER_HYDROXIDE: f64 = 40.0;

/// What the databases state for comparable anions: (species, hydroxides,
/// delta_h in kJ/mol as printed in wateq4f.dat).
pub const PRICED_NEIGHBOURS: &[(&str, f64, f64)] = &[
    ("Fe(OH)3-", 3.0, 30.3 * 4.184),
    ("Al(OH)4-", 4.0, 42.3 * 4.184),
    ("Fe(OH)4-", 4.0, 31.9 * 4.184),
];

/// Comment on every estimated line.
pub const MARK: &str = "kerotakis-estimate";

/// Hydroxides of the anion a `SOLUTION_SPECIES` line defines from a bare
/// metal ion, water and hydrogen ions, or `None` for any other line.
fn hydroxides(line: &str) -> Option<f64> {
    let line = line.split('#').next()?;
    let (left, right) = line.split_once('=')?;
    let left: Vec<&str> = left.split_whitespace().collect();
    let right: Vec<&str> = right.split_whitespace().collect();
    let [metal, "+", n, "H2O"] = left[..] else {
        return None;
    };
    let [product, "+", protons, "H+"] = right[..] else {
        return None;
    };
    let bare = metal.split('+').next()?;
    let (_, charge) = product.rsplit_once(')')?;
    (n == protons
        && metal.contains('+')
        && product.starts_with(&format!("{bare}(OH)"))
        && charge.contains('-'))
    .then(|| n.parse().ok())
    .flatten()
}

/// The database with an estimated `delta_h` under every hydroxo anion that
/// has none.
pub fn append_to(database: &[u8]) -> Vec<u8> {
    // The vendored files are not all UTF-8 (a degree sign in a comment), and
    // lines are only ever copied or inserted.
    let lines: Vec<&[u8]> = database.split(|b| *b == b'\n').collect();
    let text = |line: &[u8]| String::from_utf8_lossy(line).into_owned();
    let indented = |line: &str| line.starts_with([' ', '\t']);
    let mut out: Vec<u8> = Vec::with_capacity(database.len() + 2048);
    let mut in_species = false;
    let mut drop_zero = false;
    for (i, raw) in lines.iter().enumerate() {
        let line = text(raw);
        let word = line.split_whitespace().next().unwrap_or("");
        if !indented(&line)
            && word.len() > 3
            && word.chars().all(|c| c.is_ascii_uppercase() || c == '_')
        {
            in_species = word == "SOLUTION_SPECIES";
        }
        let defines = in_species && line.split('#').next().unwrap_or("").contains('=');
        if defines {
            drop_zero = false;
        }
        if drop_zero && word.trim_start_matches('-').eq_ignore_ascii_case("delta_h") {
            continue;
        }
        out.extend_from_slice(raw);
        if i + 1 < lines.len() {
            out.push(b'\n');
        }
        if !defines {
            continue;
        }
        let Some(n) = hydroxides(&line) else { continue };
        let priced = lines[i + 1..]
            .iter()
            .map(|raw| text(raw))
            .take_while(|l| !l.split('#').next().unwrap_or("").contains('='))
            .any(|l| {
                let mut words = l.split_whitespace();
                let key = words
                    .next()
                    .unwrap_or("")
                    .trim_start_matches('-')
                    .to_ascii_lowercase();
                let value: f64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0.0);
                key.starts_with("analytic") || (key == "delta_h" && value != 0.0)
            });
        if !priced {
            drop_zero = true;
            out.extend_from_slice(
                format!("    delta_h {} kJ # {MARK}\n", n * KJ_PER_HYDROXIDE).as_bytes(),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_estimate_is_the_mean_of_the_priced_neighbours() {
        let per: Vec<f64> = PRICED_NEIGHBOURS.iter().map(|(_, n, h)| h / n).collect();
        let mean = per.iter().sum::<f64>() / per.len() as f64;
        assert!((mean - KJ_PER_HYDROXIDE).abs() < 0.5, "{mean}");
        let shipped = String::from_utf8_lossy(crate::databases::WATEQ4F).into_owned();
        for (species, _, kj) in PRICED_NEIGHBOURS {
            let row = shipped
                .split(&format!("= {species} "))
                .nth(1)
                .unwrap_or_else(|| panic!("{species}"));
            assert!(row.contains(&format!("{} kcal", (kj / 4.184 * 10.0).round() / 10.0)));
        }
    }

    #[test]
    fn only_unpriced_hydroxo_anions_are_given_one() {
        for (name, database) in [
            ("wateq4f", crate::databases::WATEQ4F),
            ("minteq.v4", crate::databases::MINTEQ_V4),
        ] {
            let extended = String::from_utf8_lossy(&append_to(database)).into_owned();
            let row = |species: &str| {
                extended
                    .split(&format!("= {species} "))
                    .nth(1)
                    .unwrap_or_else(|| panic!("{name} {species}"))
                    .lines()
                    .skip(1)
                    .take_while(|l| !l.contains(" = "))
                    .filter(|l| l.contains("delta_h"))
                    .map(str::trim)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                row("Zn(OH)4-2"),
                [format!("delta_h 160 kJ # {MARK}")],
                "{name}"
            );
            assert!(row("Al(OH)4-").iter().all(|l| !l.contains(MARK)), "{name}");
            // Neutral and cationic hydrolysis products are left alone.
            assert!(!row("Zn(OH)2").iter().any(|l| l.contains(MARK)), "{name}");
        }
    }

    #[test]
    fn the_heat_ledger_does_not_read_the_estimate() {
        let index = crate::dbindex::DbIndex::parse(crate::databases::wateq4f());
        assert!(!index.species_delta_h_kj.contains_key("Zn(OH)4-2"));
        assert!(index.species_delta_h_kj.contains_key("Al(OH)4-"));
    }
}
