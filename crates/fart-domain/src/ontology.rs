//! Core bounded-universality domain types, epistemic claim axes, presentation
//! selection rules, compute precision classes, and deterministic counter RNG.

use crate::{ModelError, validate_component_id};

/// Separate epistemic claim classes that must never collapse into one scalar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EpistemicClaimClass {
    /// Established executable continuum or physical model.
    EstablishedPhysics,
    /// Pedagogical or reduced-order research toy model.
    ResearchToy,
    /// Speculative mathematical or theoretical model.
    SpeculativeModel,
    /// Explicitly bounded analogy with declared mapping loss.
    Analogy,
    /// Internally consistent fictional-axiom conformance pack.
    FictionalAxiom,
}

impl EpistemicClaimClass {
    /// Stable machine token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EstablishedPhysics => "established_physics",
            Self::ResearchToy => "research_toy",
            Self::SpeculativeModel => "speculative_model",
            Self::Analogy => "analogy",
            Self::FictionalAxiom => "fictional_axiom",
        }
    }
}

/// Separation between passive read-only views and state-altering measurements.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementInteraction {
    /// Passive projection that never alters case-result identity.
    ReadOnlyView,
    /// State-altering measurement whose back-action updates case identity.
    StateAlteringMeasurement,
}

impl MeasurementInteraction {
    /// Whether this interaction changes case-result identity.
    pub const fn mutates_case_identity(self) -> bool {
        matches!(self, Self::StateAlteringMeasurement)
    }

    /// Stable machine token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnlyView => "read_only_view",
            Self::StateAlteringMeasurement => "state_altering_measurement",
        }
    }
}

/// Compute precision and reproducibility contract (`fart-compute` foundation).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrecisionClass {
    /// Deterministic fixed-reduction FP64 verification grade.
    Verified,
    /// Reproducible stable FP64 production grade.
    Stable,
    /// Performance-oriented throughput grade (not certifying).
    Throughput,
    /// Interactive preview grade (e.g. Metal/shader preview; non-certifying).
    Visual,
}

impl PrecisionClass {
    /// Whether this class may certify scientific verification observables.
    pub const fn certifying(self) -> bool {
        matches!(self, Self::Verified | Self::Stable)
    }

    /// Stable machine token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Stable => "stable",
            Self::Throughput => "throughput",
            Self::Visual => "visual",
        }
    }
}

/// Exact versioned reference to one declared law context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LawContextRef {
    id: String,
    version: String,
}

impl LawContextRef {
    /// Validate lowercase ASCII law context identifier and version tokens.
    pub fn new(id: impl Into<String>, version: impl Into<String>) -> Result<Self, ModelError> {
        let id = id.into();
        let version = version.into();
        validate_component_id(&id)?;
        validate_component_id(&version)?;
        Ok(Self { id, version })
    }

    /// Law context identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Law context version.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Canonical `id@version` reference string.
    pub fn canonical_ref(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
}

/// Explicit fallback behavior for presentation selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FallbackPolicy {
    /// Return an explicit `no-presentation` result when requested locale is absent.
    StrictNoFallback,
    /// Fall back only along an explicitly declared ordered locale chain.
    ExplicitChain,
}

/// Deterministic counter-based 64-bit substream generator (pure safe Rust,
/// zero platform entropy, fixed across architectures).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CounterStream {
    key: [u64; 4],
    counter: u64,
}

impl CounterStream {
    /// Construct a named substream from a 256-bit seed and stream salt.
    pub const fn new(seed: [u64; 4], stream_id: u64) -> Self {
        Self {
            key: [
                seed[0] ^ stream_id,
                seed[1].wrapping_add(0x9E37_79B9_7F4A_7C15),
                seed[2] ^ stream_id.rotate_left(17),
                seed[3].wrapping_add(0xBF58_476D_1CE4_E5B9),
            ],
            counter: 0,
        }
    }

    /// Current counter offset.
    pub const fn counter(&self) -> u64 {
        self.counter
    }

    /// Pure random-access output at an arbitrary counter position.
    pub const fn sample_at(&self, index: u64) -> u64 {
        let mut x = self.key[0].wrapping_add(index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        x ^= self.key[1];
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= self.key[2];
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= self.key[3];
        x ^ (x >> 31)
    }

    /// Advance counter and return next deterministic `u64`.
    pub fn next_u64(&mut self) -> u64 {
        let value = self.sample_at(self.counter);
        self.counter = self.counter.wrapping_add(1);
        value
    }

    /// Advance counter and return a deterministic `f64` in `[0, 1)`.
    pub fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) / ((1u64 << 53) as f64)
    }
}
