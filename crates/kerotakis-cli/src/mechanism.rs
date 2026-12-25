//! `kero mechanism` subcommands (inspect, rates, simulate).

use super::*;

pub(crate) fn mechanism_command(args: &[String]) -> ! {
    match args.first().map(String::as_str) {
        Some("inspect") => inspect_mechanism(&args[1..]),
        Some("rates") => mechanism_rates(&args[1..]),
        Some("simulate") => simulate_mechanism(&args[1..]),
        _ => mechanism_usage(),
    }
}

pub(crate) fn mechanism_usage() -> ! {
    eprintln!(
        "usage:\n\
         \x20 kero mechanism inspect FILE.yaml [--json]\n\
         \x20 kero mechanism rates FILE.yaml --volume-l L --temperature-k K \\\n\
         \x20      --feed SPECIES=MOLES [--feed ...] [--json]\n\
         \x20 kero mechanism simulate FILE.yaml --seconds S --volume-l L \\\n\
         \x20      --temperature-k K --feed SPECIES=MOLES [--feed ...] [--samples N] [--json]"
    );
    std::process::exit(2);
}

pub(crate) fn inspect_mechanism(args: &[String]) -> ! {
    let Some(path) = args.first() else {
        mechanism_usage();
    };
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| {
        eprintln!("kero mechanism: cannot read {path}: {error}");
        std::process::exit(1);
    });
    let mechanism =
        kerotakis_core::kinetics::mechanism::parse_yaml(&text).unwrap_or_else(|error| {
            eprintln!("kero mechanism: {path}: {error}");
            std::process::exit(1);
        });
    // Compilation is part of inspection: a file that parses but cannot lower
    // into the runtime evaluator is not a usable mechanism.
    let arena = kerotakis_core::kinetics::mechanism::MechanismArena::default();
    let network = mechanism.compile_in(&arena);
    debug_assert_eq!(network.reactions.len(), mechanism.summary().reactions);
    let summary = mechanism.summary();
    if args.iter().any(|arg| arg == "--json") {
        println!(
            "{}",
            serde_json::to_string(&summary).expect("mechanism summary is serializable")
        );
    } else {
        println!(
            "{}: {} species, {} reactions; elements {}",
            summary.name,
            summary.species,
            summary.reactions,
            summary.elements.join(", ")
        );
        for reaction in summary.reaction_details {
            println!(
                "  {}  {}  [{}{}] order {:.3}; A={:.6e}, b={:.6}, Ea={:.6} J/mol{}{}",
                reaction.id,
                reaction.equation,
                reaction.rate_model,
                if reaction.reversible {
                    ", reversible"
                } else {
                    ""
                },
                reaction.total_order,
                reaction.pre_exponential,
                reaction.temperature_exponent,
                reaction.activation_energy_j_per_mol,
                reaction
                    .low_pressure_pre_exponential
                    .map_or_else(String::new, |value| format!(", A0={value:.6e}")),
                if reaction.pressure_points_pa.is_empty() {
                    String::new()
                } else {
                    format!(", pressure grid={:?} Pa", reaction.pressure_points_pa)
                }
            );
        }
    }
    std::process::exit(0);
}

#[derive(Debug)]
pub(crate) struct MechanismRatesArgs {
    path: String,
    volume_litres: f64,
    temperature_k: f64,
    feeds: Vec<(String, f64)>,
    json: bool,
}

#[derive(serde::Serialize)]
pub(crate) struct MechanismRatesOutput<'a> {
    mechanism: &'a str,
    volume_litres: f64,
    temperature_k: f64,
    pressure_pa: f64,
    reaction_rates: Vec<MechanismReactionRates<'a>>,
    species_rates: Vec<MechanismSpeciesRate<'a>>,
    rate_determining_step: Option<RateDeterminingStep<'a>>,
    rate_determining_criterion: &'static str,
}

#[derive(serde::Serialize)]
pub(crate) struct MechanismReactionRates<'a> {
    reaction: &'a str,
    equation: &'a str,
    forward_moles_per_litre_second: f64,
    reverse_moles_per_litre_second: f64,
    net_moles_per_litre_second: f64,
}

#[derive(serde::Serialize)]
pub(crate) struct MechanismSpeciesRate<'a> {
    species: &'a str,
    net_production_moles_per_litre_second: f64,
}

#[derive(serde::Serialize)]
pub(crate) struct RateDeterminingStep<'a> {
    reaction: &'a str,
    equation: &'a str,
    absolute_net_moles_per_litre_second: f64,
}

#[derive(Debug)]
pub(crate) struct MechanismSimulationArgs {
    path: String,
    seconds: f64,
    volume_litres: f64,
    temperature_k: f64,
    feeds: Vec<(String, f64)>,
    sample_intervals: usize,
    json: bool,
}

#[derive(serde::Serialize)]
pub(crate) struct MechanismSimulationOutput<'a> {
    mechanism: &'a str,
    duration_seconds: f64,
    volume_litres: f64,
    temperature_k: f64,
    initial_pressure_pa: f64,
    final_pressure_pa: f64,
    initial_moles: Vec<MechanismSpeciesAmount<'a>>,
    final_moles: Vec<MechanismSpeciesAmount<'a>>,
    sample_intervals: usize,
    samples: Vec<MechanismTrajectoryPoint<'a>>,
    extents: Vec<MechanismReactionExtent<'a>>,
    statistics: MechanismSimulationStatistics,
}

#[derive(serde::Serialize)]
pub(crate) struct MechanismSpeciesAmount<'a> {
    species: &'a str,
    moles: f64,
}

#[derive(serde::Serialize)]
pub(crate) struct MechanismTrajectoryPoint<'a> {
    elapsed_seconds: f64,
    pressure_pa: f64,
    moles: Vec<MechanismSpeciesAmount<'a>>,
}

#[derive(serde::Serialize)]
pub(crate) struct MechanismReactionExtent<'a> {
    reaction: &'a str,
    equation: &'a str,
    moles: f64,
}

#[derive(Default, serde::Serialize)]
pub(crate) struct MechanismSimulationStatistics {
    accepted_steps: usize,
    rejected_steps: usize,
    nonlinear_iterations: usize,
    nonlinear_failures: usize,
    depletion_events: usize,
    constrained_commits: usize,
}

impl MechanismSimulationStatistics {
    fn include(&mut self, statistics: kerotakis_core::kinetics::IntegrationStatistics) {
        self.accepted_steps += statistics.accepted_steps;
        self.rejected_steps += statistics.rejected_steps;
        self.nonlinear_iterations += statistics.nonlinear_iterations;
        self.nonlinear_failures += statistics.nonlinear_failures;
        self.depletion_events += statistics.depletion_events;
        self.constrained_commits += statistics.constrained_commits;
    }
}

pub(crate) fn simulation_value(
    args: &[String],
    index: &mut usize,
    flag: &str,
) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("{flag} requires a value"))
}

pub(crate) fn simulation_number(text: &str, flag: &str, allow_zero: bool) -> Result<f64, String> {
    let value = text
        .parse::<f64>()
        .map_err(|_| format!("{flag} requires a number, got '{text}'"))?;
    if !value.is_finite() || value < 0.0 || (!allow_zero && value == 0.0) {
        let range = if allow_zero {
            "non-negative"
        } else {
            "positive"
        };
        return Err(format!("{flag} must be finite and {range}, got {value}"));
    }
    Ok(value)
}

pub(crate) fn parse_mechanism_rates_args(args: &[String]) -> Result<MechanismRatesArgs, String> {
    let path = args
        .first()
        .filter(|value| !value.starts_with('-'))
        .cloned()
        .ok_or_else(|| "rates requires a mechanism file".to_string())?;
    let mut volume_litres = None;
    let mut temperature_k = None;
    let mut feeds = Vec::new();
    let mut json = false;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--volume-l" => {
                let text = simulation_value(args, &mut index, "--volume-l")?;
                volume_litres = Some(simulation_number(&text, "--volume-l", false)?);
            }
            "--temperature-k" => {
                let text = simulation_value(args, &mut index, "--temperature-k")?;
                temperature_k = Some(simulation_number(&text, "--temperature-k", false)?);
            }
            "--feed" => {
                let text = simulation_value(args, &mut index, "--feed")?;
                let (species, amount) = text
                    .split_once('=')
                    .ok_or_else(|| format!("--feed expects SPECIES=MOLES, got '{text}'"))?;
                if species.is_empty() {
                    return Err("--feed species cannot be empty".to_string());
                }
                feeds.push((
                    species.to_string(),
                    simulation_number(amount, "--feed amount", false)?,
                ));
            }
            "--json" => json = true,
            option => return Err(format!("unknown rates option '{option}'")),
        }
        index += 1;
    }
    if feeds.is_empty() {
        return Err("rates requires at least one --feed SPECIES=MOLES".to_string());
    }
    Ok(MechanismRatesArgs {
        path,
        volume_litres: volume_litres.ok_or_else(|| "rates requires --volume-l".to_string())?,
        temperature_k: temperature_k.ok_or_else(|| "rates requires --temperature-k".to_string())?,
        feeds,
        json,
    })
}

pub(crate) fn validate_mechanism_feeds(
    mechanism: &kerotakis_core::kinetics::mechanism::ParsedMechanism,
    feeds: &[(String, f64)],
    command: &str,
) {
    for (species, _) in feeds {
        if !mechanism
            .species_names()
            .any(|candidate| candidate == species)
        {
            eprintln!(
                "kero mechanism {command}: feed species '{species}' is not declared by the mechanism"
            );
            std::process::exit(2);
        }
    }
}

pub(crate) fn mechanism_vessel(
    volume_litres: f64,
    temperature_k: f64,
    feeds: &[(String, f64)],
) -> Vessel {
    let mut vessel = Vessel::new(VesselId(0), "mechanism reactor");
    vessel.temperature = Kelvin(temperature_k);
    vessel.headspace = Headspace::Sealed {
        volume: Liters(volume_litres),
    };
    for (species, moles) in feeds {
        vessel.deposit(SpeciesId::new(species), Moles(*moles), Phase::Gas);
    }
    vessel.refresh_pressure();
    vessel
}

pub(crate) fn mechanism_rates(args: &[String]) -> ! {
    const RDS_CRITERION: &str =
        "smallest non-zero absolute net progress rate among currently active reactions";
    let args = parse_mechanism_rates_args(args).unwrap_or_else(|error| {
        eprintln!("kero mechanism rates: {error}");
        mechanism_usage();
    });
    let text = std::fs::read_to_string(&args.path).unwrap_or_else(|error| {
        eprintln!("kero mechanism: cannot read {}: {error}", args.path);
        std::process::exit(1);
    });
    let mechanism =
        kerotakis_core::kinetics::mechanism::parse_yaml(&text).unwrap_or_else(|error| {
            eprintln!("kero mechanism: {}: {error}", args.path);
            std::process::exit(1);
        });
    validate_mechanism_feeds(&mechanism, &args.feeds, "rates");
    let arena = kerotakis_core::kinetics::mechanism::MechanismArena::default();
    let network = mechanism.compile_in(&arena);
    let vessel = mechanism_vessel(args.volume_litres, args.temperature_k, &args.feeds);

    let mut species_rates = mechanism
        .species_names()
        .map(|species| (species, 0.0))
        .collect::<Vec<_>>();
    let reaction_rates = network
        .reactions
        .iter()
        .map(|reaction| {
            let rates = reaction.rates_now(&vessel);
            for term in reaction.stoichiometry {
                let (_, rate) = species_rates
                    .iter_mut()
                    .find(|(species, _)| *species == term.species)
                    .expect("compiled reaction species is declared by its mechanism");
                *rate += term.coefficient * rates.net;
            }
            MechanismReactionRates {
                reaction: reaction.id,
                equation: reaction.equation,
                forward_moles_per_litre_second: rates.forward,
                reverse_moles_per_litre_second: rates.reverse,
                net_moles_per_litre_second: rates.net,
            }
        })
        .collect::<Vec<_>>();
    let rate_determining_step = reaction_rates
        .iter()
        .filter(|rates| {
            rates.net_moles_per_litre_second.abs()
                > 1e-12
                    * (rates.forward_moles_per_litre_second + rates.reverse_moles_per_litre_second)
                        .max(f64::MIN_POSITIVE)
        })
        .min_by(|left, right| {
            left.net_moles_per_litre_second
                .abs()
                .total_cmp(&right.net_moles_per_litre_second.abs())
        })
        .map(|rates| RateDeterminingStep {
            reaction: rates.reaction,
            equation: rates.equation,
            absolute_net_moles_per_litre_second: rates.net_moles_per_litre_second.abs(),
        });
    let output = MechanismRatesOutput {
        mechanism: network.id,
        volume_litres: args.volume_litres,
        temperature_k: args.temperature_k,
        pressure_pa: vessel.pressure.0,
        reaction_rates,
        species_rates: species_rates
            .into_iter()
            .map(|(species, rate)| MechanismSpeciesRate {
                species,
                net_production_moles_per_litre_second: rate,
            })
            .collect(),
        rate_determining_step,
        rate_determining_criterion: RDS_CRITERION,
    };
    if args.json {
        println!(
            "{}",
            serde_json::to_string(&output).expect("mechanism rates are serializable")
        );
    } else {
        println!(
            "{}: instantaneous rates at {:.3} K, {:.6e} Pa",
            output.mechanism, output.temperature_k, output.pressure_pa
        );
        for rates in &output.reaction_rates {
            println!(
                "  {}: forward {:.9e}, reverse {:.9e}, net {:+.9e} mol/(L s)",
                rates.reaction,
                rates.forward_moles_per_litre_second,
                rates.reverse_moles_per_litre_second,
                rates.net_moles_per_litre_second
            );
        }
        for rate in &output.species_rates {
            println!(
                "  {}: net production {:+.9e} mol/(L s)",
                rate.species, rate.net_production_moles_per_litre_second
            );
        }
        if let Some(step) = output.rate_determining_step {
            println!(
                "  instantaneous rate-determining candidate: {} ({:.9e} mol/(L s)); {}",
                step.reaction, step.absolute_net_moles_per_litre_second, RDS_CRITERION
            );
        } else {
            println!("  no active net reaction; no rate-determining candidate");
        }
    }
    std::process::exit(0);
}

pub(crate) fn parse_mechanism_simulation_args(
    args: &[String],
) -> Result<MechanismSimulationArgs, String> {
    const MAX_SAMPLE_INTERVALS: usize = 100_000;
    let path = args
        .first()
        .filter(|value| !value.starts_with('-'))
        .cloned()
        .ok_or_else(|| "simulate requires a mechanism file".to_string())?;
    let mut seconds = None;
    let mut volume_litres = None;
    let mut temperature_k = None;
    let mut feeds = Vec::new();
    let mut sample_intervals = 1;
    let mut json = false;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--seconds" => {
                let text = simulation_value(args, &mut index, "--seconds")?;
                seconds = Some(simulation_number(&text, "--seconds", true)?);
            }
            "--volume-l" => {
                let text = simulation_value(args, &mut index, "--volume-l")?;
                volume_litres = Some(simulation_number(&text, "--volume-l", false)?);
            }
            "--temperature-k" => {
                let text = simulation_value(args, &mut index, "--temperature-k")?;
                temperature_k = Some(simulation_number(&text, "--temperature-k", false)?);
            }
            "--feed" => {
                let text = simulation_value(args, &mut index, "--feed")?;
                let (species, amount) = text
                    .split_once('=')
                    .ok_or_else(|| format!("--feed expects SPECIES=MOLES, got '{text}'"))?;
                if species.is_empty() {
                    return Err("--feed species cannot be empty".to_string());
                }
                feeds.push((
                    species.to_string(),
                    simulation_number(amount, "--feed amount", false)?,
                ));
            }
            "--samples" => {
                let text = simulation_value(args, &mut index, "--samples")?;
                sample_intervals = text
                    .parse::<usize>()
                    .map_err(|_| format!("--samples requires a positive integer, got '{text}'"))?;
                if sample_intervals == 0 {
                    return Err("--samples must be positive".to_string());
                }
                if sample_intervals > MAX_SAMPLE_INTERVALS {
                    return Err(format!(
                        "--samples cannot exceed {MAX_SAMPLE_INTERVALS} intervals"
                    ));
                }
            }
            "--json" => json = true,
            option => return Err(format!("unknown simulate option '{option}'")),
        }
        index += 1;
    }
    if feeds.is_empty() {
        return Err("simulate requires at least one --feed SPECIES=MOLES".to_string());
    }
    Ok(MechanismSimulationArgs {
        path,
        seconds: seconds.ok_or_else(|| "simulate requires --seconds".to_string())?,
        volume_litres: volume_litres.ok_or_else(|| "simulate requires --volume-l".to_string())?,
        temperature_k: temperature_k
            .ok_or_else(|| "simulate requires --temperature-k".to_string())?,
        feeds,
        sample_intervals,
        json,
    })
}

pub(crate) fn mechanism_amounts<'a>(
    mechanism: &'a kerotakis_core::kinetics::mechanism::ParsedMechanism,
    vessel: &Vessel,
) -> Vec<MechanismSpeciesAmount<'a>> {
    mechanism
        .species_names()
        .map(|species| MechanismSpeciesAmount {
            species,
            moles: vessel.moles_of(&SpeciesId::new(species)).0,
        })
        .collect()
}

pub(crate) fn simulate_mechanism(args: &[String]) -> ! {
    let args = parse_mechanism_simulation_args(args).unwrap_or_else(|error| {
        eprintln!("kero mechanism simulate: {error}");
        mechanism_usage();
    });
    let text = std::fs::read_to_string(&args.path).unwrap_or_else(|error| {
        eprintln!("kero mechanism: cannot read {}: {error}", args.path);
        std::process::exit(1);
    });
    let mechanism =
        kerotakis_core::kinetics::mechanism::parse_yaml(&text).unwrap_or_else(|error| {
            eprintln!("kero mechanism: {}: {error}", args.path);
            std::process::exit(1);
        });
    validate_mechanism_feeds(&mechanism, &args.feeds, "simulate");

    let arena = kerotakis_core::kinetics::mechanism::MechanismArena::default();
    let network = mechanism.compile_in(&arena);
    let mut vessel = mechanism_vessel(args.volume_litres, args.temperature_k, &args.feeds);
    let initial_pressure_pa = vessel.pressure.0;
    let initial_moles = mechanism_amounts(&mechanism, &vessel);
    let mut samples = vec![MechanismTrajectoryPoint {
        elapsed_seconds: 0.0,
        pressure_pa: initial_pressure_pa,
        moles: mechanism_amounts(&mechanism, &vessel),
    }];
    let mut total_extents = vec![0.0; network.reactions.len()];
    let mut statistics = MechanismSimulationStatistics::default();
    let interval_seconds = args.seconds / args.sample_intervals as f64;
    for sample in 1..=args.sample_intervals {
        let report = kerotakis_core::kinetics::advance_network_with_options(
            &mut vessel,
            interval_seconds,
            &network,
            kerotakis_core::kinetics::IntegrationOptions::default(),
        )
        .unwrap_or_else(|error| {
            eprintln!("kero mechanism simulate: {error}");
            std::process::exit(1);
        });
        for (reaction, extent) in &report.extents {
            let index = network
                .reactions
                .iter()
                .position(|candidate| candidate.id == reaction.id)
                .expect("integration reports a reaction from its input network");
            total_extents[index] += extent.0;
        }
        statistics.include(report.statistics);
        samples.push(MechanismTrajectoryPoint {
            elapsed_seconds: args.seconds * sample as f64 / args.sample_intervals as f64,
            pressure_pa: vessel.pressure.0,
            moles: mechanism_amounts(&mechanism, &vessel),
        });
    }
    let final_moles = mechanism_amounts(&mechanism, &vessel);
    let extents = network
        .reactions
        .iter()
        .zip(total_extents)
        .filter(|(_, extent)| extent.abs() > 0.0)
        .map(|(reaction, extent)| MechanismReactionExtent {
            reaction: reaction.id,
            equation: reaction.equation,
            moles: extent,
        })
        .collect();
    let output = MechanismSimulationOutput {
        mechanism: network.id,
        duration_seconds: args.seconds,
        volume_litres: args.volume_litres,
        temperature_k: args.temperature_k,
        initial_pressure_pa,
        final_pressure_pa: vessel.pressure.0,
        initial_moles,
        final_moles,
        sample_intervals: args.sample_intervals,
        samples,
        extents,
        statistics,
    };
    if args.json {
        println!(
            "{}",
            serde_json::to_string(&output).expect("mechanism simulation is serializable")
        );
    } else {
        println!(
            "{}: simulated {:.6} s at {:.3} K in {:.6} L; pressure {:.6e} -> {:.6e} Pa",
            output.mechanism,
            output.duration_seconds,
            output.temperature_k,
            output.volume_litres,
            output.initial_pressure_pa,
            output.final_pressure_pa
        );
        for amount in &output.final_moles {
            println!("  {}: {:.9e} mol", amount.species, amount.moles);
        }
        for sample in &output.samples {
            println!(
                "  t={:.9e} s: pressure {:.9e} Pa",
                sample.elapsed_seconds, sample.pressure_pa
            );
        }
        for extent in &output.extents {
            println!("  {}: extent {:.9e} mol", extent.reaction, extent.moles);
        }
        println!(
            "  solver: {} accepted, {} rejected, {} nonlinear iterations",
            output.statistics.accepted_steps,
            output.statistics.rejected_steps,
            output.statistics.nonlinear_iterations
        );
    }
    std::process::exit(0);
}
