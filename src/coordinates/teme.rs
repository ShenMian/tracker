use super::Ecef;

/// A position in TEME frame.
#[derive(Clone, PartialEq, Debug)]
pub struct Teme {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Teme {
    /// Creates a new `Teme`.
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Teme { x, y, z }
    }

    /// Converts the position to a ECEF position.
    ///
    /// # Arguments
    ///
    /// * `gmst` - Greenwich Mean Sidereal Time in radians
    pub fn to_ecef(&self, gmst: f64) -> Ecef {
        let (sin_theta, cos_theta) = gmst.sin_cos();
        let x = cos_theta * self.x + sin_theta * self.y;
        let y = -sin_theta * self.x + cos_theta * self.y;
        Ecef::new(x, y, self.z)
    }
}

impl From<[f64; 3]> for Teme {
    fn from([x, y, z]: [f64; 3]) -> Self {
        Self::new(x, y, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 1e-12,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn to_ecef_rotates_by_gmst() {
        // Standard right-handed rotation about the Z axis by GMST.
        let teme = Teme::new(1.0, 2.0, 3.0);

        let identity = teme.to_ecef(0.0);
        assert_close(identity.x, 1.0);
        assert_close(identity.y, 2.0);
        assert_close(identity.z, 3.0);

        let quarter_turn = teme.to_ecef(FRAC_PI_2);
        assert_close(quarter_turn.x, 2.0);
        assert_close(quarter_turn.y, -1.0);
        assert_close(quarter_turn.z, 3.0);
    }
}
