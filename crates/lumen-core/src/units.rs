//! Units on Spec quantities (PRD §6.2.4, §8.2): a small table of unit strings, each with a physical
//! dimension and a factor to SI. Bindings are refused when a slider's unit has the wrong dimension.

#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Dimensionless, Angle, Length, Mass, Time, Speed, Acceleration, Charge, Stiffness, MagneticField, ElectricField, Frequency,
    Temperature, Voltage, Resistance, Capacitance, Inductance, Concentration,
}

/// (dimension, factor to SI) for a unit string, or None if unknown.
pub fn parse(unit: &str) -> Option<(Dimension, f64)> {
    use Dimension::*;
    Some(match unit.trim() {
        "" | "1" => (Dimensionless, 1.0),
        "%" => (Dimensionless, 0.01),
        "rad" => (Angle, 1.0),
        "deg" | "°" => (Angle, std::f64::consts::PI / 180.0),
        "m" => (Length, 1.0), "cm" => (Length, 0.01), "mm" => (Length, 0.001), "km" => (Length, 1000.0),
        "um" | "µm" => (Length, 1e-6), "nm" => (Length, 1e-9),
        "kg" => (Mass, 1.0), "g" => (Mass, 0.001),
        "s" => (Time, 1.0), "ms" => (Time, 0.001),
        "m/s" => (Speed, 1.0), "km/h" => (Speed, 1.0 / 3.6),
        "m/s^2" | "m/s²" => (Acceleration, 1.0),
        "C" => (Charge, 1.0), "uC" | "µC" => (Charge, 1e-6),
        "N/m" => (Stiffness, 1.0),
        "T" => (MagneticField, 1.0), "mT" => (MagneticField, 1e-3),
        "V/m" => (ElectricField, 1.0),
        "Hz" => (Frequency, 1.0), "kHz" => (Frequency, 1e3), "1/s" | "s^-1" | "s^{-1}" => (Frequency, 1.0),
        "K" => (Temperature, 1.0),
        "V" => (Voltage, 1.0), "mV" => (Voltage, 1e-3), "kV" => (Voltage, 1e3),
        "ohm" | "Ω" => (Resistance, 1.0), "kohm" | "kΩ" => (Resistance, 1e3), "Mohm" | "MΩ" => (Resistance, 1e6),
        "F" => (Capacitance, 1.0), "mF" => (Capacitance, 1e-3), "uF" | "µF" => (Capacitance, 1e-6), "nF" => (Capacitance, 1e-9), "pF" => (Capacitance, 1e-12),
        "H" => (Inductance, 1.0), "mH" => (Inductance, 1e-3), "uH" | "µH" => (Inductance, 1e-6),
        "mol/L" | "M" => (Concentration, 1e3), "mM" => (Concentration, 1.0), "mol/m^3" => (Concentration, 1.0),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_convert_to_si() {
        assert_eq!(parse("km/h"), Some((Dimension::Speed, 1.0 / 3.6)));
        assert!((parse("deg").unwrap().1 * 180.0 - std::f64::consts::PI).abs() < 1e-15);
        assert_eq!(parse("furlong"), None);
    }
}
