//! Author-reviewed semantic Pi-group dimension verifier, strict and
//! constrained-approximate Pareto translation, versioned communication profiles
//! (including non-symbolic, continuous, distributed, and observer-coupled),
//! staged interpretation records with multi-axis loss vectors, and the
//! Intercontextual Emission Interpretation Council conformance story.

/// Fundamental SI dimension exponents `[M, L, T, Theta]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimension {
    /// Mass exponent (kg).
    pub mass: i8,
    /// Length exponent (m).
    pub length: i8,
    /// Time exponent (s).
    pub time: i8,
    /// Thermodynamic temperature exponent (K).
    pub temperature: i8,
}

impl Dimension {
    /// Dimensionless quantity `(0, 0, 0, 0)`.
    pub const DIMENSIONLESS: Self = Self {
        mass: 0,
        length: 0,
        time: 0,
        temperature: 0,
    };
    /// Velocity `L T^-1`.
    pub const VELOCITY: Self = Self {
        mass: 0,
        length: 1,
        time: -1,
        temperature: 0,
    };
    /// Length `L`.
    pub const LENGTH: Self = Self {
        mass: 0,
        length: 1,
        time: 0,
        temperature: 0,
    };
    /// Time `T`.
    pub const TIME: Self = Self {
        mass: 0,
        length: 0,
        time: 1,
        temperature: 0,
    };
    /// Frequency `T^-1`.
    pub const FREQUENCY: Self = Self {
        mass: 0,
        length: 0,
        time: -1,
        temperature: 0,
    };
    /// Pressure `M L^-1 T^-2`.
    pub const PRESSURE: Self = Self {
        mass: 1,
        length: -1,
        time: -2,
        temperature: 0,
    };
    /// Density `M L^-3`.
    pub const DENSITY: Self = Self {
        mass: 1,
        length: -3,
        time: 0,
        temperature: 0,
    };
    /// Dynamic viscosity `M L^-1 T^-1`.
    pub const DYNAMIC_VISCOSITY: Self = Self {
        mass: 1,
        length: -1,
        time: -1,
        temperature: 0,
    };

    /// Raise a dimension to integer power `p` with checked `i8` bounds.
    pub const fn checked_pow(self, p: i8) -> Option<Self> {
        let Some(mass) = self.mass.checked_mul(p) else {
            return None;
        };
        let Some(length) = self.length.checked_mul(p) else {
            return None;
        };
        let Some(time) = self.time.checked_mul(p) else {
            return None;
        };
        let Some(temperature) = self.temperature.checked_mul(p) else {
            return None;
        };
        Some(Self {
            mass,
            length,
            time,
            temperature,
        })
    }

    /// Multiply two dimensions (add exponents) with checked `i8` bounds.
    pub const fn checked_mul(self, rhs: Self) -> Option<Self> {
        let Some(mass) = self.mass.checked_add(rhs.mass) else {
            return None;
        };
        let Some(length) = self.length.checked_add(rhs.length) else {
            return None;
        };
        let Some(time) = self.time.checked_add(rhs.time) else {
            return None;
        };
        let Some(temperature) = self.temperature.checked_add(rhs.temperature) else {
            return None;
        };
        Some(Self {
            mass,
            length,
            time,
            temperature,
        })
    }

    /// Raise a dimension to integer power `p` (saturating on `i8` overflow).
    pub const fn pow(self, p: i8) -> Self {
        Self {
            mass: self.mass.saturating_mul(p),
            length: self.length.saturating_mul(p),
            time: self.time.saturating_mul(p),
            temperature: self.temperature.saturating_mul(p),
        }
    }

    /// Multiply two dimensions (add exponents, saturating on `i8` overflow).
    pub const fn mul(self, rhs: Self) -> Self {
        Self {
            mass: self.mass.saturating_add(rhs.mass),
            length: self.length.saturating_add(rhs.length),
            time: self.time.saturating_add(rhs.time),
            temperature: self.temperature.saturating_add(rhs.temperature),
        }
    }
}

/// One named factor in a semantic Pi group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PiFactor {
    /// Physical symbol (e.g. `"rho"`, `"u"`, `"D"`, `"mu"`).
    pub symbol: String,
    /// Base SI dimension of the symbol.
    pub dimension: Dimension,
    /// Integer exponent applied to this factor.
    pub power: i8,
}

/// Machine verification result for a semantic Pi group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PiVerification {
    /// Group name (e.g. `"Re_D"`, `"Ma"`, `"L/D"`, `"He_periods"`).
    pub name: String,
    /// Net residual dimension vector (must equal `Dimension::DIMENSIONLESS`).
    pub net_dimension: Dimension,
    /// True iff `net_dimension == Dimension::DIMENSIONLESS` and factors are non-empty.
    pub dimensionless: bool,
    /// Explicit warning if fewer than 2 distinct variables appear or a duplicate symbol is present.
    pub omission_warnings: Vec<String>,
}

/// Machine-verify that an author-reviewed Pi group is strictly dimensionless
/// and check for trivial or duplicate variable definitions.
pub fn verify_pi_group(name: &str, factors: &[PiFactor]) -> PiVerification {
    let mut mass: i32 = 0;
    let mut length: i32 = 0;
    let mut time: i32 = 0;
    let mut temperature: i32 = 0;
    let mut overflowed = false;
    let mut seen = Vec::new();
    let mut warnings = Vec::new();
    if factors.is_empty() {
        warnings.push("empty_pi_group".to_owned());
    }
    for f in factors {
        let p = i32::from(f.power);
        let dm = i32::from(f.dimension.mass).checked_mul(p);
        let dl = i32::from(f.dimension.length).checked_mul(p);
        let dt = i32::from(f.dimension.time).checked_mul(p);
        let dk = i32::from(f.dimension.temperature).checked_mul(p);
        match (
            dm.and_then(|v| mass.checked_add(v)),
            dl.and_then(|v| length.checked_add(v)),
            dt.and_then(|v| time.checked_add(v)),
            dk.and_then(|v| temperature.checked_add(v)),
        ) {
            (Some(m), Some(l), Some(t), Some(k)) => {
                mass = m;
                length = l;
                time = t;
                temperature = k;
            }
            _ => overflowed = true,
        }
        if seen.contains(&f.symbol) {
            warnings.push(format!("duplicate_symbol:{}", f.symbol));
        } else {
            seen.push(f.symbol.clone());
        }
    }
    let net_fits_i8 = i8::try_from(mass).is_ok()
        && i8::try_from(length).is_ok()
        && i8::try_from(time).is_ok()
        && i8::try_from(temperature).is_ok();
    if overflowed || !net_fits_i8 {
        warnings.push("dimension_exponent_overflow".to_owned());
    }
    let net = Dimension {
        mass: mass.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8,
        length: length.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8,
        time: time.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8,
        temperature: temperature.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8,
    };
    if seen.len() == 1 && !factors.is_empty() {
        warnings.push("single_variable_trivial_group".to_owned());
    }
    PiVerification {
        name: name.to_owned(),
        net_dimension: net,
        dimensionless: !factors.is_empty()
            && !overflowed
            && mass == 0
            && length == 0
            && time == 0
            && temperature == 0,
        omission_warnings: warnings,
    }
}

/// Canonical library of author-reviewed dimensionless Pi groups used across
/// F.A.R.T. Lab blowdown and exterior flow models.
pub fn standard_pi_groups() -> Vec<PiVerification> {
    vec![
        verify_pi_group(
            "Re_D",
            &[
                PiFactor {
                    symbol: "rho".into(),
                    dimension: Dimension::DENSITY,
                    power: 1,
                },
                PiFactor {
                    symbol: "u".into(),
                    dimension: Dimension::VELOCITY,
                    power: 1,
                },
                PiFactor {
                    symbol: "D".into(),
                    dimension: Dimension::LENGTH,
                    power: 1,
                },
                PiFactor {
                    symbol: "mu".into(),
                    dimension: Dimension::DYNAMIC_VISCOSITY,
                    power: -1,
                },
            ],
        ),
        verify_pi_group(
            "Ma",
            &[
                PiFactor {
                    symbol: "u".into(),
                    dimension: Dimension::VELOCITY,
                    power: 1,
                },
                PiFactor {
                    symbol: "a".into(),
                    dimension: Dimension::VELOCITY,
                    power: -1,
                },
            ],
        ),
        verify_pi_group(
            "L/D",
            &[
                PiFactor {
                    symbol: "L".into(),
                    dimension: Dimension::LENGTH,
                    power: 1,
                },
                PiFactor {
                    symbol: "D".into(),
                    dimension: Dimension::LENGTH,
                    power: -1,
                },
            ],
        ),
        verify_pi_group(
            "Pi_pressure",
            &[
                PiFactor {
                    symbol: "Pb".into(),
                    dimension: Dimension::PRESSURE,
                    power: 1,
                },
                PiFactor {
                    symbol: "P0".into(),
                    dimension: Dimension::PRESSURE,
                    power: -1,
                },
            ],
        ),
        verify_pi_group(
            "Helmholtz_periods",
            &[
                PiFactor {
                    symbol: "t_e".into(),
                    dimension: Dimension::TIME,
                    power: 1,
                },
                PiFactor {
                    symbol: "f_H".into(),
                    dimension: Dimension::FREQUENCY,
                    power: 1,
                },
            ],
        ),
    ]
}

/// Versioned communication profile — human symbolic language is one optional
/// profile, never the universal reference class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommunicationProfile {
    /// Human natural/symbolic language (optional profile).
    HumanSymbolic,
    /// Continuous pressure-wave modulation channel (non-symbolic).
    ContinuousPressureWave,
    /// Distributed chemical concentration plume (non-compositional).
    DistributedChemicalField,
    /// Observer-coupled state perturbation (stateful, measurement-coupled).
    ObserverCoupledState,
}

impl CommunicationProfile {
    /// Stable profile identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::HumanSymbolic => "comm.human-symbolic/v1",
            Self::ContinuousPressureWave => "comm.continuous-pressure-wave/v1",
            Self::DistributedChemicalField => "comm.distributed-chemical-field/v1",
            Self::ObserverCoupledState => "comm.observer-coupled-state/v1",
        }
    }

    /// True if the channel is symbolic/compositional.
    pub const fn is_symbolic(self) -> bool {
        matches!(self, Self::HumanSymbolic)
    }
}

/// Four-axis interpretation loss vector in `[0.0, 1.0]^4` (lower is better).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiAxisLoss {
    /// Physical / numerical fidelity loss.
    pub physical_loss: f64,
    /// Semantic / pragmatic meaning loss.
    pub semantic_loss: f64,
    /// Channel bandwidth / modality projection loss.
    pub channel_loss: f64,
    /// Reversibility / round-trip reconstruction loss.
    pub reversibility_loss: f64,
}

impl MultiAxisLoss {
    /// Returns true iff every loss axis is finite and within `[0.0, 1.0]`.
    pub fn is_valid(self) -> bool {
        [
            self.physical_loss,
            self.semantic_loss,
            self.channel_loss,
            self.reversibility_loss,
        ]
        .into_iter()
        .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
    }

    /// Returns true if `self` Pareto-dominates `other` (<= on all axes, < on at least one).
    pub fn dominates(self, other: Self) -> bool {
        if !self.is_valid() || !other.is_valid() {
            return false;
        }
        let le_all = self.physical_loss <= other.physical_loss
            && self.semantic_loss <= other.semantic_loss
            && self.channel_loss <= other.channel_loss
            && self.reversibility_loss <= other.reversibility_loss;
        let lt_any = self.physical_loss < other.physical_loss
            || self.semantic_loss < other.semantic_loss
            || self.channel_loss < other.channel_loss
            || self.reversibility_loss < other.reversibility_loss;
        le_all && lt_any
    }
}

/// Translation candidate evaluated by strict or constrained-approximate Pareto selection.
#[derive(Debug, Clone, PartialEq)]
pub struct TranslationCandidate {
    /// Candidate identifier.
    pub candidate_id: String,
    /// Source communication profile.
    pub source_profile: CommunicationProfile,
    /// Target communication profile.
    pub target_profile: CommunicationProfile,
    /// Shared observable required for translation (`None` forces refusal).
    pub shared_observable: Option<String>,
    /// Multi-axis loss vector.
    pub loss: MultiAxisLoss,
    /// Explicit loss / ambiguity disclosure.
    pub ambiguity_note: String,
}

/// Result of Pareto filtering or strict translation.
#[derive(Debug, Clone, PartialEq)]
pub struct StagedInterpretationRecord {
    /// Mode used (`"strict"`, `"constrained_approximate_pareto"`, or `"council_conformance"`).
    pub mode: String,
    /// Outcome status (`"translated"`, `"pareto_frontier"`, or `"refused_no_shared_observable"`).
    pub status: String,
    /// Non-dominated Pareto frontier candidates (empty when refused).
    pub frontier: Vec<TranslationCandidate>,
    /// Explicit refusal reason if no shared observable exists.
    pub refusal_reason: Option<String>,
}

/// Filter candidates under strict (zero physical/reversibility loss) or
/// constrained-approximate Pareto dominance, explicitly refusing when no
/// shared observable exists.
pub fn evaluate_translation(
    strict: bool,
    candidates: &[TranslationCandidate],
) -> StagedInterpretationRecord {
    let valid: Vec<TranslationCandidate> = candidates
        .iter()
        .filter(|c| c.shared_observable.is_some() && c.loss.is_valid())
        .cloned()
        .collect();
    if valid.is_empty() {
        return StagedInterpretationRecord {
            mode: if strict {
                "strict"
            } else {
                "constrained_approximate_pareto"
            }
            .to_owned(),
            status: "refused_no_shared_observable".to_owned(),
            frontier: Vec::new(),
            refusal_reason: Some("no_shared_observable_between_communication_profiles".to_owned()),
        };
    }
    if strict {
        let exact: Vec<TranslationCandidate> = valid
            .into_iter()
            .filter(|c| c.loss.physical_loss == 0.0 && c.loss.reversibility_loss == 0.0)
            .collect();
        if exact.is_empty() {
            return StagedInterpretationRecord {
                mode: "strict".to_owned(),
                status: "refused_strict_loss_exceeded".to_owned(),
                frontier: Vec::new(),
                refusal_reason: Some("no_zero_loss_strict_translation_candidate".to_owned()),
            };
        }
        return StagedInterpretationRecord {
            mode: "strict".to_owned(),
            status: "translated".to_owned(),
            frontier: exact,
            refusal_reason: None,
        };
    }

    // Compute exact non-dominated Pareto frontier over the 4-axis loss space.
    let mut frontier = Vec::new();
    for (i, c) in valid.iter().enumerate() {
        let dominated = valid
            .iter()
            .enumerate()
            .any(|(j, other)| i != j && other.loss.dominates(c.loss));
        if !dominated {
            frontier.push(c.clone());
        }
    }
    StagedInterpretationRecord {
        mode: "constrained_approximate_pareto".to_owned(),
        status: "pareto_frontier".to_owned(),
        frontier,
        refusal_reason: None,
    }
}

/// Execute the **Intercontextual Emission Interpretation Council** conformance
/// story: translating one Reference Pfft discharge across four non-isomorphic
/// communication profiles (human symbolic, continuous pressure wave,
/// distributed chemical field, and observer-coupled state) without collapsing
/// them into a false universal meaning graph.
pub fn run_interpretation_council_conformance() -> StagedInterpretationRecord {
    let candidates = vec![
        TranslationCandidate {
            candidate_id: "council.pressure-to-symbolic".to_owned(),
            source_profile: CommunicationProfile::ContinuousPressureWave,
            target_profile: CommunicationProfile::HumanSymbolic,
            shared_observable: Some("emitted_mass_and_peak_overpressure_si".to_owned()),
            loss: MultiAxisLoss {
                physical_loss: 0.02,
                semantic_loss: 0.15,
                channel_loss: 0.25,
                reversibility_loss: 0.40,
            },
            ambiguity_note: "symbolic text preserves SI ledger scalars but loses continuous waveform phase".to_owned(),
        },
        TranslationCandidate {
            candidate_id: "council.pressure-to-chemical".to_owned(),
            source_profile: CommunicationProfile::ContinuousPressureWave,
            target_profile: CommunicationProfile::DistributedChemicalField,
            shared_observable: Some("total_emitted_moles_conservation".to_owned()),
            loss: MultiAxisLoss {
                physical_loss: 0.12,
                semantic_loss: 0.08,
                channel_loss: 0.18,
                reversibility_loss: 0.65,
            },
            ambiguity_note: "non-compositional diffusion preserves total moles while smearing arrival time".to_owned(),
        },
        TranslationCandidate {
            candidate_id: "council.dominated-lossy-summary".to_owned(),
            source_profile: CommunicationProfile::ContinuousPressureWave,
            target_profile: CommunicationProfile::HumanSymbolic,
            shared_observable: Some("emitted_mass_and_peak_overpressure_si".to_owned()),
            loss: MultiAxisLoss {
                physical_loss: 0.50,
                semantic_loss: 0.60,
                channel_loss: 0.70,
                reversibility_loss: 0.90,
            },
            ambiguity_note: "dominated candidate pruned by Pareto filter".to_owned(),
        },
        TranslationCandidate {
            candidate_id: "council.observer-coupled-unmapped".to_owned(),
            source_profile: CommunicationProfile::ObserverCoupledState,
            target_profile: CommunicationProfile::HumanSymbolic,
            shared_observable: None,
            loss: MultiAxisLoss {
                physical_loss: 1.0,
                semantic_loss: 1.0,
                channel_loss: 1.0,
                reversibility_loss: 1.0,
            },
            ambiguity_note: "refused: observer-coupled measurement perturbs target with no invariant shared observable".to_owned(),
        },
    ];
    let mut rec = evaluate_translation(false, &candidates);
    rec.mode = "council_conformance".to_owned();
    rec
}
