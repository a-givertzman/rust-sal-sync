use serde::{Serialize, Deserialize};

use crate::services::conf::ConfDuration;
///
/// Set of the prefilters - executed during parsing data points from the protocol line
/// - `threshold` - **Absolute deadband**: value passes if `|last - value| > threshold`
/// - `factor` - **Optional integration rate**, 1/s (0.0 or absent - absolute threshold only).
///   Deviation `last - prev` accumulates at `factor` per second; value passes when accumulated
///   deviation exceeds `threshold`. Response time at steady deviation `d`:
///   `T = threshold / (|d| * factor)`, s. Recommended range 0.6..1.0.
/// - `tau` - **Постоянная времени интегрирования**, `tau` — параметр, задаваемый в секундах (`>= 0.0`),
/// определяющий инерционность накопления ошибки при отклонении сигнала внутри зоны `threshold`.
///   - Физический смысл: время в секундах, за которое устойчивое отклонение сигнала величиной
///     `ровно в 1.0 * threshold` приведет к срабатыванию фильтра и записи значения в архив.
///   - Математическая связь: при инициализации фильтра пересчитывается в скорость накопления `rate_per_sec = 1.0 / tau, sec`.
///     Время до срабатывания обратно пропорционально величине отклонения:
///     <i>t</i><sub>сраб</sub> = <i>&tau;</i><sub>sec</sub> &middot; threshold / ( |last &minus; value| ) при `|last - value| > noise_floor`,
///     при `|last - value| ≤ noise_floor` срабатывания нет.
///   - `Some(0.0), None`: интегратор отключается (`rate_per_sec = 0.0`), и фильтр вырождается в классический пороговый deadband без наакопления.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PointConfFilter {
    // #[serde(skip_serializing_if = "Option::is_none")]
    pub threshold: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[deprecated(note = "Use tau instead, it has a clear phisical meaning")]
    pub factor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tau: Option<ConfDuration>,
}
//
impl PointConfFilter {
    /// Скорость накопления интегратора, 1/с. `tau, sec` приоритетнее `factor`.
    pub fn rate_per_sec(&self) -> f64 {
        match self.tau.map(|tau| tau.to_duration().as_secs_f64()) {
            Some(tau) if tau > 0.0 => 1.0 / tau,
            _ => {
                #[allow(deprecated)]
                self.factor.unwrap_or(0.0)
            }
        }
    }
}
///
/// Basic tests
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::conf::ConfDurationUnit;

    #[test]
    fn rate_per_sec_tau() {
        #[allow(deprecated)]
        let test_data = [
            (Some(ConfDuration::new(500, ConfDurationUnit::Millis)), Some(0.6), 2.0),
            (Some(ConfDuration::new(0, ConfDurationUnit::Secs)),     Some(0.6), 0.6),
            (None,                                                   Some(0.6), 0.6),
            (None,                                                   None,      0.0),
        ];
        for (tau, factor, target) in test_data {
            let f = PointConfFilter { threshold: 5.0, factor, tau };
            assert_eq!(f.rate_per_sec(), target);
        }
    }
}
