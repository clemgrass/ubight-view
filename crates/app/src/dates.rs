//! Fechas cortas en español, como "20 dic". Sin crates de fechas: basta con
//! pasar días Unix a año, mes y día.

use domain::Timestamp;

const SECONDS_PER_DAY: i64 = 86_400;
const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

/// La fecha de `at` en UTC, como "20 dic". Si el año no es el de `now`, lo
/// suma: "3 ene 2027".
pub fn short(at: Timestamp, now: Timestamp) -> String {
    let (year, month, day) = civil(at);
    let name = MONTHS[(month - 1) as usize];
    if year == civil(now).0 {
        format!("{day} {name}")
    } else {
        format!("{day} {name} {year}")
    }
}

/// Año, mes (1 a 12) y día (1 a 31) de un instante, en UTC.
///
/// Es `civil_from_days` de Howard Hinnant
/// (https://howardhinnant.github.io/date_algorithms.html), en el calendario
/// gregoriano proléptico.
fn civil(at: Timestamp) -> (i64, u32, u32) {
    let days = at.unix_seconds().div_euclid(SECONDS_PER_DAY);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-08 12:00 UTC, como `demo::now()`.
    const NOW: i64 = 1_796_731_200;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_unix_seconds(seconds)
    }

    #[test]
    fn same_year_shows_day_and_month() {
        assert_eq!(short(at(NOW), at(NOW)), "8 dic");
        assert_eq!(short(at(NOW + 12 * SECONDS_PER_DAY), at(NOW)), "20 dic");
        // 2026-03-01 00:00 UTC: el día después de un febrero de 28.
        assert_eq!(short(at(1_772_323_200), at(NOW)), "1 mar");
    }

    #[test]
    fn other_year_adds_the_year() {
        assert_eq!(short(at(NOW + 26 * SECONDS_PER_DAY), at(NOW)), "3 ene 2027");
        assert_eq!(short(at(0), at(NOW)), "1 ene 1970");
        // 2024-02-29 00:00 UTC: año bisiesto.
        assert_eq!(short(at(1_709_164_800), at(NOW)), "29 feb 2024");
    }

    #[test]
    fn before_1970_and_last_second_of_a_day_stay_on_their_day() {
        assert_eq!(short(at(-1), at(NOW)), "31 dic 1969");
        assert_eq!(short(at(SECONDS_PER_DAY - 1), at(NOW)), "1 ene 1970");
    }
}
