//! Reaction heats for hydroxide complexes and hydroxides that a routed
//! database states without one.
//!
//! PHREEQC writes a hydroxide complex as `M + n H2O = M(OH)n + n H+` and takes
//! a missing `delta_h` as zero. That is not neutral: at a given alkalinity the
//! proton activity follows the ionisation of water, 55.8 kJ/mol, so each
//! hydroxide of a "heatless" complex shifts it by a factor of two for every ten
//! degrees near 25 °C. Zinc hydroxide in potash at 53 °C came out more than a
//! hundred times too insoluble.
//!
//! **Values.** For hydroxides and for the complexes of aluminium and iron(III),
//! the heat of the same row in the other routed database (`minteq.v4.dat` or
//! `wateq4f.dat`), or the NBS tables. No routed database states one for the
//! complexes of the divalent metals and silver, so those take an estimate:
//! that binding the hydroxide *ions* is heatless, `n × 55.8 kJ/mol`.
//!
//! **How good the estimate is.** Compared with published heats for the
//! complexes of Cd, Co, Cu, Pb and Fe(II) with two to four hydroxides (as
//! collected in ThermoChimie), it misses by 26 kJ/mol (rms, at most 62);
//! taking no heat at all misses by 153. It is not used for tin, mercury or
//! polynuclear ions, where it fails.
//!
//! Only rows without a heat are touched, and no constant at 25 °C changes.

/// Ionisation of water at 25 °C, kJ/mol (wateq4f.dat: 13.362 kcal/mol).
const WATER: f64 = 55.8;

const NBS: &str = "NBS tables, doi:10.18434/M32124";
const MINTEQ: &str = "minteq.v4.dat";
const WATEQ: &str = "wateq4f.dat";

/// Complexes given the estimate: (metal ion, complex, hydroxides).
const ESTIMATED: &[(&str, &str, u8)] = &[
    ("Cd+2", "Cd(OH)2", 2),
    ("Cd+2", "Cd(OH)3-", 3),
    ("Cd+2", "Cd(OH)4-2", 4),
    ("Co+2", "Co(OH)2", 2),
    ("Co+2", "Co(OH)3-", 3),
    ("Co+2", "Co(OH)4-2", 4),
    ("Cu+2", "Cu(OH)2", 2),
    ("Cu+2", "Cu(OH)3-", 3),
    ("Cu+2", "Cu(OH)4-2", 4),
    ("Pb+2", "Pb(OH)2", 2),
    ("Pb+2", "Pb(OH)3-", 3),
    ("Pb+2", "Pb(OH)4-2", 4),
    ("Ag+", "Ag(OH)2-", 2),
    ("Zn+2", "Zn(OH)2", 2),
    ("Zn+2", "Zn(OH)3-", 3),
    ("Zn+2", "Zn(OH)4-2", 4),
    ("Ni+2", "Ni(OH)2", 2),
    ("Ni+2", "Ni(OH)3-", 3),
    ("Mn+2", "Mn(OH)3-", 3),
    ("Mn+2", "Mn(OH)4-2", 4),
];

/// Complexes with a stated heat: (ion, complex, hydroxides, kJ/mol, source).
const STATED: &[(&str, &str, u8, f64, &str)] = &[
    ("Al+3", "Al(OH)2+", 2, 112.5, WATEQ),
    ("Al+3", "Al(OH)3", 3, 166.9, WATEQ),
    ("Fe+3", "Fe(OH)2+", 2, 71.5, WATEQ),
    ("Fe+3", "Fe(OH)4-", 4, 133.5, WATEQ),
];

/// (phase, kJ/mol for its dissolution in acid, source). The two zinc
/// hydroxides nobody states take the mean of the three others.
const SOLIDS: &[(&str, f64, &str)] = &[
    ("Zn(OH)2-a", -80.6, MINTEQ),
    ("Zn(OH)2-b", -83.1, MINTEQ),
    ("Zn(OH)2-e", -81.8, MINTEQ),
    ("Zn(OH)2-c", -81.9, "mean of the other zinc hydroxides"),
    ("Zn(OH)2-g", -81.9, "mean of the other zinc hydroxides"),
    ("Zn(OH)2", -81.9, "mean of the other zinc hydroxides"),
    ("Zn(OH)2(gamma)", -81.9, "mean of the other zinc hydroxides"),
    ("ZnO(a)", -88.8, MINTEQ),
    ("Cd(OH)2", -94.6, MINTEQ),
    ("Pyrochroite", -97.0, MINTEQ),
    ("Co(OH)2", -90.2, NBS),
];

fn squeeze(line: &str) -> String {
    let code = line.split('#').next().unwrap_or("");
    code.chars().filter(|c| !c.is_whitespace()).collect()
}

fn heat_of_complex(reaction: &str) -> Option<f64> {
    let forms =
        |metal: &str, complex: &str, n: u8| reaction == format!("{metal}+{n}H2O={complex}+{n}H+");
    let stated = STATED.iter().find(|row| forms(row.0, row.1, row.2));
    let estimated = ESTIMATED.iter().find(|row| forms(row.0, row.1, row.2));
    stated
        .map(|row| row.3)
        .or_else(|| estimated.map(|row| f64::from(row.2) * WATER))
}

fn heat_of_solid(name: &str) -> Option<f64> {
    SOLIDS
        .iter()
        .find(|(phase, _, _)| *phase == name)
        .map(|(_, heat, _)| *heat)
}

/// The database with the missing heats filled in.
pub fn complete(database: &[u8]) -> Vec<u8> {
    fill(database, false, |section, reaction, name| match section {
        "SOLUTION_SPECIES" => heat_of_complex(reaction),
        "PHASES" => name.split_whitespace().next().and_then(heat_of_solid),
        _ => None,
    })
}

/// Give each entry the heat `heat_of(section, reaction, line before)` names,
/// where the file states none (or zero), or whatever it states if `replace`.
/// The reaction is passed without white space.
pub(crate) fn fill(
    database: &[u8],
    replace: bool,
    heat_of: impl Fn(&str, &str, &str) -> Option<f64>,
) -> Vec<u8> {
    // The files are ASCII but for a few comments; bytes pass through as they are.
    let lines: Vec<&[u8]> = database.split(|b| *b == b'\n').collect();
    let text = |i: usize| String::from_utf8_lossy(lines[i]);
    let mut out: Vec<u8> = Vec::with_capacity(database.len() + 2048);
    let mut section = String::new();
    // The heat owed to the entry being read, written at its end.
    let mut owed: Option<f64> = None;
    for i in 0..lines.len() {
        let line = text(i);
        let bare = squeeze(&line);
        let option = bare.trim_start_matches('-').to_ascii_lowercase();
        let heading = !bare.is_empty() && bare.chars().all(|c| c.is_ascii_uppercase() || c == '_');
        if let Some(heat) = owed {
            if let Some(stated) = option.strip_prefix("delta_h") {
                let number: String = stated
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
                    .collect();
                if replace || number.parse::<f64>().is_ok_and(|n| n == 0.0) {
                    out.extend_from_slice(format!("\tdelta_h {heat:.1} kJ").as_bytes());
                    owed = None;
                    push_end(&mut out, i, lines.len());
                    continue;
                }
                owed = None;
            } else if option.starts_with("analytic") {
                owed = None;
            } else if bare.is_empty() || bare.contains('=') || heading {
                out.extend_from_slice(format!("\tdelta_h {heat:.1} kJ\n").as_bytes());
                owed = None;
            }
        }
        if heading {
            section = bare.clone();
        }
        if bare.contains('=') {
            let before = if i > 0 { text(i - 1) } else { "".into() };
            owed = heat_of(&section, &bare, &before);
        }
        out.extend_from_slice(lines[i]);
        push_end(&mut out, i, lines.len());
    }
    out
}

fn push_end(out: &mut Vec<u8>, i: usize, lines: usize) {
    if i + 1 < lines {
        out.push(b'\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(database: &str, start: &str) -> String {
        let at = database.find(start).unwrap_or_else(|| panic!("{start}"));
        database[at..]
            .lines()
            .take(6)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_missing_and_a_zero_heat_are_filled_and_a_stated_one_is_kept() {
        let done = String::from_utf8(complete(
            b"SOLUTION_SPECIES\nZn+2 + 4 H2O = Zn(OH)4-2 + 4 H+\n log_k -41.2\n\nPb+2 + 3H2O = Pb(OH)3- + 3H+\n log_k -28.1\n delta_h 0 kJ\n -gamma 0 0\nCd+2 + 2 H2O = Cd(OH)2 + 2 H+\n log_k -20\n delta_h 7 kJ\nPHASES\nPyrochroite 188\n Mn(OH)2 + 2 H+ = Mn+2 + 2 H2O\n log_k 15.2\nEND",
        ))
        .unwrap();
        assert!(entry(&done, "Zn+2 + 4").contains("log_k -41.2\n\tdelta_h 223.2 kJ"));
        assert!(entry(&done, "Pb+2 + 3").contains("\tdelta_h 167.4 kJ\n -gamma"));
        assert!(!done.contains("delta_h 0 kJ") && done.contains("delta_h 7 kJ"));
        assert!(done.contains("log_k 15.2\n\tdelta_h -97.0 kJ\nEND"));
    }

    #[test]
    fn a_database_without_gaps_passes_through_unchanged() {
        let database = b"SOLUTION_SPECIES\nH2O = OH- + H+\n log_k -14\n delta_h 13.362 kcal\nEND\n";
        assert_eq!(complete(database), database);
    }
}
