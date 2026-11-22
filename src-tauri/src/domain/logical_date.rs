use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};

pub const DEFAULT_BOUNDARY_HOUR: u32 = 4;

/// 凌晨边界之前算前一天；只用设备本地墙上时间，不涉及时区换算。
pub fn logical_date(now: NaiveDateTime, boundary_hour: u32) -> NaiveDate {
    debug_assert!(boundary_hour < 24, "boundary hour must be 0..=23");
    let date = now.date();
    if now.hour() < boundary_hour {
        date - Duration::days(1)
    } else {
        date
    }
}

/// 周起点固定为周一。
pub fn week_start(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

#[cfg(test)]
mod tests {
    use super::{logical_date, week_start};
    use chrono::NaiveDate;

    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(year, month, day)
            .unwrap()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn before_boundary_belongs_to_previous_day() {
        assert_eq!(logical_date(at(2026, 11, 22, 3, 59), 4), date(2026, 11, 21));
        assert_eq!(logical_date(at(2026, 11, 22, 0, 0), 4), date(2026, 11, 21));
    }

    #[test]
    fn boundary_and_after_belong_to_same_day() {
        assert_eq!(logical_date(at(2026, 11, 22, 4, 0), 4), date(2026, 11, 22));
        assert_eq!(
            logical_date(at(2026, 11, 22, 23, 59), 4),
            date(2026, 11, 22)
        );
    }

    #[test]
    fn boundary_crosses_month_year_and_leap_day() {
        assert_eq!(logical_date(at(2026, 3, 1, 3, 30), 4), date(2026, 2, 28));
        assert_eq!(logical_date(at(2024, 3, 1, 3, 30), 4), date(2024, 2, 29));
        assert_eq!(logical_date(at(2026, 1, 1, 3, 30), 4), date(2025, 12, 31));
    }

    #[test]
    fn week_starts_on_monday() {
        // 2026-11-22 是周日，所属周从 11-16 周一开始。
        assert_eq!(week_start(date(2026, 11, 22)), date(2026, 11, 16));
        assert_eq!(week_start(date(2026, 11, 16)), date(2026, 11, 16));
        assert_eq!(week_start(date(2027, 1, 1)), date(2026, 12, 28));
    }
}
