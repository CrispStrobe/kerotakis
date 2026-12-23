//! Tin(II) and tin(IV) as two elements.
//!
//! minteq.v4.dat holds them in one redox couple (`Sn(2)`, `Sn(4)`), so a
//! solve oxidises tin(II) by whatever electron activity the solution happens
//! to have: 0.01 mol of tin(II) chloride in lye came back as five sixths
//! tin(IV) with no oxidant in the beaker. The bench lets only the couples of
//! `FAST_REDOX` run by themselves. As sulfite and the hexacyanoferrates have
//! it already, each state is therefore an element of its own: `Sn` is tin(II)
//! with the database's species and constants unchanged, tin(IV) is
//! [`TIN_FOUR`]. The one reaction between them is left out. The vendored file
//! is not touched.

/// The name tin(IV) goes by in the routed database.
pub const TIN_FOUR: &str = "Stannic";

const TIN_FOUR_MASTER: &str = "Sn(OH)6-2";

/// minteq.v4 with tin split.
pub fn split(database: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(database);
    let mut out = String::with_capacity(text.len() + 512);
    let mut in_couple = false;
    for line in text.lines() {
        let code = line.split('#').next().unwrap_or("");
        let fields: Vec<&str> = code.split_whitespace().collect();
        match fields.as_slice() {
            ["Sn", ..] if fields.get(1) == Some(&TIN_FOUR_MASTER) => {
                out.push_str("Sn        Sn(OH)2   0         Sn        118.71\n");
                out.push_str(&format!(
                    "{TIN_FOUR}   {TIN_FOUR}(OH)6-2 0     {TIN_FOUR}   118.71\n"
                ));
                continue;
            }
            ["Sn(2)" | "Sn(4)", ..] => continue,
            _ => {}
        }
        if code.contains('=') {
            let four = code.contains(TIN_FOUR_MASTER);
            // The couple becomes the identity reaction of tin(II)'s master.
            in_couple = four && fields.contains(&"Sn(OH)2");
            if in_couple {
                out.push_str("Sn(OH)2 = Sn(OH)2\n");
                continue;
            }
            if four {
                out.push_str(&rename(line));
                out.push('\n');
                continue;
            }
        } else if in_couple && fields.first() == Some(&"log_k") {
            out.push_str("          log_k 0\n");
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.into_bytes()
}

/// `Sn` as an element symbol, not the start of a longer one.
fn rename(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 32);
    let mut rest = line;
    while let Some(at) = rest.find("Sn") {
        out.push_str(&rest[..at]);
        rest = &rest[at + 2..];
        let longer = rest.starts_with(|c: char| c.is_ascii_lowercase());
        out.push_str(if longer { "Sn" } else { TIN_FOUR });
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_states_share_no_reaction_and_keep_their_constants() {
        let source = crate::databases::MINTEQ_V4;
        let text = String::from_utf8(split(source)).unwrap();
        for line in text.lines().map(|l| l.split('#').next().unwrap_or("")) {
            let two = line.contains("Sn(OH)2");
            assert!(!(two && line.contains(TIN_FOUR)), "{line}");
            assert!(!line.contains(TIN_FOUR_MASTER), "{line}");
        }
        assert!(text.contains("StannicS2 + 6 H2O = Stannic(OH)6-2 + 4 H+ + 2 HS-"));
        assert!(text.contains("SnS + 2 H2O = Sn(OH)2 + H+ + HS-"));
        let count = |t: &str| t.lines().filter(|l| l.contains("log_k")).count();
        assert_eq!(count(&text), count(&String::from_utf8_lossy(source)));
    }
}
