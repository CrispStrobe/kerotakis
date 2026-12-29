//! Stoichiometry, charge, and active-site conservation linting for kinetic networks.

use super::*;

/// The order key that means "the proton activity of this solution".
///
/// Acid dependence cannot be read from the inventory: adding HCl to water
/// leaves chloride in the vessel and puts the proton into the solution's
/// charge balance, where PHREEQC computes its activity. So a rate law that
/// depends on acid reads 10^-pH — the *activity* the aqueous engine
/// actually solved for, not a nominal concentration.
pub const PROTON: &str = "H+";

/// A compiled set of reactions evaluated together.
#[derive(Debug, Clone, Copy)]
pub struct ReactionNetwork<'a> {
    pub id: &'a str,
    pub reactions: &'a [KineticReaction<'a>],
}

pub const NETWORK: ReactionNetwork<'static> = ReactionNetwork {
    id: "kerotakis-curated-kinetics",
    reactions: REGISTRY,
};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NetworkLintError {
    #[error("{reaction}: stoichiometric coefficient for {species} is not finite and non-zero")]
    InvalidCoefficient { reaction: String, species: String },
    #[error("{reaction}: species '{species}' is absent from the registry")]
    UnknownSpecies { reaction: String, species: String },
    #[error("{reaction}: formula for '{species}' cannot be parsed: {detail}")]
    InvalidFormula {
        reaction: String,
        species: String,
        detail: String,
    },
    #[error("{reaction}: element {element} has net coefficient {imbalance:+.6}")]
    ElementImbalance {
        reaction: String,
        element: String,
        imbalance: f64,
    },
    #[error("{reaction}: charge/electron bookkeeping has net coefficient {imbalance:+.6}")]
    ChargeImbalance { reaction: String, imbalance: f64 },
    #[error("{reaction}: site '{site}' has net coefficient {imbalance:+.6}")]
    SiteImbalance {
        reaction: String,
        site: String,
        imbalance: f64,
    },
}

/// Audit the exact stoichiometric vectors the runtime applies.
pub fn lint_network(network: &ReactionNetwork<'_>) -> Result<(), Vec<NetworkLintError>> {
    let mut errors = Vec::new();
    for reaction in network.reactions {
        errors.extend(lint_reaction(reaction));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn lint_reaction(reaction: &KineticReaction<'_>) -> Vec<NetworkLintError> {
    const TOLERANCE: f64 = 1e-9;
    let mut errors = Vec::new();
    let mut elements: BTreeMap<String, f64> = BTreeMap::new();
    let mut charge = 0.0;

    for term in reaction.stoichiometry {
        if !term.coefficient.is_finite() || term.coefficient == 0.0 {
            errors.push(NetworkLintError::InvalidCoefficient {
                reaction: reaction.id.to_string(),
                species: term.species.to_string(),
            });
            continue;
        }
        let Some(data) = crate::species::lookup_key(term.species) else {
            errors.push(NetworkLintError::UnknownSpecies {
                reaction: reaction.id.to_string(),
                species: term.species.to_string(),
            });
            continue;
        };
        let formula = match crate::stoich::parse_formula(data.formula) {
            Ok(formula) => formula,
            Err(error) => {
                errors.push(NetworkLintError::InvalidFormula {
                    reaction: reaction.id.to_string(),
                    species: term.species.to_string(),
                    detail: error.to_string(),
                });
                continue;
            }
        };
        for (element, count) in formula.counts {
            *elements.entry(element).or_default() += term.coefficient * count;
        }
        charge += term.coefficient * formula.charge;
    }

    for (element, imbalance) in elements {
        if imbalance.abs() > TOLERANCE {
            errors.push(NetworkLintError::ElementImbalance {
                reaction: reaction.id.to_string(),
                element,
                imbalance,
            });
        }
    }

    // An electron on the product side has coefficient +1 and charge -1.
    // `electrons` therefore subtracts from the molecular charge delta.
    let charge_imbalance = charge - reaction.electrons;
    if charge_imbalance.abs() > TOLERANCE {
        errors.push(NetworkLintError::ChargeImbalance {
            reaction: reaction.id.to_string(),
            imbalance: charge_imbalance,
        });
    }

    let mut sites: BTreeMap<&str, f64> = BTreeMap::new();
    for term in reaction.sites {
        *sites.entry(term.site).or_default() += term.coefficient;
    }
    for (site, imbalance) in sites {
        if imbalance.abs() > TOLERANCE {
            errors.push(NetworkLintError::SiteImbalance {
                reaction: reaction.id.to_string(),
                site: site.to_string(),
                imbalance,
            });
        }
    }
    errors
}
