use std::ops::RangeInclusive;

pub struct IsoText;

impl IsoText {
    const LONG_MONTHS: [u32; 7] = [1, 3, 5, 7, 8, 10, 12];
    const FEBRUARY: u32 = 2;
    const ZONE_SIGNS: [char; 2] = ['+', '-'];

    #[must_use]
    pub fn is_date_time(text: &str) -> bool {
        text.split_once('T')
            .is_some_and(|(date, time)| Self::is_date(date) && Self::is_time(time))
    }

    #[must_use]
    pub fn is_date(text: &str) -> bool {
        Self::real_date(text).is_some()
    }

    #[must_use]
    pub fn is_time(text: &str) -> bool {
        Self::without_zone(text).is_some_and(Self::is_clock)
    }

    fn real_date(text: &str) -> Option<u32> {
        let (year, rest) = text.split_once('-')?;
        let (month, day) = rest.split_once('-')?;
        let year = Self::number(year, 4, 1..=9999)?;
        let month = Self::number(month, 2, 1..=12)?;
        Self::number(day, 2, 1..=Self::days(year, month))
    }

    fn days(year: u32, month: u32) -> u32 {
        if month == Self::FEBRUARY {
            return 28 + u32::from(Self::is_leap(year));
        }
        30 + u32::from(Self::LONG_MONTHS.contains(&month))
    }

    const fn is_leap(year: u32) -> bool {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    }

    fn without_zone(text: &str) -> Option<&str> {
        if let Some(clock) = text.strip_suffix('Z') {
            return Some(clock);
        }
        let Some((clock, zone)) = text.split_once(Self::ZONE_SIGNS) else {
            return Some(text);
        };
        Self::is_hour_and_minute(zone).then_some(clock)
    }

    fn is_clock(clock: &str) -> bool {
        let (whole, fraction) = clock.split_once('.').unwrap_or((clock, "0"));
        let has_fraction = whole.len() < clock.len();
        let seconds = whole.rsplit_once(':').filter(|(start, second)| {
            Self::is_hour_and_minute(start) && Self::number(second, 2, 0..=59).is_some()
        });
        let short = !has_fraction && Self::is_hour_and_minute(whole);
        (seconds.is_some() || short) && Self::is_fraction(fraction)
    }

    fn is_hour_and_minute(text: &str) -> bool {
        text.split_once(':').is_some_and(|(hour, minute)| {
            Self::number(hour, 2, 0..=23).is_some() && Self::number(minute, 2, 0..=59).is_some()
        })
    }

    fn is_fraction(text: &str) -> bool {
        (1..=9).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
    }

    fn number(text: &str, length: usize, allowed: RangeInclusive<u32>) -> Option<u32> {
        let digits = text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
        let number = digits.then(|| text.parse().ok()).flatten()?;
        allowed.contains(&number).then_some(number)
    }
}

#[cfg(test)]
mod tests {
    use super::IsoText;

    fn assert_each(check: fn(&str) -> bool, right: &[&str], wrong: &[&str]) {
        for text in right {
            assert!(check(text), "{text}");
        }
        for text in wrong {
            assert!(!check(text), "{text}");
        }
    }

    #[test]
    fn a_date_is_a_real_day_of_the_calendar() {
        assert_each(
            IsoText::is_date,
            &["2026-12-29", "2024-02-29", "2000-02-29", "0001-01-01"],
            &[
                "2026-02-29",
                "1900-02-29",
                "2026-04-31",
                "2026-13-01",
                "2026-00-10",
                "0000-01-01",
                "2026-1-2",
                "29-12-2026",
                "2026/12/29",
                "20261229",
                "2026-12-29T10:00:00",
                "",
            ],
        );
    }

    #[test]
    fn a_time_may_have_seconds_a_fraction_and_a_zone() {
        assert_each(
            IsoText::is_time,
            &[
                "18:22",
                "18:22:30",
                "18:22:30.5",
                "18:22:30.123456789",
                "18:22:30Z",
                "18:22:30.123456+00:00",
                "18:22-05:00",
            ],
            &[
                "24:00",
                "18:60",
                "18:22:60",
                "18:22.5",
                "18:22:30.",
                "18:22:30.1234567890",
                "18:22:30+5",
                "18:22:30+24:00",
                "6 pm",
                "T18:22",
                "Z",
                "",
            ],
        );
    }

    #[test]
    fn a_date_and_time_are_joined_by_a_capital_t() {
        assert_each(
            IsoText::is_date_time,
            &[
                "2026-12-29T18:22:30Z",
                "2026-12-29T18:22:30.123456",
                "2026-12-29T18:22+02:00",
            ],
            &[
                "2026-12-29",
                "2026-12-29 18:22:30",
                "2026-02-30T18:22:30Z",
                "18:22:30",
                "tomorrow",
            ],
        );
    }
}
