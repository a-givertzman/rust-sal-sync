use std::{str::FromStr, sync::OnceLock, time::Duration};
use regex::{Regex, RegexBuilder};
use log::trace;
use serde::{Deserialize, de};

///
/// Unit of Duration
/// - ns - nanoseconds, 
/// - us - microseconds, 
/// - ms - milliseconds, 
/// - s - seconds, 
/// - m - minutes, 
/// - h - hours
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConfDurationUnit {
    Nanos,
    Micros,
    Millis,
    Secs,
    Mins,
    Hours,
}
//
impl FromStr for ConfDurationUnit {
    type Err = String;
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        match input {
            "ns" => Ok(Self::Nanos),
            "us" => Ok(Self::Micros),
            "ms" => Ok(Self::Millis),
            "s" => Ok(Self::Secs),
            "m" => Ok(Self::Mins),
            "h" => Ok(Self::Hours),
            _ => Err(format!("ConfDurationUnit.from_str | Unknown duration unit: '{}'", input))
        }
    }
}
//
impl std::fmt::Display for ConfDurationUnit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let unit = match self {
            ConfDurationUnit::Nanos  => "ns",
            ConfDurationUnit::Micros => "us",
            ConfDurationUnit::Millis => "ms",
            ConfDurationUnit::Secs   => "s",
            ConfDurationUnit::Mins   => "m",
            ConfDurationUnit::Hours  => "h",
        };
        write!(f, "{unit}")
    }
}
//
impl<'de> Deserialize<'de> for ConfDurationUnit {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        ConfDurationUnit::from_str(&s).map_err(de::Error::custom)
    }
}
///
/// keyword konsists of 2 fields:
/// ```ignore
/// | value  |  unit  |
/// | ------ | ------ |
/// | requir | opt    |
/// | ------ | ------ |
/// | 111    |  ns    | - 111 nanoseconds
/// | 12     |  us    | - 12 microseconds
/// | 11     |  ms    | - 11 milliseconds
/// | 5      |  s     | - 5 sec
/// | 5      |        | - 5 sec
/// | 3      |  m     | - 3 minutes
/// | 1      |  h     | - 1 hour
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConfDuration {
    pub value: u64,
    pub unit: ConfDurationUnit,
}
// 
impl ConfDuration {
    ///
    /// New instance if ConfDuration
    pub fn new(value: u64, unit: ConfDurationUnit) -> Self {
        Self {
            value,
            unit,
        }
    }
    ///
    /// Returns specified time in the `std::time::Duration`
    /// 
    /// **Panic**
    /// Panics if configurad value in minutes or hours can't be fit in the u64
    pub fn to_duration(&self) -> Duration {
        match self.unit {
            ConfDurationUnit::Nanos => Duration::from_nanos(self.value),
            ConfDurationUnit::Micros => Duration::from_micros(self.value),
            ConfDurationUnit::Millis => Duration::from_millis(self.value),
            ConfDurationUnit::Secs => Duration::from_secs(self.value),
            ConfDurationUnit::Mins => Duration::from_mins(self.value),
            ConfDurationUnit::Hours => Duration::from_hours(self.value),
        }
    }
    ///
    /// Returns duration in nanoseconds (ns)
    pub fn as_ns(&self) -> f64 {
        self.as_nanos_u128() as f64
    }
    ///
    /// Returns duration in microseconds (us)
    pub fn as_us(&self) -> f64 {
        self.as_nanos_u128() as f64 / 1_000.0
    }
    ///
    /// Returns duration in milliseconds (ms)
    pub fn as_ms(&self) -> f64 {
        self.as_nanos_u128() as f64 / 1_000_000.0
    }
    ///
    /// Returns duration in seconds (s)
    pub fn as_sec(&self) -> f64 {
        self.as_nanos_u128() as f64 / 1_000_000_000.0
    }
    ///
    /// Returns duration in minutes (m)
    pub fn as_min(&self) -> f64 {
        self.as_nanos_u128() as f64 / 60_000_000_000.0
    }
    ///
    /// Returns duration in hours (h)
    pub fn as_hour(&self) -> f64 {
        self.as_nanos_u128() as f64 / 3_600_000_000_000.0
    }
    ///
    /// Total duration in nanoseconds.
    /// u128 excludes overflow: u64::MAX hours < u128::MAX nanoseconds
    fn as_nanos_u128(&self) -> u128 {
        let factor: u128 = match self.unit {
            ConfDurationUnit::Nanos  => 1,
            ConfDurationUnit::Micros => 1_000,
            ConfDurationUnit::Millis => 1_000_000,
            ConfDurationUnit::Secs   => 1_000_000_000,
            ConfDurationUnit::Mins   => 60_000_000_000,
            ConfDurationUnit::Hours  => 3_600_000_000_000,
        };
        self.value as u128 * factor
    }
}
//
static CONF_DURATION_RE: OnceLock<Regex> = OnceLock::new();
// 
impl FromStr for ConfDuration {
    type Err = String;
    fn from_str(input: &str) -> Result<ConfDuration, String> {
        trace!("ConfDuration.from_str | input: {}", input);
        let re = CONF_DURATION_RE.get_or_init(|| RegexBuilder::new(
            r#"^[ \t]*(\d+)[ \t]*(ns|us|ms|s|m|h)?[ \t]*$"#
        ).build().unwrap());
        let group_value = 1;
        let group_unit = 2;
        match re.captures(input) {
            Some(caps) => {
                match &caps.get(group_value) {
                    Some(first) => {
                        match first.as_str().parse() {
                            Ok(value) => {
                                let unit = match &caps.get(group_unit) {
                                    Some(u) => match ConfDurationUnit::from_str(u.as_str()) {
                                        Ok(unit) => Ok(unit),
                                        Err(err) => Err(err),
                                    }
                                    None => Ok(ConfDurationUnit::Secs),
                                };
                                match unit {
                                    Ok(unit) => Ok(ConfDuration::new(value, unit)),
                                    Err(err) => Err(err),
                                }
                            }
                            Err(err) => Err(format!("ConfDuration.from_str | Error parsing duration value: '{}'\n\terror: {:?}", &input, err)),
                        }
                    }
                    None => Err(format!("ConfDuration.from_str | Error parsing duration value: '{}'", &input)),
                }
            }
            None => {
                Err(format!("ConfDuration.from_str | Error parsing duration value: '{}'", &input))
            }
        }
    }
}
//
impl<'de> de::Deserialize<'de> for ConfDuration {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        struct ConfDurationVisitor;

        impl<'de> de::Visitor<'de> for ConfDurationVisitor {
            type Value = ConfDuration;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("ConfDuration '100 ms' etc")
            }

            fn visit_str<E>(self, val: &str) -> Result<Self::Value, E>
                where
                    E: de::Error, {
                match ConfDuration::from_str(val) {
                    Ok(val) => Ok(val),
                    Err(err) => Err(de::Error::custom(err)),
                }
            }

            fn visit_u64<E>(self, val: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(ConfDuration::new(val, ConfDurationUnit::Secs))
            }

            fn visit_i64<E>(self, val: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if val < 0 {
                    return Err(de::Error::custom(format!("ConfDuration.deserialize | Negative duration: {}", val)));
                }
                Ok(ConfDuration::new(val as u64, ConfDurationUnit::Secs))
            }
        }

        deserializer.deserialize_any(ConfDurationVisitor {})
    }
}
//
impl std::fmt::Display for ConfDuration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.value, self.unit)
    }
}
//
impl serde::Serialize for ConfDuration {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.collect_str(self)
    }
}
///
/// Basic tests
#[cfg(test)]
mod tests {
    use std::{str::FromStr, time::Duration};
    use debugging::session::{DebugSession, LogLevel};
    use serde_json::json;
    use crate::services::conf::{ConfDuration, ConfDurationUnit};


    #[test]
    fn test_create_valid() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        log::debug!("test_create_valid");
        // let (initial, switches) = init_each();
        let test_data = vec![
            ("111 ns"   , ConfDuration::new(111, ConfDurationUnit::Nanos)),
            ("112ns"    , ConfDuration::new(112, ConfDurationUnit::Nanos)),
            ("12  us"   , ConfDuration::new(12, ConfDurationUnit::Micros)),
            ("13 us"    , ConfDuration::new(13, ConfDurationUnit::Micros)),
            ("11  ms"   , ConfDuration::new(11, ConfDurationUnit::Millis)),
            ("10ms"     , ConfDuration::new(10, ConfDurationUnit::Millis)),
            ("5   s"    , ConfDuration::new(5, ConfDurationUnit::Secs)),
            ("4s"       , ConfDuration::new(4, ConfDurationUnit::Secs)),
            ("3"        , ConfDuration::new(3, ConfDurationUnit::Secs)),
            ("2   m"    , ConfDuration::new(2, ConfDurationUnit::Mins)),
            ("7m"       , ConfDuration::new(7, ConfDurationUnit::Mins)),
            ("8   h"    , ConfDuration::new(8, ConfDurationUnit::Hours)),
            ("9h"       , ConfDuration::new(9, ConfDurationUnit::Hours)),
        ];
        for (value, target) in test_data {
            let conf_duration = ConfDuration::from_str(value).unwrap();
            log::debug!("value: {:?}   |   result: {:?}   |   target: {:?}", value, conf_duration, target);
            assert_eq!(conf_duration, target);
        }
    }

    #[test]
    fn test_create_invalid() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        log::info!("test_create_invalid");
        let test_data = [
            "1nsec", "12usec", "3msec", "12sec", "1min", "2hour",
            "1.1ns", "12.2us", "3.1ms", "12.2s", "3.5m", "1.5h",
            "", "   ", "5 ss", "5 x", "-1s", "+5s",
            "5s garbage", "5 s\ngarbage", "garbage\n5 s",
            "18446744073709551616 s",
        ];
        for value in test_data {
            let result = ConfDuration::from_str(value);
            log::debug!("value: {:?}   |   result: {:?}", value, result);
            assert!(result.is_err(), "value: {:?}   |   result: {:?}", value, result);
        }
        assert!(ConfDurationUnit::from_str("x").is_err());
    }
    ///
    #[test]
    fn test_deserialize_valid() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        log::debug!("test_deserialize_valid");
        // let (initial, switches) = init_each();
        let test_data = vec![
            ("\"111 ns\""   , ConfDuration::new(111, ConfDurationUnit::Nanos)),
            ("\"112ns\""    , ConfDuration::new(112, ConfDurationUnit::Nanos)),
            ("\"12  us\""   , ConfDuration::new(12, ConfDurationUnit::Micros)),
            ("\"13 us\""    , ConfDuration::new(13, ConfDurationUnit::Micros)),
            ("\"11  ms\""   , ConfDuration::new(11, ConfDurationUnit::Millis)),
            ("\"10ms\""     , ConfDuration::new(10, ConfDurationUnit::Millis)),
            ("\"5   s\""    , ConfDuration::new(5, ConfDurationUnit::Secs)),
            ("\"4s\""       , ConfDuration::new(4, ConfDurationUnit::Secs)),
            ("\"3\""        , ConfDuration::new(3, ConfDurationUnit::Secs)),
            ("\"2   m\""    , ConfDuration::new(2, ConfDurationUnit::Mins)),
            ("\"7m\""       , ConfDuration::new(7, ConfDurationUnit::Mins)),
            ("\"8   h\""    , ConfDuration::new(8, ConfDurationUnit::Hours)),
            ("\"9h\""       , ConfDuration::new(9, ConfDurationUnit::Hours)),
        ];
        log::debug!("{}", json!("111 ns"));
        for (value, target) in test_data {
            let conf_duration: ConfDuration = serde_json::from_str(value).unwrap();
            log::debug!("value: {:?}   |   result: {:?}   |   target: {:?}", value, conf_duration, target);
            assert_eq!(conf_duration, target);
        }
    }

    #[test]
    fn test_to_duration() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        println!("test_to_duration");
        let test_data = [
            ("111 ns", Duration::from_nanos(111)),
            ("12 us",  Duration::from_micros(12)),
            ("11 ms",  Duration::from_millis(11)),
            ("5 s",    Duration::from_secs(5)),
            ("3",      Duration::from_secs(3)),
            ("2 m",    Duration::from_secs(120)),
            ("1 h",    Duration::from_secs(3600)),
        ];
        for (value, target) in test_data {
            let result = ConfDuration::from_str(value).unwrap().to_duration();
            log::debug!("value: {:?}   |   result: {:?}   |   target: {:?}", value, result, target);
            assert_eq!(result, target);
        }
        // assert_eq!(
        //     ConfDuration::new(u64::MAX, ConfDurationUnit::Hours).to_duration(),
        //     Duration::MAX
        // );
    }
    #[test]
    fn test_as_units() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        println!("test_as_units");
        // (input, ns, us, ms, sec, min, hour)
        let test_data = [
            ("1 ns",   1.0,         0.001,      0.000001, 1e-9, 1e-9 / 60.0, 1e-9 / 3600.0),
            ("2 us",   2_000.0,     2.0,        0.002,    2e-6, 2e-6 / 60.0, 2e-6 / 3600.0),
            ("3 ms",   3_000_000.0, 3_000.0,    3.0,      0.003, 0.003 / 60.0, 0.003 / 3600.0),
            ("4 s",    4e9,         4e6,        4_000.0,  4.0,   4.0 / 60.0, 4.0 / 3600.0),
            ("90 s",   90e9,        90e6,       90_000.0, 90.0,  1.5,        0.025),
            ("500 ms", 500_000_000.0, 500_000.0, 500.0,   0.5,   0.5 / 60.0, 0.5 / 3600.0),
            ("2 m",    120e9,       120e6,      120_000.0, 120.0, 2.0,       2.0 / 60.0),
            ("1 h",    3.6e12,      3.6e9,      3.6e6,    3600.0, 60.0,     1.0),
        ];
        for (input, ns, us, ms, sec, min, hour) in test_data {
            let duration = ConfDuration::from_str(input).unwrap();
            let results = [
                ("as_ns",   duration.as_ns(),   ns),
                ("as_us",   duration.as_us(),   us),
                ("as_ms",   duration.as_ms(),   ms),
                ("as_sec",  duration.as_sec(),  sec),
                ("as_min",  duration.as_min(),  min),
                ("as_hour", duration.as_hour(), hour),
            ];
            for (name, result, target) in results {
                let eps = (target as f64).abs() * 1e-12 + 1e-18;
                log::debug!("input: {:?} | {} | result: {:?} | target: {:?}", input, name, result, target);
                assert!(
                    (result - target).abs() <= eps,
                    "input: {:?} | {} | result: {:?} | target: {:?}", input, name, result, target
                );
            }
        }
        let zero = ConfDuration::new(0, ConfDurationUnit::Secs);
        assert_eq!(
            (zero.as_ns(), zero.as_us(), zero.as_ms(), zero.as_sec(), zero.as_min(), zero.as_hour()),
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        );
    }
    #[test]
    fn test_serialize_roundtrip_json() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        let test_data = [
            (ConfDuration::new(111, ConfDurationUnit::Nanos),  "\"111 ns\""),
            (ConfDuration::new(12,  ConfDurationUnit::Micros), "\"12 us\""),
            (ConfDuration::new(11,  ConfDurationUnit::Millis), "\"11 ms\""),
            (ConfDuration::new(5,   ConfDurationUnit::Secs),   "\"5 s\""),
            (ConfDuration::new(2,   ConfDurationUnit::Mins),   "\"2 m\""),
            (ConfDuration::new(1,   ConfDurationUnit::Hours),  "\"1 h\""),
        ];
        for (duration, target) in test_data {
            let json = serde_json::to_string(&duration).unwrap();
            assert_eq!(json, target, "duration: {:?}", duration);
            let back: ConfDuration = serde_json::from_str(&json).unwrap();
            assert_eq!(back, duration);
        }
    }

    #[test]
    fn test_serialize_roundtrip_yaml() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        let test_data = [
            ConfDuration::new(111, ConfDurationUnit::Nanos),
            ConfDuration::new(12,  ConfDurationUnit::Micros),
            ConfDuration::new(11,  ConfDurationUnit::Millis),
            ConfDuration::new(5,   ConfDurationUnit::Secs),
            ConfDuration::new(2,   ConfDurationUnit::Mins),
            ConfDuration::new(1,   ConfDurationUnit::Hours),
        ];
        for duration in test_data {
            let yaml = serde_yaml::to_string(&duration).unwrap();
            log::debug!("duration: {:?} | yaml: {:?}", duration, yaml);
            let back: ConfDuration = serde_yaml::from_str(&yaml).unwrap();
            assert_eq!(back, duration);
        }
    }
    #[test]
    fn test_deserialize_numbers_and_invalid() {
        DebugSession::new().filter(LogLevel::Info).init().unwrap();
        // число => секунды
        let d: ConfDuration = serde_json::from_str("5").unwrap();
        assert_eq!(d, ConfDuration::new(5, ConfDurationUnit::Secs));
        let d: ConfDuration = serde_yaml::from_str("5").unwrap();
        assert_eq!(d, ConfDuration::new(5, ConfDurationUnit::Secs));
        // невалидные типы
        for value in ["-5", "5.5", "true", "null", "[]", "{}", "\"5 x\""] {
            let result: Result<ConfDuration, _> = serde_json::from_str(value);
            assert!(result.is_err(), "json: {:?} => {:?}", value, result);
        }
        for value in ["-5", "5.5", "true", "null", "[]", "{}", "5 x"] {
            let result: Result<ConfDuration, _> = serde_yaml::from_str(value);
            assert!(result.is_err(), "yaml: {:?} => {:?}", value, result);
        }
    }
}
