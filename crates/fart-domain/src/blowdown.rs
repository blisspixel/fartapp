//! Validated coupled-blowdown configuration, accuracy options, and stopping
//! contracts for explicit SI continuum discharge models.

use std::fmt;

use crate::restriction::{AreaLaw, DischargeCoefficient, FlowError, Pressure};
use crate::{Closure, ModelError, ReservoirState};

/// Maximum retained mass steps in one bounded coupled-blowdown history.
pub const MAX_BLOWDOWN_STEPS: usize = 4096;

/// Maximum integrand evaluations allowed in one bounded adaptive refinement.
pub const MAX_ACCURACY_EVALUATIONS: usize = 1_000_000;

/// Stopping condition of a coupled blowdown run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StopReason {
    /// Initial restriction flow is zero (closed area or equal pressures).
    NoFlow,
    /// Reservoir pressure equalized with back pressure within tolerance.
    Equalized,
    /// Step budget was reached before pressure equalization.
    MaxSteps,
    /// Time budget was reached before pressure equalization.
    MaxTime,
    /// Next withdrawal produced no representable floating-point progress.
    NoProgress,
    /// Zero-rest-area compliant opening reached the numerical pressure gap.
    PressureTolerance,
}

impl StopReason {
    /// Stable wire-level string spelling shared with the Go oracle.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoFlow => "no-flow",
            Self::Equalized => "equalized",
            Self::MaxSteps => "max-steps",
            Self::MaxTime => "max-time",
            Self::NoProgress => "no-progress",
            Self::PressureTolerance => "pressure-tolerance",
        }
    }
}

/// Refusal from coupled-blowdown domain validation or adaptive integration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlowdownError {
    /// Reservoir validation or transfer error.
    Reservoir(ModelError),
    /// Restriction flow validation or evaluation error.
    Restriction(FlowError),
    /// Step fraction, step budget, or time budget is outside the valid domain.
    InvalidStepPolicy,
    /// Accuracy tolerance or evaluation budget is outside the valid domain.
    InvalidAccuracyOptions,
    /// Accurate integration does not support zero-rest-area asymptotic cases.
    UnsupportedAccuracyConfig,
    /// Adaptive quadrature exhausted its evaluation budget.
    AccuracyBudgetExhausted,
    /// Numerical tolerances or representability could not be established.
    AccuracyNotAchieved,
    /// Discrete stepper could not make a finite representable step.
    NoRepresentableStep,
}

impl BlowdownError {
    /// Stable machine-readable reason code.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Reservoir(err) => err.reason(),
            Self::Restriction(err) => err.reason(),
            Self::InvalidStepPolicy => "invalid_step_policy",
            Self::InvalidAccuracyOptions => "invalid_accuracy_options",
            Self::UnsupportedAccuracyConfig => "unsupported_accuracy_configuration",
            Self::AccuracyBudgetExhausted => "accuracy_budget_exhausted",
            Self::AccuracyNotAchieved => "accuracy_not_achieved",
            Self::NoRepresentableStep => "numerical_domain_error",
        }
    }
}

impl fmt::Display for BlowdownError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.reason())
    }
}

impl std::error::Error for BlowdownError {}

impl From<ModelError> for BlowdownError {
    fn from(value: ModelError) -> Self {
        Self::Reservoir(value)
    }
}

impl From<FlowError> for BlowdownError {
    fn from(value: FlowError) -> Self {
        Self::Restriction(value)
    }
}

/// Validated coupled rigid-reservoir + converging-restriction configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct BlowdownConfig {
    reservoir: ReservoirState,
    closure: Closure,
    back_pressure: Pressure,
    area_law: AreaLaw,
    discharge_coefficient: DischargeCoefficient,
    max_withdrawal_fraction_per_step: f64,
    max_steps: usize,
    max_time_s: f64,
}

impl BlowdownConfig {
    /// Validate every step policy and coupled boundary requirement.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        reservoir: ReservoirState,
        closure: Closure,
        back_pressure: Pressure,
        area_law: AreaLaw,
        discharge_coefficient: DischargeCoefficient,
        max_withdrawal_fraction_per_step: f64,
        max_steps: usize,
        max_time_s: f64,
    ) -> Result<Self, BlowdownError> {
        if !max_withdrawal_fraction_per_step.is_finite()
            || max_withdrawal_fraction_per_step <= 0.0
            || max_withdrawal_fraction_per_step >= 1.0
        {
            return Err(BlowdownError::InvalidStepPolicy);
        }
        if max_steps == 0 || max_steps > MAX_BLOWDOWN_STEPS {
            return Err(BlowdownError::InvalidStepPolicy);
        }
        if !max_time_s.is_finite() || max_time_s < 0.0 {
            return Err(BlowdownError::InvalidStepPolicy);
        }
        Ok(Self {
            reservoir,
            closure,
            back_pressure,
            area_law,
            discharge_coefficient,
            max_withdrawal_fraction_per_step,
            max_steps,
            max_time_s,
        })
    }

    /// Initial reservoir state.
    pub fn reservoir(&self) -> &ReservoirState {
        &self.reservoir
    }

    /// Reservoir thermodynamic closure.
    pub const fn closure(&self) -> Closure {
        self.closure
    }

    /// Constant external back pressure.
    pub const fn back_pressure(&self) -> Pressure {
        self.back_pressure
    }

    /// Prescribed or linearly compliant area law.
    pub const fn area_law(&self) -> AreaLaw {
        self.area_law
    }

    /// Restriction discharge coefficient.
    pub const fn discharge_coefficient(&self) -> DischargeCoefficient {
        self.discharge_coefficient
    }

    /// Maximum retained mass-step withdrawal fraction.
    pub const fn max_withdrawal_fraction_per_step(&self) -> f64 {
        self.max_withdrawal_fraction_per_step
    }

    /// Maximum retained history step count.
    pub const fn max_steps(&self) -> usize {
        self.max_steps
    }

    /// Optional time limit in seconds (0 means no time limit).
    pub const fn max_time_s(&self) -> f64 {
        self.max_time_s
    }
}

/// Explicit numerical accuracy and work budget for regularized quadrature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccuracyOptions {
    relative_tolerance: f64,
    absolute_time_tolerance_s: f64,
    max_evaluations: usize,
}

impl AccuracyOptions {
    /// Validate explicit tolerances and evaluation budget (no silent defaults).
    pub fn new(
        relative_tolerance: f64,
        absolute_time_tolerance_s: f64,
        max_evaluations: usize,
    ) -> Result<Self, BlowdownError> {
        if !relative_tolerance.is_finite()
            || !(1e-12..=0.1).contains(&relative_tolerance)
            || !absolute_time_tolerance_s.is_finite()
            || absolute_time_tolerance_s < 0.0
            || !(15..=MAX_ACCURACY_EVALUATIONS).contains(&max_evaluations)
        {
            return Err(BlowdownError::InvalidAccuracyOptions);
        }
        Ok(Self {
            relative_tolerance,
            absolute_time_tolerance_s,
            max_evaluations,
        })
    }

    /// Requested relative tolerance in `[1e-12, 0.1]`.
    pub const fn relative_tolerance(self) -> f64 {
        self.relative_tolerance
    }

    /// Nonnegative absolute time tolerance in seconds.
    pub const fn absolute_time_tolerance_s(self) -> f64 {
        self.absolute_time_tolerance_s
    }

    /// Integrand evaluation budget in `[15, 1_000_000]`.
    pub const fn max_evaluations(self) -> usize {
        self.max_evaluations
    }
}
