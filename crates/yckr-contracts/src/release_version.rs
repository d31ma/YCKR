use std::fmt;

use crate::release_date::ReleaseDate;
use crate::release_version_error::ReleaseVersionError;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ReleaseVersion {
    year: i32,
    month: u32,
    day: u32,
    sequence: u32,
}

impl ReleaseVersion {
    const CENTURY: i32 = 2000;
    const WEEK_FACTOR: u32 = 100;
    const MAX_MONTH_WEEK: u32 = 6;
    const MAX_WEEKDAY: u32 = 7;
    const NOT_A_DATE: &'static str = "the parts do not name a real date";

    pub fn parse(text: &str) -> Result<Self, ReleaseVersionError> {
        let (body, sequence) = Self::split_suffix(text)?;
        let parts: Vec<&str> = body.split('.').collect();
        let (year, month, day) = Self::date_from_parts(text, &parts)?;
        Self::from_date(year, month, day, sequence)
            .map_err(|_| ReleaseVersionError::new(text, Self::NOT_A_DATE))
    }

    pub fn from_date(
        year: i32,
        month: u32,
        day: u32,
        sequence: u32,
    ) -> Result<Self, ReleaseVersionError> {
        Self::check_real_date(year, month, day)?;
        Ok(Self {
            year,
            month,
            day,
            sequence,
        })
    }

    pub fn date(&self) -> (i32, u32, u32) {
        (self.year, self.month, self.day)
    }

    pub fn sequence(&self) -> u32 {
        self.sequence
    }

    pub fn four_part(&self) -> String {
        let week = ReleaseDate::month_week(self.year, self.month, self.day);
        format!(
            "{:02}.{:02}.{:02}.{:02}{}",
            self.year % 100,
            self.month,
            week,
            self.weekday(),
            self.suffix()
        )
    }

    pub fn three_part(&self) -> String {
        let week = ReleaseDate::month_week(self.year, self.month, self.day);
        format!(
            "{:02}.{}.{}{}",
            self.year % 100,
            self.month,
            week * Self::WEEK_FACTOR + self.weekday(),
            self.suffix()
        )
    }

    fn weekday(&self) -> u32 {
        ReleaseDate::weekday_index(ReleaseDate::day_number(self.year, self.month, self.day)) as u32
            + 1
    }

    fn suffix(&self) -> String {
        if self.sequence == 0 {
            return String::new();
        }
        format!("-{}", self.sequence)
    }

    fn check_real_date(year: i32, month: u32, day: u32) -> Result<(), ReleaseVersionError> {
        if ReleaseDate::is_real(year, month, day) {
            return Ok(());
        }
        Err(ReleaseVersionError::new(
            &format!("{year}-{month}-{day}"),
            Self::NOT_A_DATE,
        ))
    }

    fn split_suffix(text: &str) -> Result<(&str, u32), ReleaseVersionError> {
        match text.split_once('-') {
            None => Ok((text, 0)),
            Some((body, suffix)) => Ok((body, Self::sequence_number(text, suffix)?)),
        }
    }

    fn sequence_number(text: &str, suffix: &str) -> Result<u32, ReleaseVersionError> {
        let plain = Self::is_number_without_leading_zero(suffix);
        let number = suffix
            .parse::<u32>()
            .ok()
            .filter(|value| plain && *value > 0);
        number.ok_or_else(|| {
            ReleaseVersionError::new(text, "the same-day suffix must be -1, -2 and so on")
        })
    }

    fn date_from_parts(text: &str, parts: &[&str]) -> Result<(i32, u32, u32), ReleaseVersionError> {
        match parts {
            [year, month, week, weekday] => {
                Self::four_part_date(text, [year, month, week, weekday])
            }
            [year, middle, last] if last.len() == 2 => {
                Self::old_form_date(text, [year, middle, last])
            }
            [year, month, week_day] => Self::three_part_date(text, [year, month, week_day]),
            _ => Err(ReleaseVersionError::new(
                text,
                "it must have three or four parts",
            )),
        }
    }

    fn four_part_date(
        text: &str,
        parts: [&str; 4],
    ) -> Result<(i32, u32, u32), ReleaseVersionError> {
        let numbers = Self::two_digit_numbers(text, &parts)?;
        let [year, month, week, weekday] = [numbers[0], numbers[1], numbers[2], numbers[3]];
        Self::month_week_date(text, Self::CENTURY + year as i32, month, week, weekday)
    }

    fn three_part_date(
        text: &str,
        parts: [&str; 3],
    ) -> Result<(i32, u32, u32), ReleaseVersionError> {
        let year = Self::two_digit_numbers(text, &parts[..1])?[0];
        let month = Self::plain_number(text, parts[1])?;
        let week_day = Self::plain_number(text, parts[2])?;
        let week = week_day / Self::WEEK_FACTOR;
        let weekday = week_day % Self::WEEK_FACTOR;
        Self::month_week_date(text, Self::CENTURY + year as i32, month, week, weekday)
    }

    fn old_form_date(text: &str, parts: [&str; 3]) -> Result<(i32, u32, u32), ReleaseVersionError> {
        let numbers = Self::two_digit_numbers(text, &parts)?;
        let year = Self::CENTURY + numbers[0] as i32;
        Self::check_iso_week(text, year, numbers[1], numbers[2])?;
        let monday = ReleaseDate::iso_week_monday(year);
        let number = monday + (i64::from(numbers[1]) - 1) * 7 + i64::from(numbers[2]) - 1;
        Ok(ReleaseDate::from_day_number(number))
    }

    fn check_iso_week(
        text: &str,
        year: i32,
        week: u32,
        weekday: u32,
    ) -> Result<(), ReleaseVersionError> {
        let fits = (1..=ReleaseDate::iso_weeks_in_year(year)).contains(&week)
            && (1..=Self::MAX_WEEKDAY).contains(&weekday);
        if fits {
            return Ok(());
        }
        Err(ReleaseVersionError::new(
            text,
            "the old form needs an ISO week the year has and a weekday 01 to 07",
        ))
    }

    fn month_week_date(
        text: &str,
        year: i32,
        month: u32,
        week: u32,
        weekday: u32,
    ) -> Result<(i32, u32, u32), ReleaseVersionError> {
        Self::check_month_week(text, month, week, weekday)?;
        let offset = ReleaseDate::month_week_day(year, month, week, weekday);
        let day = u32::try_from(offset)
            .ok()
            .filter(|value| ReleaseDate::is_real(year, month, *value));
        day.map(|value| (year, month, value))
            .ok_or_else(|| ReleaseVersionError::new(text, Self::NOT_A_DATE))
    }

    fn check_month_week(
        text: &str,
        month: u32,
        week: u32,
        weekday: u32,
    ) -> Result<(), ReleaseVersionError> {
        let fits = (1..=12).contains(&month)
            && (1..=Self::MAX_MONTH_WEEK).contains(&week)
            && (1..=Self::MAX_WEEKDAY).contains(&weekday);
        if fits {
            return Ok(());
        }
        Err(ReleaseVersionError::new(
            text,
            "the month must be 01 to 12, the week 01 to 06 and the weekday 01 to 07",
        ))
    }

    fn two_digit_numbers(text: &str, parts: &[&str]) -> Result<Vec<u32>, ReleaseVersionError> {
        parts
            .iter()
            .map(|part| Self::two_digit_number(text, part))
            .collect()
    }

    fn two_digit_number(text: &str, part: &str) -> Result<u32, ReleaseVersionError> {
        let digits = part.len() == 2 && part.bytes().all(|value| value.is_ascii_digit());
        part.parse::<u32>().ok().filter(|_| digits).ok_or_else(|| {
            ReleaseVersionError::new(text, "each part of this form must be two digits")
        })
    }

    fn plain_number(text: &str, part: &str) -> Result<u32, ReleaseVersionError> {
        let plain = Self::is_number_without_leading_zero(part);
        part.parse::<u32>().ok().filter(|_| plain).ok_or_else(|| {
            ReleaseVersionError::new(text, "the package form uses numbers without leading zeros")
        })
    }

    fn is_number_without_leading_zero(part: &str) -> bool {
        !part.is_empty()
            && !part.starts_with('0')
            && part.bytes().all(|value| value.is_ascii_digit())
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.four_part())
    }
}
