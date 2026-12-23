//! Exact rational unit conversions, dimensional/reference-frame safety,
//! and JCGM 100:2008 (GUM) correlated uncertainty propagation.
//!
//! Pure Rust, zero external crates, `#![forbid(unsafe_code)]`.
//! See `docs/research/WORKBENCH.md` ("From calculator to reproducible worksheet").

use crate::identifiability::jacobi_symmetric_eigen;

/// Exact reduced rational number `num / den` (`den > 0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rational {
    /// Numerator.
    pub num: i128,
    /// Strictly positive denominator.
    pub den: i128,
}

impl Rational {
    /// Construct a reduced rational `num / den`, returning `None` if `den == 0`
    /// or negation overflows `i128`.
    pub fn new(num: i128, den: i128) -> Option<Self> {
        if den == 0 {
            return None;
        }
        let (n, d) = if den < 0 {
            (num.checked_neg()?, den.checked_neg()?)
        } else {
            (num, den)
        };
        if n == 0 {
            return Some(Self { num: 0, den: 1 });
        }
        let g = gcd_u128(n.unsigned_abs(), d.unsigned_abs());
        let g_i = i128::try_from(g).ok()?;
        Some(Self {
            num: n / g_i,
            den: d / g_i,
        })
    }

    /// Exact integer rational `n / 1`.
    pub const fn from_int(n: i128) -> Self {
        Self { num: n, den: 1 }
    }

    /// Checked addition.
    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        let g = gcd_u128(self.den.unsigned_abs(), rhs.den.unsigned_abs());
        let g_i = i128::try_from(g).ok()?;
        let a_scale = rhs.den / g_i;
        let b_scale = self.den / g_i;
        let num = self
            .num
            .checked_mul(a_scale)?
            .checked_add(rhs.num.checked_mul(b_scale)?)?;
        let den = self.den.checked_mul(a_scale)?;
        Self::new(num, den)
    }

    /// Checked subtraction.
    pub fn checked_sub(self, rhs: Self) -> Option<Self> {
        self.checked_add(Self {
            num: rhs.num.checked_neg()?,
            den: rhs.den,
        })
    }

    /// Checked multiplication with pre-cancellation to avoid unnecessary overflow.
    pub fn checked_mul(self, rhs: Self) -> Option<Self> {
        if self.num == 0 || rhs.num == 0 {
            return Some(Self::from_int(0));
        }
        let g1 = i128::try_from(gcd_u128(self.num.unsigned_abs(), rhs.den.unsigned_abs())).ok()?;
        let g2 = i128::try_from(gcd_u128(rhs.num.unsigned_abs(), self.den.unsigned_abs())).ok()?;
        let num = (self.num / g1).checked_mul(rhs.num / g2)?;
        let den = (self.den / g2).checked_mul(rhs.den / g1)?;
        Self::new(num, den)
    }

    /// Checked division.
    pub fn checked_div(self, rhs: Self) -> Option<Self> {
        if rhs.num == 0 {
            return None;
        }
        let inv = Self::new(rhs.den, rhs.num)?;
        self.checked_mul(inv)
    }

    /// Convert to IEEE-754 `f64` (first numerical approximation when non-dyadic).
    pub fn to_f64(self) -> f64 {
        (self.num as f64) / (self.den as f64)
    }

    /// Exact canonical string representation (`"num"` if `den == 1`, else `"num/den"`).
    pub fn format_exact(self) -> String {
        if self.den == 1 {
            self.num.to_string()
        } else {
            format!("{}/{}", self.num, self.den)
        }
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Parse an exact finite decimal literal (e.g. `"101.325"`, `"-40"`, `"1e-3"`) into `Rational`.
/// Returns `None` if the literal exceeds exact `i128` bounds or is not valid decimal syntax.
pub fn parse_decimal_rational(raw: &str) -> Option<Rational> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 64 {
        return None;
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let (mantissa, exp10): (&str, i32) = match rest.find(['e', 'E']) {
        Some(idx) => {
            let exp: i32 = rest[(idx + 1)..].parse().ok()?;
            if !(-18..=18).contains(&exp) {
                return None;
            }
            (&rest[..idx], exp)
        }
        None => (rest, 0),
    };
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => (i, f),
        None => (mantissa, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    if !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let digits = format!("{int_part}{frac_part}");
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return Some(Rational::from_int(0));
    }
    if trimmed.len() > 30 {
        return None;
    }
    let mut mag: i128 = trimmed.parse().ok()?;
    if neg {
        mag = mag.checked_neg()?;
    }
    let total_exp = exp10.checked_sub(i32::try_from(frac_part.len()).ok()?)?;
    if !(-24..=24).contains(&total_exp) {
        return None;
    }
    if total_exp >= 0 {
        let pow = 10_i128.checked_pow(u32::try_from(total_exp).ok()?)?;
        Rational::new(mag.checked_mul(pow)?, 1)
    } else {
        let pow = 10_i128.checked_pow(u32::try_from(-total_exp).ok()?)?;
        Rational::new(mag, pow)
    }
}

/// SI base dimensional exponents `[mass, length, time, temperature]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimension {
    /// Kilogram exponent.
    pub mass: i8,
    /// Metre exponent.
    pub length: i8,
    /// Second exponent.
    pub time: i8,
    /// Kelvin exponent.
    pub temp: i8,
}

impl Dimension {
    /// Dimensionless ratio.
    pub const DIMENSIONLESS: Self = Self {
        mass: 0,
        length: 0,
        time: 0,
        temp: 0,
    };
    /// Pressure (`kg / (m s^2)`).
    pub const PRESSURE: Self = Self {
        mass: 1,
        length: -1,
        time: -2,
        temp: 0,
    };
    /// Temperature (`K`).
    pub const TEMPERATURE: Self = Self {
        mass: 0,
        length: 0,
        time: 0,
        temp: 1,
    };
    /// Volume (`m^3`).
    pub const VOLUME: Self = Self {
        mass: 0,
        length: 3,
        time: 0,
        temp: 0,
    };
    /// Area (`m^2`).
    pub const AREA: Self = Self {
        mass: 0,
        length: 2,
        time: 0,
        temp: 0,
    };
    /// Length (`m`).
    pub const LENGTH: Self = Self {
        mass: 0,
        length: 1,
        time: 0,
        temp: 0,
    };
    /// Time (`s`).
    pub const TIME: Self = Self {
        mass: 0,
        length: 0,
        time: 1,
        temp: 0,
    };
    /// Mass (`kg`).
    pub const MASS: Self = Self {
        mass: 1,
        length: 0,
        time: 0,
        temp: 0,
    };
    /// Frequency (`s^-1`).
    pub const FREQUENCY: Self = Self {
        mass: 0,
        length: 0,
        time: -1,
        temp: 0,
    };
    /// Velocity (`m / s`).
    pub const VELOCITY: Self = Self {
        mass: 0,
        length: 1,
        time: -1,
        temp: 0,
    };
    /// Mass flow (`kg / s`).
    pub const MASS_FLOW: Self = Self {
        mass: 1,
        length: 0,
        time: -1,
        temp: 0,
    };

    /// Human-readable SI dimension formula.
    pub fn label(self) -> &'static str {
        match self {
            Self::DIMENSIONLESS => "1",
            Self::PRESSURE => "M L^-1 T^-2",
            Self::TEMPERATURE => "Theta",
            Self::VOLUME => "L^3",
            Self::AREA => "L^2",
            Self::LENGTH => "L",
            Self::TIME => "T",
            Self::MASS => "M",
            Self::FREQUENCY => "T^-1",
            Self::VELOCITY => "L T^-1",
            Self::MASS_FLOW => "M T^-1",
            _ => "derived",
        }
    }
}

/// Reference frame distinguishing absolute points from gauge offsets and intervals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityFrame {
    /// Standard ratio-scale physical quantity (mass, length, time, area, volume, etc.).
    Ratio,
    /// Absolute pressure referenced to vacuum (`P = 0` at vacuum).
    AbsolutePressure,
    /// Gauge pressure referenced to local ambient pressure (`P_abs = P_gauge + P_ambient`).
    GaugePressure,
    /// Pressure difference / interval (`Delta P`).
    PressureInterval,
    /// Absolute thermodynamic temperature (`T = 0` at 0 K).
    AbsoluteTemperature,
    /// Temperature difference / interval (`Delta T`, `1 dC == 1 dK == 1.8 dF`).
    TemperatureInterval,
}

impl QuantityFrame {
    /// Stable wire token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ratio => "ratio",
            Self::AbsolutePressure => "absolute-pressure",
            Self::GaugePressure => "gauge-pressure",
            Self::PressureInterval => "pressure-interval",
            Self::AbsoluteTemperature => "absolute-temperature",
            Self::TemperatureInterval => "temperature-interval",
        }
    }
}

/// Specification of one supported physical unit (`si_value = value * scale_to_si + offset_to_si`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSpec {
    /// Canonical symbol.
    pub symbol: &'static str,
    /// Human-readable unit name.
    pub name: &'static str,
    /// SI base dimension.
    pub dimension: Dimension,
    /// Absolute / gauge / interval reference frame.
    pub frame: QuantityFrame,
    /// Exact rational multiplier to canonical SI base unit.
    pub scale_to_si: Rational,
    /// Exact rational additive offset to canonical SI base unit (e.g., `27315/100` for `C`).
    pub offset_to_si: Rational,
}

// Exact NIST SP 811 conversion: 1 lbf / in^2 = (0.45359237 * 9.80665) / (0.0254^2) Pa
// = 8896443230521 / 1290320000 Pa.
const PSI_TO_PA: Rational = Rational {
    num: 8_896_443_230_521,
    den: 1_290_320_000,
};

const ALL_UNITS: &[UnitSpec] = &[
    // Absolute pressure
    UnitSpec {
        symbol: "Pa",
        name: "pascal (absolute)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::AbsolutePressure,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "kPa",
        name: "kilopascal (absolute)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::AbsolutePressure,
        scale_to_si: Rational::from_int(1_000),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "MPa",
        name: "megapascal (absolute)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::AbsolutePressure,
        scale_to_si: Rational::from_int(1_000_000),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "bar",
        name: "bar (absolute)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::AbsolutePressure,
        scale_to_si: Rational::from_int(100_000),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "mbar",
        name: "millibar (absolute)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::AbsolutePressure,
        scale_to_si: Rational::from_int(100),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "atm",
        name: "standard atmosphere (absolute)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::AbsolutePressure,
        scale_to_si: Rational::from_int(101_325),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "psi",
        name: "pound-force per square inch (absolute)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::AbsolutePressure,
        scale_to_si: PSI_TO_PA,
        offset_to_si: Rational::from_int(0),
    },
    // Gauge pressure
    UnitSpec {
        symbol: "Pa_g",
        name: "pascal (gauge)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::GaugePressure,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "kPa_g",
        name: "kilopascal (gauge)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::GaugePressure,
        scale_to_si: Rational::from_int(1_000),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "bar_g",
        name: "bar (gauge)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::GaugePressure,
        scale_to_si: Rational::from_int(100_000),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "psi_g",
        name: "pound-force per square inch (gauge)",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::GaugePressure,
        scale_to_si: PSI_TO_PA,
        offset_to_si: Rational::from_int(0),
    },
    // Pressure interval / difference
    UnitSpec {
        symbol: "dPa",
        name: "pascal difference",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::PressureInterval,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "dkPa",
        name: "kilopascal difference",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::PressureInterval,
        scale_to_si: Rational::from_int(1_000),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "dpsi",
        name: "psi difference",
        dimension: Dimension::PRESSURE,
        frame: QuantityFrame::PressureInterval,
        scale_to_si: PSI_TO_PA,
        offset_to_si: Rational::from_int(0),
    },
    // Absolute temperature
    UnitSpec {
        symbol: "K",
        name: "kelvin (absolute)",
        dimension: Dimension::TEMPERATURE,
        frame: QuantityFrame::AbsoluteTemperature,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "C",
        name: "degree Celsius (absolute)",
        dimension: Dimension::TEMPERATURE,
        frame: QuantityFrame::AbsoluteTemperature,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational {
            num: 27_315,
            den: 100,
        },
    },
    UnitSpec {
        symbol: "F",
        name: "degree Fahrenheit (absolute)",
        dimension: Dimension::TEMPERATURE,
        frame: QuantityFrame::AbsoluteTemperature,
        scale_to_si: Rational { num: 5, den: 9 },
        offset_to_si: Rational {
            num: 45_967,
            den: 180,
        },
    },
    // Temperature interval
    UnitSpec {
        symbol: "dK",
        name: "kelvin interval",
        dimension: Dimension::TEMPERATURE,
        frame: QuantityFrame::TemperatureInterval,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "dC",
        name: "degree Celsius interval",
        dimension: Dimension::TEMPERATURE,
        frame: QuantityFrame::TemperatureInterval,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "dF",
        name: "degree Fahrenheit interval",
        dimension: Dimension::TEMPERATURE,
        frame: QuantityFrame::TemperatureInterval,
        scale_to_si: Rational { num: 5, den: 9 },
        offset_to_si: Rational::from_int(0),
    },
    // Volume
    UnitSpec {
        symbol: "m3",
        name: "cubic metre",
        dimension: Dimension::VOLUME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "L",
        name: "litre",
        dimension: Dimension::VOLUME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational { num: 1, den: 1_000 },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "mL",
        name: "millilitre",
        dimension: Dimension::VOLUME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "cm3",
        name: "cubic centimetre",
        dimension: Dimension::VOLUME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "fl_oz",
        name: "US liquid fluid ounce",
        dimension: Dimension::VOLUME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 473_176_473,
            den: 16_000_000_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    // Area
    UnitSpec {
        symbol: "m2",
        name: "square metre",
        dimension: Dimension::AREA,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "cm2",
        name: "square centimetre",
        dimension: Dimension::AREA,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 10_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "mm2",
        name: "square millimetre",
        dimension: Dimension::AREA,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "in2",
        name: "square international inch",
        dimension: Dimension::AREA,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 16_129,
            den: 25_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    // Length
    UnitSpec {
        symbol: "m",
        name: "metre",
        dimension: Dimension::LENGTH,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "cm",
        name: "centimetre",
        dimension: Dimension::LENGTH,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational { num: 1, den: 100 },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "mm",
        name: "millimetre",
        dimension: Dimension::LENGTH,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational { num: 1, den: 1_000 },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "um",
        name: "micrometre",
        dimension: Dimension::LENGTH,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "in",
        name: "international inch",
        dimension: Dimension::LENGTH,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 127,
            den: 5_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "ft",
        name: "international foot",
        dimension: Dimension::LENGTH,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 381,
            den: 1_250,
        },
        offset_to_si: Rational::from_int(0),
    },
    // Time
    UnitSpec {
        symbol: "s",
        name: "second",
        dimension: Dimension::TIME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "ms",
        name: "millisecond",
        dimension: Dimension::TIME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational { num: 1, den: 1_000 },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "us",
        name: "microsecond",
        dimension: Dimension::TIME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "min",
        name: "minute",
        dimension: Dimension::TIME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(60),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "hr",
        name: "hour",
        dimension: Dimension::TIME,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(3_600),
        offset_to_si: Rational::from_int(0),
    },
    // Mass
    UnitSpec {
        symbol: "kg",
        name: "kilogram",
        dimension: Dimension::MASS,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "g",
        name: "gram",
        dimension: Dimension::MASS,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational { num: 1, den: 1_000 },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "mg",
        name: "milligram",
        dimension: Dimension::MASS,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "ug",
        name: "microgram",
        dimension: Dimension::MASS,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    // Frequency, Velocity, Mass Flow, Dimensionless
    UnitSpec {
        symbol: "Hz",
        name: "hertz",
        dimension: Dimension::FREQUENCY,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "kHz",
        name: "kilohertz",
        dimension: Dimension::FREQUENCY,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1_000),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "m/s",
        name: "metre per second",
        dimension: Dimension::VELOCITY,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "mm/s",
        name: "millimetre per second",
        dimension: Dimension::VELOCITY,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational { num: 1, den: 1_000 },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "km/h",
        name: "kilometre per hour",
        dimension: Dimension::VELOCITY,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational { num: 5, den: 18 },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "kg/s",
        name: "kilogram per second",
        dimension: Dimension::MASS_FLOW,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "mg/s",
        name: "milligram per second",
        dimension: Dimension::MASS_FLOW,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational {
            num: 1,
            den: 1_000_000,
        },
        offset_to_si: Rational::from_int(0),
    },
    UnitSpec {
        symbol: "1",
        name: "dimensionless",
        dimension: Dimension::DIMENSIONLESS,
        frame: QuantityFrame::Ratio,
        scale_to_si: Rational::from_int(1),
        offset_to_si: Rational::from_int(0),
    },
];

/// Return all supported unit specifications.
pub fn all_units() -> &'static [UnitSpec] {
    ALL_UNITS
}

/// Look up a supported unit by exact symbol (case-sensitive for SI safety, e.g. `mL` vs `ML`, `K` vs `k`).
pub fn lookup_unit(symbol: &str) -> Option<&'static UnitSpec> {
    ALL_UNITS.iter().find(|u| u.symbol == symbol)
}

/// Result of converting a quantity (with optional uncertainty and optional ambient pressure reference).
#[derive(Clone, Debug, PartialEq)]
pub struct ConversionResult {
    /// Input numeric value.
    pub input_value: f64,
    /// Input unit specification.
    pub from: UnitSpec,
    /// Output unit specification.
    pub to: UnitSpec,
    /// Converted floating-point value.
    pub output_value: f64,
    /// Converted 1-sigma uncertainty when input uncertainty was supplied.
    pub output_sigma: Option<f64>,
    /// Exact rational linear factor `to_val = factor * from_val + offset` when representable.
    pub exact_scale_factor: Option<Rational>,
    /// Exact rational output when the input literal was exact decimal and fits in `i128`.
    pub exact_output_rational: Option<Rational>,
    /// True when an explicit ambient reference pressure bridged gauge and absolute frames.
    pub used_ambient_reference: bool,
    /// Description of where the first numerical approximation enters (or `"none (exact rational)"`).
    pub first_numerical_approximation: &'static str,
}

/// Convert `value` (with optional `sigma`, optional exact decimal `raw_literal`, and optional
/// `ambient_pa` / `ambient_sigma_pa` when converting between gauge and absolute pressure).
pub fn convert_quantity(
    value: f64,
    raw_literal: Option<&str>,
    sigma: Option<f64>,
    from_symbol: &str,
    to_symbol: &str,
    ambient_pa: Option<f64>,
    ambient_sigma_pa: Option<f64>,
) -> Result<ConversionResult, String> {
    if !value.is_finite() {
        return Err("quantity value must be finite".to_owned());
    }
    if let Some(s) = sigma
        && (!s.is_finite() || s < 0.0)
    {
        return Err("uncertainty sigma must be finite and >= 0".to_owned());
    }
    if let Some(a) = ambient_pa
        && (!a.is_finite() || a < 0.0)
    {
        return Err("ambient reference pressure must be finite and >= 0 Pa".to_owned());
    }
    if let Some(asig) = ambient_sigma_pa
        && (!asig.is_finite() || asig < 0.0)
    {
        return Err("ambient uncertainty must be finite and >= 0 Pa".to_owned());
    }
    let from = *lookup_unit(from_symbol)
        .ok_or_else(|| format!("unknown unit '{from_symbol}' (SI symbols are case-sensitive)"))?;
    let to = *lookup_unit(to_symbol)
        .ok_or_else(|| format!("unknown unit '{to_symbol}' (SI symbols are case-sensitive)"))?;

    if from.dimension != to.dimension {
        return Err(format!(
            "dimension_mismatch: cannot convert {} ({}) to {} ({})",
            from.symbol,
            from.dimension.label(),
            to.symbol,
            to.dimension.label()
        ));
    }

    let mut used_ambient_reference = false;
    let ambient_shift_si: f64 = match (from.frame, to.frame) {
        (a, b) if a == b => 0.0,
        (QuantityFrame::GaugePressure, QuantityFrame::AbsolutePressure) => {
            let p_amb = ambient_pa.ok_or_else(|| {
                format!(
                    "frame_mismatch: cannot convert gauge pressure '{}' to absolute pressure '{}' without explicit --ambient-pa",
                    from.symbol, to.symbol
                )
            })?;
            used_ambient_reference = true;
            p_amb
        }
        (QuantityFrame::AbsolutePressure, QuantityFrame::GaugePressure) => {
            let p_amb = ambient_pa.ok_or_else(|| {
                format!(
                    "frame_mismatch: cannot convert absolute pressure '{}' to gauge pressure '{}' without explicit --ambient-pa",
                    from.symbol, to.symbol
                )
            })?;
            used_ambient_reference = true;
            -p_amb
        }
        (a, b) => {
            return Err(format!(
                "frame_mismatch: cannot convert {} ({}) to {} ({})",
                from.symbol,
                a.as_str(),
                to.symbol,
                b.as_str()
            ));
        }
    };

    let from_scale_f = from.scale_to_si.to_f64();
    let to_scale_f = to.scale_to_si.to_f64();
    let input_si = value * from_scale_f + from.offset_to_si.to_f64();
    if from.frame == QuantityFrame::AbsoluteTemperature && input_si < 0.0 {
        return Err(format!(
            "physical_bound: absolute temperature {value} {} is below 0 K ({input_si:.6} K)",
            from.symbol
        ));
    }
    if from.frame == QuantityFrame::AbsolutePressure && input_si < 0.0 {
        return Err(format!(
            "physical_bound: input absolute pressure {value} {} is below vacuum (0 Pa)",
            from.symbol
        ));
    }
    let si_val = input_si + ambient_shift_si;
    if to.frame == QuantityFrame::AbsolutePressure && si_val < 0.0 {
        return Err(format!(
            "physical_bound: resulting absolute pressure {si_val:.6} Pa is below vacuum (0 Pa)"
        ));
    }

    let exact_scale_factor = from.scale_to_si.checked_div(to.scale_to_si);
    let exact_output_rational = if !used_ambient_reference {
        raw_literal.and_then(parse_decimal_rational).and_then(|r| {
            r.checked_mul(from.scale_to_si)?
                .checked_add(from.offset_to_si)?
                .checked_sub(to.offset_to_si)?
                .checked_div(to.scale_to_si)
        })
    } else {
        None
    };

    let output_value = exact_output_rational
        .map(Rational::to_f64)
        .unwrap_or_else(|| (si_val - to.offset_to_si.to_f64()) / to_scale_f);
    if !output_value.is_finite() {
        return Err("converted value overflowed finite IEEE-754 f64 range".to_owned());
    }

    let output_sigma = match (sigma, used_ambient_reference, ambient_sigma_pa) {
        (Some(s), true, Some(a_sig)) => {
            let s_si = s * from_scale_f;
            Some(s_si.hypot(a_sig) / to_scale_f)
        }
        (Some(s), _, _) => Some((s * from_scale_f) / to_scale_f),
        (None, true, Some(a_sig)) => Some(a_sig / to_scale_f),
        (None, _, _) => None,
    };
    if output_sigma.is_some_and(|s| !s.is_finite()) {
        return Err("converted uncertainty overflowed finite IEEE-754 f64 range".to_owned());
    }

    let first_numerical_approximation = if exact_output_rational.is_some() {
        "none (exact rational retained alongside IEEE-754 f64)"
    } else if exact_scale_factor.is_some() {
        "input floating-point rounding or ambient reference float"
    } else {
        "IEEE-754 f64 rational scale overflow fallback"
    };

    Ok(ConversionResult {
        input_value: value,
        from,
        to,
        output_value,
        output_sigma,
        exact_scale_factor,
        exact_output_rational,
        used_ambient_reference,
        first_numerical_approximation,
    })
}

/// Supported closed-form physical expressions for correlated GUM propagation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GumExpression {
    /// `y = x0 - x1` (e.g., gauge difference from two readings sharing barometric calibration).
    Difference,
    /// `y = x0 + x1 + ...`
    Sum,
    /// `y = x0 / x1` (ratio, `x1 != 0`).
    Ratio,
    /// `y = x0 * x1 * ...` (product, e.g. conductance `Cd * A`).
    Product,
    /// `y = (P_abs * V) / (R * T)` with inputs `[P_abs_pa, V_m3, R_j_kg_k, T_k]`.
    IdealGasMass,
    /// `y = (P_gauge + P_atm) / P_atm` with inputs `[P_gauge_pa, P_atm_pa]`.
    PressureRatioFromGauge,
}

impl GumExpression {
    /// Parse stable wire name.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "difference" | "diff" => Some(Self::Difference),
            "sum" => Some(Self::Sum),
            "ratio" => Some(Self::Ratio),
            "product" | "conductance" => Some(Self::Product),
            "ideal_gas_mass" | "ideal-gas-mass" => Some(Self::IdealGasMass),
            "pressure_ratio" | "pressure-ratio" => Some(Self::PressureRatioFromGauge),
            _ => None,
        }
    }

    /// Stable wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Difference => "difference",
            Self::Sum => "sum",
            Self::Ratio => "ratio",
            Self::Product => "product",
            Self::IdealGasMass => "ideal_gas_mass",
            Self::PressureRatioFromGauge => "pressure_ratio",
        }
    }
}

/// One uncertain input variable for GUM propagation.
#[derive(Clone, Debug, PartialEq)]
pub struct UncertainInput {
    /// Label (e.g., `"p1_pa"`).
    pub name: String,
    /// Nominal value.
    pub value: f64,
    /// 1-sigma standard uncertainty (`>= 0`).
    pub sigma: f64,
    /// Unit symbol (informational; checked when expressions require matching units).
    pub unit: String,
}

/// Result of JCGM 100:2008 correlated uncertainty propagation (`u(y)^2 = J Sigma J^T`).
#[derive(Clone, Debug, PartialEq)]
pub struct GumPropagationResult {
    /// Expression evaluated.
    pub expression: GumExpression,
    /// Nominal output value.
    pub value: f64,
    /// Correlated 1-sigma standard uncertainty.
    pub sigma_1: f64,
    /// Expanded `k = 2` (~95% normal coverage) uncertainty.
    pub expanded_k2: f64,
    /// Independent-input 1-sigma uncertainty (zero off-diagonal correlation) for comparison.
    pub uncorrelated_sigma_1: f64,
    /// Relative change `(sigma_1 - uncorrelated_sigma_1) / uncorrelated_sigma_1` (None when 0).
    pub correlation_shift_fraction: Option<f64>,
    /// Exact analytic partial derivatives `dy/dx_i`.
    pub jacobian: Vec<f64>,
    /// Individual uncorrelated variance contributions `(J_i * sigma_i)^2`.
    pub diagonal_variances: Vec<f64>,
    /// Minimum eigenvalue of the correlation matrix (verifying PSD).
    pub correlation_min_eigenvalue: f64,
}

/// Propagate correlated uncertainty through `expr` via exact analytic Jacobians and
/// full covariance `Sigma_{ij} = rho_{ij} sigma_i sigma_j` (JCGM 100:2008 §5.2).
pub fn propagate_correlated_gum(
    expr: GumExpression,
    inputs: &[UncertainInput],
    correlation: &[Vec<f64>],
) -> Result<GumPropagationResult, String> {
    let n = inputs.len();
    if n == 0 || n > 16 {
        return Err("GUM propagation requires 1..=16 inputs".to_owned());
    }
    for inp in inputs {
        if !inp.value.is_finite() || !inp.sigma.is_finite() || inp.sigma < 0.0 {
            return Err(format!(
                "input '{}' must have finite value and sigma >= 0",
                inp.name
            ));
        }
    }
    if correlation.len() != n || !correlation.iter().all(|row| row.len() == n) {
        return Err("correlation matrix must be n x n matching inputs".to_owned());
    }
    for i in 0..n {
        if (correlation[i][i] - 1.0).abs() > 1e-12 {
            return Err(format!("correlation diagonal [{i}][{i}] must equal 1.0"));
        }
        for j in 0..n {
            let r = correlation[i][j];
            if !r.is_finite() || !(-1.0..=1.0).contains(&r) {
                return Err(format!(
                    "correlation entry [{i}][{j}] must be finite in [-1, 1]"
                ));
            }
            if (r - correlation[j][i]).abs() > 1e-10 {
                return Err("correlation matrix must be symmetric".to_owned());
            }
        }
    }
    let (eigs, _) = jacobi_symmetric_eigen(correlation)?;
    let max_eig = eigs.iter().copied().fold(0.0_f64, f64::max).max(1.0);
    let min_eig = eigs.iter().copied().fold(f64::INFINITY, f64::min);
    if min_eig < -1e-9 * max_eig {
        return Err(format!(
            "correlation matrix is not positive semidefinite (min eigenvalue = {min_eig:.3e})"
        ));
    }

    let (value, jacobian) = match expr {
        GumExpression::Difference => {
            if n != 2 {
                return Err("difference expression requires exactly 2 inputs".to_owned());
            }
            if inputs[0].unit != inputs[1].unit {
                return Err(format!(
                    "unit_mismatch: difference inputs must share identical units ('{}' vs '{}')",
                    inputs[0].unit, inputs[1].unit
                ));
            }
            (inputs[0].value - inputs[1].value, vec![1.0, -1.0])
        }
        GumExpression::Sum => {
            let first_u = &inputs[0].unit;
            if inputs.iter().any(|i| &i.unit != first_u) {
                return Err("unit_mismatch: sum inputs must share identical units".to_owned());
            }
            let val: f64 = inputs.iter().map(|i| i.value).sum();
            (val, vec![1.0; n])
        }
        GumExpression::Ratio => {
            if n != 2 {
                return Err("ratio expression requires exactly 2 inputs".to_owned());
            }
            let denom = inputs[1].value;
            if denom.abs() <= 1e-300 {
                return Err("ratio denominator must be non-zero".to_owned());
            }
            let val = inputs[0].value / denom;
            (val, vec![1.0 / denom, -val / denom])
        }
        GumExpression::Product => {
            let mut val = 1.0_f64;
            for inp in inputs {
                val *= inp.value;
            }
            let mut jac = vec![0.0_f64; n];
            for (i, slot) in jac.iter_mut().enumerate().take(n) {
                let mut prod = 1.0_f64;
                for (j, inp) in inputs.iter().enumerate() {
                    if i != j {
                        prod *= inp.value;
                    }
                }
                *slot = prod;
            }
            (val, jac)
        }
        GumExpression::IdealGasMass => {
            if n != 4 {
                return Err(
                    "ideal_gas_mass requires 4 inputs: [P_abs_pa, V_m3, R_j_kg_k, T_k]".to_owned(),
                );
            }
            let (p, v, r, t) = (
                inputs[0].value,
                inputs[1].value,
                inputs[2].value,
                inputs[3].value,
            );
            if p < 0.0 || v <= 0.0 || r <= 0.0 || t <= 0.0 {
                return Err("ideal_gas_mass requires P >= 0 and V, R, T > 0".to_owned());
            }
            let m = (p * v) / (r * t);
            (m, vec![v / (r * t), p / (r * t), -m / r, -m / t])
        }
        GumExpression::PressureRatioFromGauge => {
            if n != 2 {
                return Err(
                    "pressure_ratio requires 2 inputs: [P_gauge_pa, P_ambient_pa]".to_owned(),
                );
            }
            let (pg, pa) = (inputs[0].value, inputs[1].value);
            if pa <= 0.0 {
                return Err("pressure_ratio requires ambient pressure > 0 Pa".to_owned());
            }
            if pg + pa < 0.0 {
                return Err(
                    "physical_bound: P_gauge + P_ambient must be >= 0 Pa (vacuum)".to_owned(),
                );
            }
            let ratio = (pg + pa) / pa;
            (ratio, vec![1.0 / pa, -(pg / pa) / pa])
        }
    };

    if !value.is_finite() || jacobian.iter().any(|g| !g.is_finite()) {
        return Err("expression evaluation overflowed finite f64 range".to_owned());
    }

    let mut diag_var = vec![0.0_f64; n];
    let mut uncorr_var = 0.0_f64;
    for i in 0..n {
        let term = jacobian[i] * inputs[i].sigma;
        diag_var[i] = term * term;
        uncorr_var += diag_var[i];
    }

    let mut total_var = 0.0_f64;
    for i in 0..n {
        for j in 0..n {
            total_var +=
                jacobian[i] * jacobian[j] * inputs[i].sigma * inputs[j].sigma * correlation[i][j];
        }
    }
    if !total_var.is_finite() || !uncorr_var.is_finite() {
        return Err("uncertainty variance overflowed finite f64 range".to_owned());
    }
    // Clamp tiny negative numerical roundoff for rank-deficient PSD matrices (e.g. rho=1 cancellation).
    let clamped_var = if total_var < 0.0 && total_var >= -1e-12 * uncorr_var.max(1e-30) {
        0.0
    } else if total_var < 0.0 {
        return Err("negative propagated variance detected".to_owned());
    } else {
        total_var
    };

    let sigma_1 = clamped_var.sqrt();
    let uncorrelated_sigma_1 = uncorr_var.sqrt();
    let correlation_shift_fraction = if uncorrelated_sigma_1 > 0.0 {
        Some((sigma_1 - uncorrelated_sigma_1) / uncorrelated_sigma_1)
    } else {
        None
    };

    Ok(GumPropagationResult {
        expression: expr,
        value,
        sigma_1,
        expanded_k2: 2.0 * sigma_1,
        uncorrelated_sigma_1,
        correlation_shift_fraction,
        jacobian,
        diagonal_variances: diag_var,
        correlation_min_eigenvalue: min_eig,
    })
}
