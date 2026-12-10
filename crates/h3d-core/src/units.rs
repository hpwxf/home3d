//! Lengths and angles as types of their own (`AGENTS.md`): metres and radians, `f64` (journal/D-005).

use std::ops::{Add, Div, Mul, Neg, Sub};

use serde::{Deserialize, Serialize};

/// A length in metres.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Length(f64);

impl Length {
    /// No length.
    pub const ZERO: Self = Self(0.0);

    /// A length of `metres`.
    #[must_use]
    pub const fn metres(metres: f64) -> Self {
        Self(metres)
    }

    /// A length of `millimetres`.
    #[must_use]
    pub fn millimetres(millimetres: f64) -> Self {
        Self(millimetres / 1000.0)
    }

    /// The length in metres.
    #[must_use]
    pub const fn in_metres(self) -> f64 {
        self.0
    }

    /// The absolute value.
    #[must_use]
    pub fn abs(self) -> Self {
        Self(self.0.abs())
    }

    /// The shorter of the two; the other if one is not a number, as [`f64::min`].
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    /// The longer of the two; the other if one is not a number, as [`f64::max`].
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }
}

impl Add for Length {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Length {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl Neg for Length {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl Mul<f64> for Length {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self(self.0 * factor)
    }
}

impl Div<f64> for Length {
    type Output = Self;
    fn div(self, divisor: f64) -> Self {
        Self(self.0 / divisor)
    }
}

/// An angle in radians.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Angle(f64);

impl Angle {
    /// No angle.
    pub const ZERO: Self = Self(0.0);

    /// An angle of `radians`.
    #[must_use]
    pub const fn radians(radians: f64) -> Self {
        Self(radians)
    }

    /// An angle of `degrees`.
    #[must_use]
    pub fn degrees(degrees: f64) -> Self {
        Self(degrees.to_radians())
    }

    /// The angle in radians.
    #[must_use]
    pub const fn in_radians(self) -> f64 {
        self.0
    }

    /// The angle in degrees.
    #[must_use]
    pub fn in_degrees(self) -> f64 {
        self.0.to_degrees()
    }

    /// Whether it is exactly no angle: what a field left out of a file reads as (an object upright, lot 9t).
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0 == 0.0
    }
}

impl Add for Angle {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Angle {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{Angle, Length};

    #[test]
    fn lengths_add_and_scale() {
        let sum = Length::metres(1.5) + Length::millimetres(250.0);
        assert!((sum.in_metres() - 1.75).abs() < 1e-12);
        assert!(((sum * 2.0).in_metres() - 3.5).abs() < 1e-12);
    }

    #[test]
    fn degrees_round_trip() {
        assert!((Angle::degrees(10.0).in_degrees() - 10.0).abs() < 1e-12);
    }

    #[test]
    fn units_serialise_as_bare_numbers() {
        assert_eq!(serde_json::to_string(&Length::metres(2.5)).unwrap(), "2.5");
    }

    proptest::proptest! {
        #[test]
        fn millimetres_are_thousandths_of_metres(mm in -1.0e6..1.0e6_f64) {
            let metres = Length::millimetres(mm).in_metres();
            proptest::prop_assert!((metres * 1000.0 - mm).abs() <= 1e-9 * mm.abs().max(1.0));
        }

        #[test]
        fn a_length_reads_back_exactly(metres in proptest::num::f64::NORMAL | proptest::num::f64::ZERO) {
            let length = Length::metres(metres);
            let json = serde_json::to_string(&length).unwrap();
            proptest::prop_assert_eq!(serde_json::from_str::<Length>(&json).unwrap(), length);
        }

        #[test]
        fn degrees_and_radians_agree(degrees in -720.0..720.0_f64) {
            let angle = Angle::degrees(degrees);
            proptest::prop_assert!((angle.in_degrees() - degrees).abs() < 1e-9);
            proptest::prop_assert!((angle.in_radians() - degrees.to_radians()).abs() < 1e-12);
        }
    }
}
