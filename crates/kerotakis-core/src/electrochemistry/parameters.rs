//! Reviewed electrode kinetic records, validity domains, and parameter selection.

use super::*;

/// Exact preparation label for the reviewed stainless-steel HER measurement.
pub const VAN_EDE_STAINLESS_PREPARATION: &str = "1 um diamond polish; ethanol degreased; ultrasonicated 3 min; cathodically polarized at -1.5 V vs Ag/AgCl/saturated KCl for 5 min; immersed 0.5 h";
pub const HAN_Q345R_PREPARATION: &str = "Q345R cross-section; ground through 800 grit SiC; acetone ultrasonication 10 min; ethanol rinse; nitrogen dried; tested immediately";

pub(super) fn han_q345r_validity() -> KineticValidityDomain {
    KineticValidityDomain {
        temperature_min_k: 303.15,
        temperature_max_k: 353.15,
        activities: vec![ActivityBound {
            species: "H+".into(),
            minimum: 1.0e-9,
            maximum: 1.0e-5,
        }],
        surface_preparation: HAN_Q345R_PREPARATION.into(),
        hydrodynamics: HydrodynamicDomain {
            rotation_rate_rpm: None,
            fluid_velocity_m_per_s: Some(ParameterBound {
                minimum: 0.0,
                maximum: 0.0,
            }),
            diffusion_layer_m: None,
        },
        validated_slices: vec![
            KineticValiditySlice {
                temperature_min_k: 303.15,
                temperature_max_k: 303.15,
                activities: vec![ActivityBound {
                    species: "H+".into(),
                    minimum: 1.0e-9,
                    maximum: 1.0e-5,
                }],
            },
            KineticValiditySlice {
                temperature_min_k: 303.15,
                temperature_max_k: 353.15,
                activities: vec![ActivityBound {
                    species: "H+".into(),
                    minimum: 1.0e-6,
                    maximum: 1.0e-6,
                }],
            },
        ],
        note: "Initial active corrosion in static 1 wt.% NaCl; published model validated at 30 degC over pH 5-9 and at pH 6 over 30-80 degC; no passive layer".into(),
    }
}

/// Reviewed records and explicitly quarantined candidates from permissive
/// sources. Runtime selection admits only `reviewed` entries. Each measured
/// entry is one compatible ensemble, never a range midpoint.
pub static EXCHANGE_CURRENTS: std::sync::LazyLock<Vec<ExchangeCurrentRecord>> =
    std::sync::LazyLock::new(|| {
        vec![ExchangeCurrentRecord {
            id: "van-ede-2024-her-x5crni18-10-1200rpm-up-mean".into(),
            reaction: "H+/H2".into(),
            electrode_material: "X5CrNi18-10 stainless steel".into(),
            kinetics: ElectrodeKineticModel::DirectionalTafel {
                direction: TafelDirection::Cathodic,
                exchange_current_density_a_per_m2: (1.1e-2 + 1.7e-2 + 1.7e-2) / 3.0,
                tafel_slope_v_per_decade: (0.16 + 0.14 + 0.16) / 3.0,
                electrons_per_extent: 2.0,
            },
            evidence: KineticEvidenceKind::MeasuredFit,
            scaling: None,
            validity: KineticValidityDomain {
                temperature_min_k: 289.15,
                temperature_max_k: 289.15,
                activities: vec![ActivityBound {
                    species: "H+".into(),
                    minimum: 10.0_f64.powf(-7.5),
                    maximum: 10.0_f64.powf(-7.5),
                }],
                surface_preparation: VAN_EDE_STAINLESS_PREPARATION.into(),
                hydrodynamics: HydrodynamicDomain {
                    rotation_rate_rpm: Some(ParameterBound {
                        minimum: 1200.0,
                        maximum: 1200.0,
                    }),
                    fluid_velocity_m_per_s: None,
                    diffusion_layer_m: None,
                },
                validated_slices: Vec::new(),
                note: "N2-deaerated 0.1 M boric-acid/borax buffer at pH 7.5 with 0.027 M chloride; oxygen below 0.30 ppm; 0.50 mV/s initial upward scan; three repetitions".into(),
            },
            source: "M. C. van Ede and U. Angst, Tafel slopes and exchange current densities of oxygen reduction and hydrogen evolution on steel, Corrosion Engineering, Science and Technology (2024), doi:10.1177/1478422X241227829, Supplementary Table B1".into(),
            license: PermissiveDataLicense::CcBy40,
            relative_uncertainty: None,
            parameter_envelope: None,
            directional_tafel_envelope: Some(DirectionalTafelEnvelope {
                exchange_current_density_a_per_m2: ParameterBound {
                    minimum: 1.1e-2,
                    maximum: 1.7e-2,
                },
                tafel_slope_v_per_decade: ParameterBound {
                    minimum: 0.14,
                    maximum: 0.16,
                },
                replicate_count: 3,
            }),
            uncertainty_note: "Nominal values are arithmetic means computed from all three exact 1200 rpm, 0.50 mV/s upward-scan repetitions in Table B1 (j0 0.011, 0.017, 0.017 A/m2; |b| 0.16, 0.14, 0.16 V/dec). The envelope is their observed min/max, not an independent Gaussian distribution; other scan and rotation settings remain different domains.".into(),
            reviewed: true,
        }, ExchangeCurrentRecord {
            id: "van-ede-2024-orr-x5crni18-10-1200rpm-up-mean".into(),
            reaction: "O2/H2O/OH-".into(),
            electrode_material: "X5CrNi18-10 stainless steel".into(),
            kinetics: ElectrodeKineticModel::DirectionalTafel {
                direction: TafelDirection::Cathodic,
                exchange_current_density_a_per_m2: (3.5e-7 + 1.9e-7 + 4.2e-7) / 3.0,
                tafel_slope_v_per_decade: (0.18 + 0.17 + 0.18) / 3.0,
                electrons_per_extent: 4.0,
            },
            evidence: KineticEvidenceKind::MeasuredFit,
            scaling: None,
            validity: KineticValidityDomain {
                temperature_min_k: 293.15,
                temperature_max_k: 293.15,
                activities: vec![ActivityBound {
                    species: "H+".into(),
                    minimum: 10.0_f64.powf(-7.5),
                    maximum: 10.0_f64.powf(-7.5),
                }],
                surface_preparation: VAN_EDE_STAINLESS_PREPARATION.into(),
                hydrodynamics: HydrodynamicDomain {
                    rotation_rate_rpm: Some(ParameterBound {
                        minimum: 1200.0,
                        maximum: 1200.0,
                    }),
                    fluid_velocity_m_per_s: None,
                    diffusion_layer_m: None,
                },
                validated_slices: Vec::new(),
                note: "Air-bubbled 0.1 M boric-acid/borax buffer at pH 7.5 with 0.027 M chloride; room temperature around 20 degC; 0.50 mV/s initial upward scan; three repetitions".into(),
            },
            source: "M. C. van Ede and U. Angst, Tafel slopes and exchange current densities of oxygen reduction and hydrogen evolution on steel, Corrosion Engineering, Science and Technology (2024), doi:10.1177/1478422X241227829, Supplementary Table C1".into(),
            license: PermissiveDataLicense::CcBy40,
            relative_uncertainty: None,
            parameter_envelope: None,
            directional_tafel_envelope: Some(DirectionalTafelEnvelope {
                exchange_current_density_a_per_m2: ParameterBound {
                    minimum: 1.9e-7,
                    maximum: 4.2e-7,
                },
                tafel_slope_v_per_decade: ParameterBound {
                    minimum: 0.17,
                    maximum: 0.18,
                },
                replicate_count: 3,
            }),
            uncertainty_note: "Nominal values are arithmetic means computed from all three exact 1200 rpm, 0.50 mV/s upward-scan repetitions in Table C1 (i0,O2 3.5e-7, 1.9e-7, 4.2e-7 A/m2; |b_cath| 0.18, 0.17, 0.18 V/dec). The envelope is their observed min/max. Their measured limiting currents (2.2, 1.6, 2.2 A/m2) are validation evidence, not embedded kinetics: runtime transport remains computed from its oxygen inventory and diffusion model.".into(),
            reviewed: true,
        }, ExchangeCurrentRecord {
            id: "han-2018-q345r-fe-dissolution-model".into(),
            reaction: "Fe+2/Fe".into(),
            electrode_material: "Q345R steel".into(),
            kinetics: ElectrodeKineticModel::DirectionalTafel {
                direction: TafelDirection::Anodic,
                exchange_current_density_a_per_m2: 1.0,
                tafel_slope_v_per_decade: 0.070,
                electrons_per_extent: 2.0,
            },
            evidence: KineticEvidenceKind::PublishedModelPendingReproduction,
            scaling: Some(KineticConditionScaling {
                reference_temperature_k: 298.15,
                activation_enthalpy_j_per_mol: 37_500.0,
                activity_terms: Vec::new(),
                tafel_slope: None,
            }),
            validity: han_q345r_validity(),
            source: "Han et al., Corrosion Behaviors of Q345R Steel at the Initial Stage in an Oxygen-Containing Aqueous Environment: Experiment and Modeling, Materials 11 (2018) 1462, doi:10.3390/ma11081462, equations 23-25 and Tables 1-4".into(),
            license: PermissiveDataLicense::CcBy40,
            relative_uncertainty: None,
            parameter_envelope: None,
            directional_tafel_envelope: None,
            uncertainty_note: "This is the article's published model parameterisation, not a direct exchange-current fit from one polarization branch. The paper uses j0,Fe(ref)=1 A/m2 at 298.15 K, activation enthalpy 37.5 kJ/mol and 70 mV/dec; its pH order is zero throughout the candidate pH 5-9 domain. The source reports results only on two intersecting slices, which are retained rather than expanded to their Cartesian product. Literal reproduction does not match the reported model current, so runtime selection excludes this record.".into(),
            reviewed: false,
        }, ExchangeCurrentRecord {
            id: "han-2018-q345r-oxygen-reduction-model".into(),
            reaction: "O2/H2O/OH-".into(),
            electrode_material: "Q345R steel".into(),
            kinetics: ElectrodeKineticModel::DirectionalTafel {
                direction: TafelDirection::Cathodic,
                exchange_current_density_a_per_m2: 2.8e-3,
                tafel_slope_v_per_decade: 0.120,
                electrons_per_extent: 4.0,
            },
            evidence: KineticEvidenceKind::PublishedModelPendingReproduction,
            scaling: Some(KineticConditionScaling {
                reference_temperature_k: 303.15,
                activation_enthalpy_j_per_mol: 23_200.0,
                activity_terms: vec![ActivityPowerLaw {
                    species: "H+".into(),
                    reference_activity: 1.0e-4,
                    exponent: TemperatureDependentExponent::Linear {
                        intercept: 0.0,
                        slope_per_k: -0.001678,
                    },
                }],
                tafel_slope: None,
            }),
            validity: han_q345r_validity(),
            source: "Han et al., Materials 11 (2018) 1462, doi:10.3390/ma11081462, equations 2-11 and Table 1".into(),
            license: PermissiveDataLicense::CcBy40,
            relative_uncertainty: None,
            parameter_envelope: None,
            directional_tafel_envelope: None,
            uncertainty_note: "Published Q345R mixed-potential candidate: j0,O2(ref)=2.8e-3 A/m2 at 303.15 K, activation enthalpy 23.2 kJ/mol, fixed 0.120 V/dec cathodic slope and temperature-dependent proton-activity exponent -0.001678*T. Oxygen diffusion is computed separately from state. Literal reproduction does not match the reported model current, so runtime selection excludes this record.".into(),
            reviewed: false,
        }, ExchangeCurrentRecord {
            id: "han-2018-q345r-proton-reduction-model".into(),
            reaction: "H+/H2".into(),
            electrode_material: "Q345R steel".into(),
            kinetics: ElectrodeKineticModel::DirectionalTafel {
                direction: TafelDirection::Cathodic,
                exchange_current_density_a_per_m2: 0.03,
                tafel_slope_v_per_decade: 2.303 * GAS_CONSTANT * 298.15 / (0.5 * FARADAY),
                electrons_per_extent: 2.0,
            },
            evidence: KineticEvidenceKind::PublishedModelPendingReproduction,
            scaling: Some(KineticConditionScaling {
                reference_temperature_k: 298.15,
                activation_enthalpy_j_per_mol: 30_000.0,
                activity_terms: vec![ActivityPowerLaw {
                    species: "H+".into(),
                    reference_activity: 1.0e-4,
                    exponent: TemperatureDependentExponent::Constant { value: 0.5 },
                }],
                tafel_slope: Some(TafelSlopeTemperatureModel::TransferCoefficient {
                    alpha: 0.5,
                    electrons_in_rate_step: 1.0,
                }),
            }),
            validity: han_q345r_validity(),
            source: "Han et al., Materials 11 (2018) 1462, doi:10.3390/ma11081462, equations 12-18 and Table 1".into(),
            license: PermissiveDataLicense::CcBy40,
            relative_uncertainty: None,
            parameter_envelope: None,
            directional_tafel_envelope: None,
            uncertainty_note: "Published Q345R mixed-potential candidate: j0,H+(ref)=0.03 A/m2 at 298.15 K, activation enthalpy 30 kJ/mol, half-order proton dependence and a Tafel slope computed from alpha=0.5 and a one-electron rate step. Proton diffusion is computed separately from state. Literal reproduction does not match the reported model current, so runtime selection excludes this record.".into(),
            reviewed: false,
        }, ExchangeCurrentRecord {
            id: "han-2018-q345r-water-reduction-model".into(),
            reaction: "H2O/H2/OH-".into(),
            electrode_material: "Q345R steel".into(),
            kinetics: ElectrodeKineticModel::DirectionalTafel {
                direction: TafelDirection::Cathodic,
                exchange_current_density_a_per_m2: 1.4e-5,
                tafel_slope_v_per_decade: 2.303 * GAS_CONSTANT * 293.15 / (0.5 * FARADAY),
                electrons_per_extent: 2.0,
            },
            evidence: KineticEvidenceKind::PublishedModelPendingReproduction,
            scaling: Some(KineticConditionScaling {
                reference_temperature_k: 293.15,
                activation_enthalpy_j_per_mol: 30_000.0,
                activity_terms: vec![ActivityPowerLaw {
                    species: "H+".into(),
                    reference_activity: 1.0e-4,
                    exponent: TemperatureDependentExponent::Constant { value: -0.5 },
                }],
                tafel_slope: Some(TafelSlopeTemperatureModel::TransferCoefficient {
                    alpha: 0.5,
                    electrons_in_rate_step: 1.0,
                }),
            }),
            validity: han_q345r_validity(),
            source: "Han et al., Materials 11 (2018) 1462, doi:10.3390/ma11081462, equations 19-22 and Table 1".into(),
            license: PermissiveDataLicense::CcBy40,
            relative_uncertainty: None,
            parameter_envelope: None,
            directional_tafel_envelope: None,
            uncertainty_note: "Published Q345R mixed-potential candidate: j0,H2O(ref)=1.4e-5 A/m2 at 293.15 K, activation enthalpy 30 kJ/mol, inverse half-order proton dependence and a Tafel slope computed from alpha=0.5 and a one-electron rate step. Literal reproduction does not match the reported model current, so runtime selection excludes this record.".into(),
            reviewed: false,
        }]
    });

/// Closed allowlist for parameter records that may ship with the engine.
/// An NC, copyleft or unknown licence cannot be represented accidentally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissiveDataLicense {
    PublicDomain,
    Cc0,
    CcBy40,
    Mit,
    Bsd3Clause,
    Apache20,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KineticEvidenceKind {
    MeasuredFit,
    PublishedValidatedModel,
    PublishedModelPendingReproduction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KineticConditionScaling {
    pub reference_temperature_k: f64,
    pub activation_enthalpy_j_per_mol: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activity_terms: Vec<ActivityPowerLaw>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tafel_slope: Option<TafelSlopeTemperatureModel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivityPowerLaw {
    pub species: String,
    pub reference_activity: f64,
    pub exponent: TemperatureDependentExponent,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum TemperatureDependentExponent {
    Constant { value: f64 },
    Linear { intercept: f64, slope_per_k: f64 },
}

impl TemperatureDependentExponent {
    fn at(self, temperature_k: f64) -> f64 {
        match self {
            Self::Constant { value } => value,
            Self::Linear {
                intercept,
                slope_per_k,
            } => intercept + slope_per_k * temperature_k,
        }
    }

    fn validate(self) -> bool {
        match self {
            Self::Constant { value } => value.is_finite(),
            Self::Linear {
                intercept,
                slope_per_k,
            } => intercept.is_finite() && slope_per_k.is_finite(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum TafelSlopeTemperatureModel {
    TransferCoefficient {
        alpha: f64,
        electrons_in_rate_step: f64,
    },
}

impl TafelSlopeTemperatureModel {
    fn at(self, temperature_k: f64) -> Result<f64, &'static str> {
        let Self::TransferCoefficient {
            alpha,
            electrons_in_rate_step,
        } = self;
        if !alpha.is_finite()
            || alpha <= 0.0
            || !electrons_in_rate_step.is_finite()
            || electrons_in_rate_step <= 0.0
            || !temperature_k.is_finite()
            || temperature_k <= 0.0
        {
            return Err("Tafel slope temperature model is not physical");
        }
        Ok(2.303 * GAS_CONSTANT * temperature_k / (alpha * electrons_in_rate_step * FARADAY))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TafelDirection {
    Anodic,
    Cathodic,
}

/// A reviewed kinetic law may describe a complete reversible couple or one
/// experimentally isolated Tafel branch. Directional data remain directional;
/// an unmeasured reverse transfer coefficient is never manufactured.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum ElectrodeKineticModel {
    ButlerVolmer {
        parameters: ButlerVolmerParams,
    },
    DirectionalTafel {
        direction: TafelDirection,
        exchange_current_density_a_per_m2: f64,
        tafel_slope_v_per_decade: f64,
        electrons_per_extent: f64,
    },
    /// Piecewise anodic law for an active branch followed by a passive
    /// plateau and, optionally, transpassive growth. The reference frame of
    /// both transition potentials is explicit.
    ActivePassive {
        exchange_current_density_a_per_m2: f64,
        active_tafel_slope_v_per_decade: f64,
        electrons_per_extent: f64,
        #[serde(alias = "passivation_onset_overpotential_v")]
        passivation_onset_potential_v: f64,
        #[serde(default, skip_serializing_if = "PotentialFrame::is_overpotential")]
        transition_potential_frame: PotentialFrame,
        passive_current_density_a_per_m2: f64,
        transpassive: Option<TranspassiveBranch>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TranspassiveBranch {
    #[serde(alias = "onset_overpotential_v")]
    pub onset_potential_v: f64,
    pub tafel_slope_v_per_decade: f64,
}

/// Coordinate system used by empirical transition potentials. Kinetic
/// overpotential always remains relative to the reaction equilibrium; this
/// frame controls only passivation/transpassivation boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PotentialFrame {
    #[default]
    Overpotential,
    StandardHydrogen,
    DeclaredReference {
        volts_vs_she: f64,
    },
}

impl PotentialFrame {
    pub fn is_overpotential(&self) -> bool {
        matches!(self, Self::Overpotential)
    }

    fn validate(&self) -> bool {
        match self {
            Self::Overpotential | Self::StandardHydrogen => true,
            Self::DeclaredReference { volts_vs_she } => volts_vs_she.is_finite(),
        }
    }

    fn coordinate(
        &self,
        overpotential_v: f64,
        electrode_potential_she_v: Option<f64>,
    ) -> Option<f64> {
        match self {
            Self::Overpotential => Some(overpotential_v),
            Self::StandardHydrogen => electrode_potential_she_v,
            Self::DeclaredReference { volts_vs_she, .. } => {
                electrode_potential_she_v.map(|potential| potential - volts_vs_she)
            }
        }
    }
}

impl ElectrodeKineticModel {
    pub fn validate(self) -> Result<(), &'static str> {
        match self {
            Self::ButlerVolmer { parameters } => parameters.validate(),
            Self::DirectionalTafel {
                exchange_current_density_a_per_m2,
                tafel_slope_v_per_decade,
                electrons_per_extent,
                ..
            } if exchange_current_density_a_per_m2.is_finite()
                && exchange_current_density_a_per_m2 > 0.0
                && tafel_slope_v_per_decade.is_finite()
                && tafel_slope_v_per_decade > 0.0
                && electrons_per_extent.is_finite()
                && electrons_per_extent > 0.0 =>
            {
                Ok(())
            }
            Self::DirectionalTafel { .. } => Err(
                "directional Tafel current, slope and electron count must be finite and positive",
            ),
            Self::ActivePassive {
                exchange_current_density_a_per_m2,
                active_tafel_slope_v_per_decade,
                electrons_per_extent,
                passivation_onset_potential_v,
                transition_potential_frame,
                passive_current_density_a_per_m2,
                transpassive,
            } if exchange_current_density_a_per_m2.is_finite()
                && exchange_current_density_a_per_m2 > 0.0
                && active_tafel_slope_v_per_decade.is_finite()
                && active_tafel_slope_v_per_decade > 0.0
                && electrons_per_extent.is_finite()
                && electrons_per_extent > 0.0
                && passivation_onset_potential_v.is_finite()
                && transition_potential_frame.validate()
                && passive_current_density_a_per_m2.is_finite()
                && passive_current_density_a_per_m2 > 0.0
                && transpassive.is_none_or(|branch| {
                    branch.onset_potential_v.is_finite()
                        && branch.onset_potential_v > passivation_onset_potential_v
                        && branch.tafel_slope_v_per_decade.is_finite()
                        && branch.tafel_slope_v_per_decade > 0.0
                }) =>
            {
                Ok(())
            }
            Self::ActivePassive { .. } => Err(
                "active/passive currents, slopes and electron count must be positive, with ordered finite transition potentials",
            ),
        }
    }

    pub fn electrons_per_extent(self) -> f64 {
        match self {
            Self::ButlerVolmer { parameters } => parameters.n,
            Self::DirectionalTafel {
                electrons_per_extent,
                ..
            } => electrons_per_extent,
            Self::ActivePassive {
                electrons_per_extent,
                ..
            } => electrons_per_extent,
        }
    }

    pub fn current_density(self, overpotential_v: f64, temperature_k: f64) -> f64 {
        self.current_density_in_frame(overpotential_v, None, temperature_k)
    }

    /// Evaluate kinetics with both thermodynamic overpotential and the
    /// absolute SHE electrode potential available to empirical transitions.
    pub fn current_density_at(
        self,
        electrode_potential_she_v: f64,
        equilibrium_potential_she_v: f64,
        temperature_k: f64,
    ) -> f64 {
        self.current_density_in_frame(
            electrode_potential_she_v - equilibrium_potential_she_v,
            Some(electrode_potential_she_v),
            temperature_k,
        )
    }

    fn current_density_in_frame(
        self,
        overpotential_v: f64,
        electrode_potential_she_v: Option<f64>,
        temperature_k: f64,
    ) -> f64 {
        match self {
            Self::ButlerVolmer { parameters } => {
                parameters.current_density(overpotential_v, temperature_k)
            }
            Self::DirectionalTafel {
                direction,
                exchange_current_density_a_per_m2,
                tafel_slope_v_per_decade,
                ..
            } if self.validate().is_ok()
                && overpotential_v.is_finite()
                && temperature_k.is_finite()
                && temperature_k > 0.0 =>
            {
                let signed_decades = match direction {
                    TafelDirection::Anodic => overpotential_v / tafel_slope_v_per_decade,
                    TafelDirection::Cathodic => -overpotential_v / tafel_slope_v_per_decade,
                };
                let magnitude = exchange_current_density_a_per_m2
                    * 10.0_f64.powf(signed_decades.clamp(-300.0, 300.0));
                match direction {
                    TafelDirection::Anodic => magnitude,
                    TafelDirection::Cathodic => -magnitude,
                }
            }
            Self::DirectionalTafel { .. } => f64::NAN,
            Self::ActivePassive {
                exchange_current_density_a_per_m2,
                active_tafel_slope_v_per_decade,
                passivation_onset_potential_v,
                transition_potential_frame,
                passive_current_density_a_per_m2,
                transpassive,
                ..
            } if self.validate().is_ok()
                && overpotential_v.is_finite()
                && temperature_k.is_finite()
                && temperature_k > 0.0 =>
            {
                let Some(transition_potential_v) = transition_potential_frame
                    .coordinate(overpotential_v, electrode_potential_she_v)
                else {
                    return f64::NAN;
                };
                if transition_potential_v < passivation_onset_potential_v {
                    exchange_current_density_a_per_m2
                        * 10.0_f64.powf(
                            (overpotential_v / active_tafel_slope_v_per_decade)
                                .clamp(-300.0, 300.0),
                        )
                } else {
                    match transpassive {
                        Some(branch) if transition_potential_v >= branch.onset_potential_v => {
                            passive_current_density_a_per_m2
                                * 10.0_f64.powf(
                                    ((transition_potential_v - branch.onset_potential_v)
                                        / branch.tafel_slope_v_per_decade)
                                        .clamp(0.0, 300.0),
                                )
                        }
                        _ => passive_current_density_a_per_m2,
                    }
                }
            }
            Self::ActivePassive { .. } => f64::NAN,
        }
    }

    fn at_conditions(
        self,
        prefactor_factor: f64,
        condition_slope_v_per_decade: Option<f64>,
    ) -> Result<Self, &'static str> {
        if !prefactor_factor.is_finite() || prefactor_factor <= 0.0 {
            return Err("kinetic prefactor scale must be finite and positive");
        }
        let scaled = match self {
            Self::ButlerVolmer { mut parameters } => {
                if condition_slope_v_per_decade.is_some() {
                    return Err(
                        "a Tafel slope override cannot be applied to Butler-Volmer kinetics",
                    );
                }
                parameters.j0 *= prefactor_factor;
                Self::ButlerVolmer { parameters }
            }
            Self::DirectionalTafel {
                direction,
                exchange_current_density_a_per_m2,
                tafel_slope_v_per_decade,
                electrons_per_extent,
            } => Self::DirectionalTafel {
                direction,
                exchange_current_density_a_per_m2: exchange_current_density_a_per_m2
                    * prefactor_factor,
                tafel_slope_v_per_decade: condition_slope_v_per_decade
                    .unwrap_or(tafel_slope_v_per_decade),
                electrons_per_extent,
            },
            Self::ActivePassive {
                exchange_current_density_a_per_m2,
                active_tafel_slope_v_per_decade,
                electrons_per_extent,
                passivation_onset_potential_v,
                transition_potential_frame,
                passive_current_density_a_per_m2,
                transpassive,
            } => {
                if condition_slope_v_per_decade.is_some() {
                    return Err(
                        "a Tafel slope override cannot yet be applied to active/passive kinetics",
                    );
                }
                Self::ActivePassive {
                    exchange_current_density_a_per_m2: exchange_current_density_a_per_m2
                        * prefactor_factor,
                    active_tafel_slope_v_per_decade,
                    electrons_per_extent,
                    passivation_onset_potential_v,
                    transition_potential_frame,
                    passive_current_density_a_per_m2: passive_current_density_a_per_m2
                        * prefactor_factor,
                    transpassive,
                }
            }
        };
        scaled.validate()?;
        Ok(scaled)
    }
}

impl KineticConditionScaling {
    fn validate(&self) -> bool {
        self.reference_temperature_k.is_finite()
            && self.reference_temperature_k > 0.0
            && self.activation_enthalpy_j_per_mol.is_finite()
            && self.activity_terms.iter().all(|term| {
                !term.species.trim().is_empty()
                    && term.reference_activity.is_finite()
                    && term.reference_activity > 0.0
                    && term.exponent.validate()
            })
            && self
                .tafel_slope
                .is_none_or(|model| model.at(self.reference_temperature_k).is_ok())
    }

    pub(super) fn factor(
        &self,
        temperature_k: f64,
        activities: &[(String, f64)],
    ) -> Result<f64, &'static str> {
        if !self.validate() || !temperature_k.is_finite() || temperature_k <= 0.0 {
            return Err("kinetic condition scaling is not physical");
        }
        let thermal = (-self.activation_enthalpy_j_per_mol / GAS_CONSTANT
            * (1.0 / temperature_k - 1.0 / self.reference_temperature_k))
            .exp();
        let activity = self.activity_terms.iter().try_fold(1.0, |factor, term| {
            let actual = activities
                .iter()
                .find(|(species, _)| species == &term.species)
                .map(|(_, value)| *value)
                .ok_or("condition scaling requires a missing activity")?;
            if !actual.is_finite() || actual <= 0.0 {
                return Err("condition scaling activities must be finite and positive");
            }
            Ok(factor * (actual / term.reference_activity).powf(term.exponent.at(temperature_k)))
        })?;
        let factor = thermal * activity;
        if factor.is_finite() && factor > 0.0 {
            Ok(factor)
        } else {
            Err("condition scaling produced a non-finite prefactor")
        }
    }
}

/// One activity constraint carried by a kinetic parameter record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivityBound {
    pub species: String,
    pub minimum: f64,
    pub maximum: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParameterBound {
    pub minimum: f64,
    pub maximum: f64,
}

impl ParameterBound {
    fn validate(self, strictly_positive: bool) -> bool {
        self.minimum.is_finite()
            && self.maximum.is_finite()
            && if strictly_positive {
                self.minimum > 0.0
            } else {
                self.minimum >= 0.0
            }
            && self.minimum <= self.maximum
    }

    fn contains(self, value: f64) -> bool {
        value.is_finite() && value >= self.minimum && value <= self.maximum
    }
}

/// Correlated bounds reported for one fitted parameter set. Runtime uses the
/// reviewed nominal parameters; sensitivity tools may evaluate this envelope
/// without manufacturing a probability distribution the source did not give.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KineticParameterEnvelope {
    pub exchange_current_density_a_per_m2: ParameterBound,
    pub alpha_anodic: ParameterBound,
    pub alpha_cathodic: ParameterBound,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DirectionalTafelEnvelope {
    pub exchange_current_density_a_per_m2: ParameterBound,
    pub tafel_slope_v_per_decade: ParameterBound,
    pub replicate_count: usize,
}

impl DirectionalTafelEnvelope {
    fn validates_nominal(self, nominal: ElectrodeKineticModel) -> bool {
        let ElectrodeKineticModel::DirectionalTafel {
            exchange_current_density_a_per_m2,
            tafel_slope_v_per_decade,
            ..
        } = nominal
        else {
            return false;
        };
        self.replicate_count > 0
            && self.exchange_current_density_a_per_m2.validate(true)
            && self.tafel_slope_v_per_decade.validate(true)
            && self
                .exchange_current_density_a_per_m2
                .contains(exchange_current_density_a_per_m2)
            && self
                .tafel_slope_v_per_decade
                .contains(tafel_slope_v_per_decade)
    }
}

impl KineticParameterEnvelope {
    fn validates_nominal(self, nominal: ElectrodeKineticModel) -> bool {
        let ElectrodeKineticModel::ButlerVolmer { parameters } = nominal else {
            return false;
        };
        self.exchange_current_density_a_per_m2.validate(true)
            && self.alpha_anodic.validate(true)
            && self.alpha_cathodic.validate(true)
            && self
                .exchange_current_density_a_per_m2
                .contains(parameters.j0)
            && self.alpha_anodic.contains(parameters.alpha_a)
            && self.alpha_cathodic.contains(parameters.alpha_c)
    }
}

/// Actual flow state at the electrode. Unspecified quantities cannot satisfy
/// a record that declares a bound for them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct HydrodynamicCondition {
    pub rotation_rate_rpm: Option<f64>,
    pub fluid_velocity_m_per_s: Option<f64>,
    pub diffusion_layer_m: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct HydrodynamicDomain {
    pub rotation_rate_rpm: Option<ParameterBound>,
    pub fluid_velocity_m_per_s: Option<ParameterBound>,
    pub diffusion_layer_m: Option<ParameterBound>,
}

impl HydrodynamicDomain {
    fn validate(self) -> bool {
        [
            self.rotation_rate_rpm,
            self.fluid_velocity_m_per_s,
            self.diffusion_layer_m,
        ]
        .into_iter()
        .flatten()
        .all(|bound| bound.validate(false))
    }

    fn accepts(self, actual: HydrodynamicCondition) -> bool {
        self.validate()
            && self
                .rotation_rate_rpm
                .is_none_or(|bound| actual.rotation_rate_rpm.is_some_and(|v| bound.contains(v)))
            && self.fluid_velocity_m_per_s.is_none_or(|bound| {
                actual
                    .fluid_velocity_m_per_s
                    .is_some_and(|v| bound.contains(v))
            })
            && self
                .diffusion_layer_m
                .is_none_or(|bound| actual.diffusion_layer_m.is_some_and(|v| bound.contains(v)))
    }
}

/// The measured domain of an electrochemical kinetic parameter set.
///
/// Thermodynamic feasibility may be extrapolated by the equilibrium solver;
/// kinetic measurements may not. A caller that cannot satisfy every bound
/// must return an unquantifiable result instead of borrowing the record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KineticValidityDomain {
    pub temperature_min_k: f64,
    pub temperature_max_k: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activities: Vec<ActivityBound>,
    pub surface_preparation: String,
    #[serde(default)]
    pub hydrodynamics: HydrodynamicDomain,
    /// Optional union of actually validated temperature/activity slices.
    /// The outer bounds above remain a cheap envelope; when slices are
    /// present, matching one complete slice is additionally required.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub validated_slices: Vec<KineticValiditySlice>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KineticValiditySlice {
    pub temperature_min_k: f64,
    pub temperature_max_k: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activities: Vec<ActivityBound>,
}

impl KineticValiditySlice {
    fn validate(&self) -> bool {
        self.temperature_min_k.is_finite()
            && self.temperature_max_k.is_finite()
            && self.temperature_min_k > 0.0
            && self.temperature_min_k <= self.temperature_max_k
            && valid_activity_bounds(&self.activities)
    }

    fn accepts(&self, temperature_k: f64, activities: &[(String, f64)]) -> bool {
        self.validate()
            && temperature_k >= self.temperature_min_k
            && temperature_k <= self.temperature_max_k
            && activity_bounds_accept(&self.activities, activities)
    }
}

pub(super) fn valid_activity_bounds(bounds: &[ActivityBound]) -> bool {
    bounds.iter().all(|bound| {
        !bound.species.trim().is_empty()
            && bound.minimum.is_finite()
            && bound.maximum.is_finite()
            && bound.minimum >= 0.0
            && bound.minimum <= bound.maximum
    })
}

pub(super) fn activity_bounds_accept(
    bounds: &[ActivityBound],
    activities: &[(String, f64)],
) -> bool {
    bounds.iter().all(|bound| {
        activities
            .iter()
            .find(|(species, _)| species == &bound.species)
            .is_some_and(|(_, activity)| {
                activity.is_finite() && *activity >= bound.minimum && *activity <= bound.maximum
            })
    })
}

impl KineticValidityDomain {
    pub fn validate(&self) -> bool {
        self.temperature_min_k.is_finite()
            && self.temperature_max_k.is_finite()
            && self.temperature_min_k > 0.0
            && self.temperature_min_k <= self.temperature_max_k
            && !self.surface_preparation.trim().is_empty()
            && !self.note.trim().is_empty()
            && self.hydrodynamics.validate()
            && valid_activity_bounds(&self.activities)
            && self.validated_slices.iter().all(|slice| {
                slice.validate()
                    && slice.temperature_min_k >= self.temperature_min_k
                    && slice.temperature_max_k <= self.temperature_max_k
            })
    }

    pub fn accepts(
        &self,
        temperature_k: f64,
        activities: &[(String, f64)],
        surface_preparation: Option<&str>,
        hydrodynamics: HydrodynamicCondition,
    ) -> bool {
        self.validate()
            && temperature_k.is_finite()
            && temperature_k >= self.temperature_min_k
            && temperature_k <= self.temperature_max_k
            && surface_preparation == Some(self.surface_preparation.as_str())
            && self.hydrodynamics.accepts(hydrodynamics)
            && activity_bounds_accept(&self.activities, activities)
            && (self.validated_slices.is_empty()
                || self
                    .validated_slices
                    .iter()
                    .any(|slice| slice.accepts(temperature_k, activities)))
    }
}

impl ExchangeCurrentRecord {
    pub fn kinetics_at(
        &self,
        temperature_k: f64,
        activities: &[(String, f64)],
    ) -> Result<ElectrodeKineticModel, &'static str> {
        match &self.scaling {
            Some(scaling) => self.kinetics.at_conditions(
                scaling.factor(temperature_k, activities)?,
                scaling
                    .tafel_slope
                    .map(|model| model.at(temperature_k))
                    .transpose()?,
            ),
            None => Ok(self.kinetics),
        }
    }

    pub fn applies_to(
        &self,
        electrode_material: &str,
        temperature_k: f64,
        activities: &[(String, f64)],
        surface_preparation: Option<&str>,
        hydrodynamics: HydrodynamicCondition,
    ) -> bool {
        self.reviewed
            && !self.id.trim().is_empty()
            && !self.reaction.trim().is_empty()
            && !self.source.trim().is_empty()
            && !self.uncertainty_note.trim().is_empty()
            && self
                .relative_uncertainty
                .is_none_or(|value| value.is_finite() && value >= 0.0)
            && self
                .parameter_envelope
                .is_none_or(|envelope| envelope.validates_nominal(self.kinetics))
            && self
                .directional_tafel_envelope
                .is_none_or(|envelope| envelope.validates_nominal(self.kinetics))
            && !(self.parameter_envelope.is_some() && self.directional_tafel_envelope.is_some())
            && self.electrode_material == electrode_material
            && self.kinetics.validate().is_ok()
            && self
                .scaling
                .as_ref()
                .is_none_or(|scaling| scaling.validate())
            && self.validity.accepts(
                temperature_k,
                activities,
                surface_preparation,
                hydrodynamics,
            )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterSelectionError {
    NoApplicableRecord {
        reaction: String,
        electrode_material: String,
    },
    AmbiguousRecords {
        record_ids: Vec<String>,
    },
}

/// Select one reviewed parameter domain without an order-dependent fallback.
/// Overlapping records are an ambiguity to curate, not permission to choose
/// whichever happened to be listed first.
pub fn select_exchange_current<'a>(
    records: &'a [ExchangeCurrentRecord],
    reaction: &str,
    electrode_material: &str,
    temperature_k: f64,
    activities: &[(String, f64)],
    surface_preparation: Option<&str>,
    hydrodynamics: HydrodynamicCondition,
) -> Result<&'a ExchangeCurrentRecord, ParameterSelectionError> {
    let matching: Vec<_> = records
        .iter()
        .filter(|record| {
            record.reaction == reaction
                && record.applies_to(
                    electrode_material,
                    temperature_k,
                    activities,
                    surface_preparation,
                    hydrodynamics,
                )
        })
        .collect();
    match matching.as_slice() {
        [record] => Ok(record),
        [] => Err(ParameterSelectionError::NoApplicableRecord {
            reaction: reaction.to_owned(),
            electrode_material: electrode_material.to_owned(),
        }),
        records => Err(ParameterSelectionError::AmbiguousRecords {
            record_ids: records.iter().map(|record| record.id.clone()).collect(),
        }),
    }
}

// ── ELEC-004: Butler-Volmer / Tafel kinetics ──────────────────────
