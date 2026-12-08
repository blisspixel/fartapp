//! Counter-based Philox4x32-10 PRNG (Salmon et al. 2011) with explicit 256-bit
//! scenario seeds, separate 256-bit record nonces, and domain-separated named
//! substreams. Pure Rust, zero external crates, portable across platforms.

/// 256-bit scenario seed that deterministically reconstructs a world setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seed256(pub [u8; 32]);

/// Separate 256-bit record nonce distinguishing each enactment / record identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecordNonce256(pub [u8; 32]);

/// Versioned named substream isolating randomness domains so presentation
/// choices never perturb physics or world-generation draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedSubstream {
    /// World grammar and habitat realization.
    World,
    /// Authored storylet selection.
    Storylet,
    /// Read-only presentation / humor / radio pacing.
    Presentation,
    /// Labeled stochastic turbulence / closure draws.
    StochasticClosure,
    /// Ensemble member perturbations.
    Ensemble,
}

impl NamedSubstream {
    /// Stable versioned substream domain tag.
    pub const fn tag(self) -> &'static str {
        match self {
            Self::World => "fart.substream.world/v1",
            Self::Storylet => "fart.substream.storylet/v1",
            Self::Presentation => "fart.substream.presentation/v1",
            Self::StochasticClosure => "fart.substream.stochastic-closure/v1",
            Self::Ensemble => "fart.substream.ensemble/v1",
        }
    }
}

impl Seed256 {
    /// Parse a 64-character lowercase or uppercase hexadecimal string into a `Seed256`.
    pub fn from_hex(hex: &str) -> Result<Self, &'static str> {
        parse_hex_32(hex).map(Self)
    }

    /// Derive a deterministic `Seed256` from an integer index (used in sweeps and museum seeds).
    pub fn from_u64(index: u64) -> Self {
        let mut bytes = [0u8; 32];
        let mut x = index ^ 0x9E37_79B9_7F4A_7C15;
        for chunk in bytes.as_chunks_mut::<8>().0 {
            x = splitmix64(x);
            *chunk = x.to_le_bytes();
        }
        Self(bytes)
    }

    /// Lowercase 64-hex string representation.
    pub fn to_hex(self) -> String {
        encode_hex_32(&self.0)
    }
}

impl RecordNonce256 {
    /// Parse a 64-character hex string into a `RecordNonce256`.
    pub fn from_hex(hex: &str) -> Result<Self, &'static str> {
        parse_hex_32(hex).map(Self)
    }

    /// Deterministically derive a distinct enactment nonce from a scenario seed
    /// and an explicit enactment sequence counter (never mutating the seed itself
    /// and free of `u64` multiplication overflow across the full `0..=u64::MAX` range).
    pub fn for_enactment(seed: Seed256, enactment_index: u64) -> Self {
        let rng0 = Philox4x32::from_seed_and_tag(seed, "fart.record-nonce.0/v1");
        let rng1 = Philox4x32::from_seed_and_tag(seed, "fart.record-nonce.1/v1");
        let w0 = rng0.block(enactment_index);
        let w1 = rng1.block(enactment_index);
        let mut out = [0u8; 32];
        for (i, w) in w0.into_iter().chain(w1).enumerate() {
            out[i * 4..(i + 1) * 4].copy_from_slice(&w.to_le_bytes());
        }
        Self(out)
    }

    /// Lowercase 64-hex string representation.
    pub fn to_hex(self) -> String {
        encode_hex_32(&self.0)
    }
}

/// Stateless 10-round Philox4x32 counter-based PRNG (Salmon et al. 2011).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Philox4x32 {
    key: [u32; 2],
    stream_salt: [u32; 2],
}

const PHILOX_M0: u32 = 0xD251_1F53;
const PHILOX_M1: u32 = 0xCD9E_8D57;
const PHILOX_W0: u32 = 0x9E37_79B9;
const PHILOX_W1: u32 = 0xBB67_AE85;

impl Philox4x32 {
    /// Construct a Philox4x32 stream bound to a `Seed256` and a `NamedSubstream`.
    pub fn new(seed: Seed256, substream: NamedSubstream) -> Self {
        Self::from_seed_and_tag(seed, substream.tag())
    }

    /// Construct a Philox4x32 stream bound to a `Seed256` and an arbitrary domain tag.
    pub fn from_seed_and_tag(seed: Seed256, tag: &str) -> Self {
        // Fold the full 256-bit seed and domain tag into a 64-bit key + 64-bit counter salt.
        let mut h0 = 0xCBF2_9CE4_8422_2325_u64;
        let mut h1 = 0x8422_2325_CBF2_9CE4_u64;
        for &b in &seed.0 {
            h0 = (h0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
            h1 = splitmix64(h1 ^ b as u64);
        }
        for &b in tag.as_bytes() {
            h0 = splitmix64(h0 ^ b as u64);
            h1 = (h1 ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
        Self {
            key: [h0 as u32, (h0 >> 32) as u32],
            stream_salt: [h1 as u32, (h1 >> 32) as u32],
        }
    }

    /// Generate 4 independent `u32` words for a 64-bit `counter` in `O(1)` time.
    pub fn block(self, counter: u64) -> [u32; 4] {
        let mut ctr = [
            counter as u32,
            (counter >> 32) as u32,
            self.stream_salt[0],
            self.stream_salt[1],
        ];
        let mut k = self.key;
        for _ in 0..10 {
            let p0 = u64::from(PHILOX_M0) * u64::from(ctr[0]);
            let p1 = u64::from(PHILOX_M1) * u64::from(ctr[2]);
            let hi0 = (p0 >> 32) as u32;
            let lo0 = p0 as u32;
            let hi1 = (p1 >> 32) as u32;
            let lo1 = p1 as u32;
            ctr = [hi1 ^ ctr[1] ^ k[0], lo1, hi0 ^ ctr[3] ^ k[1], lo0];
            k[0] = k[0].wrapping_add(PHILOX_W0);
            k[1] = k[1].wrapping_add(PHILOX_W1);
        }
        ctr
    }

    /// Generate a uniform `f64` in `[0.0, 1.0)` with full 53-bit significand precision.
    pub fn unit_f64(self, counter: u64) -> f64 {
        let w = self.block(counter);
        let bits = (u64::from(w[0]) << 32) | u64::from(w[1]);
        (bits >> 11) as f64 / ((1u64 << 53) as f64)
    }

    /// Uniformly pick an index in `0..len` (returns `0` when `len <= 1`).
    pub fn index(self, counter: u64, len: usize) -> usize {
        if len <= 1 {
            return 0;
        }
        let w = self.block(counter);
        let v = (u64::from(w[0]) << 32) | u64::from(w[1]);
        (v % len as u64) as usize
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn parse_hex_32(hex: &str) -> Result<[u8; 32], &'static str> {
    if hex.len() != 64 {
        return Err("expected 64-character hex string");
    }
    let bytes = hex.as_bytes();
    let mut out = [0u8; 32];
    for i in 0..32 {
        let hi = hex_nibble(bytes[i * 2]).ok_or("invalid hex character")?;
        let lo = hex_nibble(bytes[i * 2 + 1]).ok_or("invalid hex character")?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_hex_32(bytes: &[u8; 32]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0f) as usize] as char);
    }
    out
}
