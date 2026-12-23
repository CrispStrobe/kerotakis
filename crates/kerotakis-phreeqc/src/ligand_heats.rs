//! Reaction heats of complexes with ammonia, thiosulfate and oxalate.
//!
//! `minteq.v4.dat` writes its ammines from ammonium, `M + n NH4+ = M(NH3)n +
//! n H+`, and gives them the heat of binding ammonia less 52 kJ/mol for every
//! proton. Releasing a proton from ammonium costs that much, so it has to be
//! added. The file has -160 kJ/mol for the diammine silver ion; the NBS
//! formation heats give +48.2. For the diammine mercury ion the corrected sign
//! gives -38.7 and the NBS tables -40.5. The wrong sign made these complexes
//! grow stronger on heating, where ammonia really boils off them.
//!
//! The rows below replace what the file states, or fill in what it leaves out.
//! Heats from the NBS tables are differences of formation enthalpies. "Sign"
//! marks a stated value with its proton term corrected. An estimate takes the
//! same heat for every ligand as in the row that is known; ammines of one metal
//! keep to that within a few kJ/mol (copper: -23.4, -46.5, -69.5, -92.1).
//! No constant at 25 °C changes.

/// (reaction without white space, kJ/mol, origin).
const HEATS: &[(&str, f64, &str)] = &[
    ("Ag++NH4+=AgNH3++H+", 32.0, "sign"),
    ("Ag++2NH4+=Ag(NH3)2++2H+", 48.2, "NBS"),
    ("Ni+2+NH4+=NiNH3+2+H+", 37.0, "sign"),
    ("Ni+2+2NH4+=Ni(NH3)2+2+2H+", 72.6, "NBS"),
    ("Co+2+NH4+=Co(NH3)+2+H+", 39.0, "sign"),
    ("Co+2+2NH4+=Co(NH3)2+2+2H+", 78.0, "estimate"),
    ("Co+2+3NH4+=Co(NH3)3+2+3H+", 117.0, "estimate"),
    ("Co+2+4NH4+=Co(NH3)4+2+4H+", 156.0, "estimate"),
    ("Co+2+5NH4+=Co(NH3)5+2+5H+", 195.0, "estimate"),
    ("Hg(OH)2+2NH4+=Hg(NH3)2+2+2H2O", -38.7, "sign"),
    ("Hg(OH)2+3NH4+=Hg(NH3)3+2+2H2O+H+", -0.7, "sign"),
    ("Hg(OH)2+4NH4+=Hg(NH3)4+2+2H2O+2H+", 36.3, "sign"),
    ("Zn+2+NH3=Zn(NH3)+2", -14.6, "estimate"),
    ("Zn+2+2NH3=Zn(NH3)2+2", -29.2, "estimate"),
    ("Zn+2+3NH3=Zn(NH3)3+2", -43.8, "estimate"),
    ("Zn+2+4NH3=Zn(NH3)4+2", -58.4, "NBS"),
    ("Cd+2+NH3=Cd(NH3)+2", -14.8, "estimate"),
    ("Cd+2+2NH3=Cd(NH3)2+2", -29.6, "NBS"),
    ("Cd+2+4NH3=Cd(NH3)4+2", -53.1, "NBS"),
    ("Ag++2Thiosulfate-2=Ag(Thiosulfate)2-3", -86.7, "NBS"),
    ("Cu+2+2Oxalate-2=Cu(Oxalate)2-2", -6.6, "NBS"),
    ("Zn+2+2Oxalate-2=Zn(Oxalate)2-2", 2.1, "NBS"),
    ("Mn+2+Oxalate-2=Mn(Oxalate)", 6.2, "NBS"),
];

/// The assembled database with these heats in it.
pub fn complete(database: &[u8]) -> Vec<u8> {
    super::hydroxide_heats::fill(database, true, |section, reaction, _| {
        (section == "SOLUTION_SPECIES")
            .then(|| HEATS.iter().find(|row| row.0 == reaction))
            .flatten()
            .map(|row| row.1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_in_the_database_it_corrects() {
        let squeezed: String = [crate::databases::minteq_v4(), crate::databases::wateq4f()]
            .iter()
            .flat_map(|db| {
                String::from_utf8_lossy(db)
                    .lines()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .map(|line| {
                line.chars()
                    .filter(|c| !c.is_whitespace())
                    .collect::<String>()
                    + "\n"
            })
            .collect();
        for (reaction, _, _) in HEATS {
            assert!(squeezed.contains(&format!("{reaction}\n")), "{reaction}");
        }
    }

    #[test]
    fn a_stated_heat_is_replaced_and_the_constant_kept() {
        let done = String::from_utf8(complete(
            b"SOLUTION_SPECIES\nAg+ + 2 NH4+ = Ag(NH3)2+ + 2 H+\n log_k -11.268\n delta_h -160 kJ\n -gamma 0 0\nEND",
        ))
        .unwrap();
        assert!(
            done.contains("log_k -11.268\n\tdelta_h 48.2 kJ\n -gamma"),
            "{done}"
        );
    }
}
