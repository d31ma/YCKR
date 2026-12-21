pub struct ReleaseDate;

impl ReleaseDate {
    const DAYS_PER_WEEK: i64 = 7;
    const THURSDAY_INDEX: i64 = 3;
    const WEDNESDAY_INDEX: i64 = 2;
    const DAYS_PER_ERA: i64 = 146_097;
    const YEARS_PER_ERA: i64 = 400;
    const EPOCH_SHIFT: i64 = 719_468;
    const LONG_ISO_YEAR_WEEKS: u32 = 53;
    const SHORT_ISO_YEAR_WEEKS: u32 = 52;
    const MONTH_LENGTHS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

    pub fn is_leap_year(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    }

    pub fn days_in_month(year: i32, month: u32) -> u32 {
        let february_extra = u32::from(month == 2 && Self::is_leap_year(year));
        Self::MONTH_LENGTHS[(month - 1) as usize] + february_extra
    }

    pub fn is_real(year: i32, month: u32, day: u32) -> bool {
        (1..=12).contains(&month) && day >= 1 && day <= Self::days_in_month(year, month)
    }

    pub fn day_number(year: i32, month: u32, day: u32) -> i64 {
        let shifted_year = i64::from(year) - i64::from(month <= 2);
        let era = shifted_year.div_euclid(Self::YEARS_PER_ERA);
        let year_of_era = shifted_year - era * Self::YEARS_PER_ERA;
        let shifted_month = (i64::from(month) + 9) % 12;
        let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * Self::DAYS_PER_ERA + day_of_era - Self::EPOCH_SHIFT
    }

    pub fn from_day_number(number: i64) -> (i32, u32, u32) {
        let shifted = number + Self::EPOCH_SHIFT;
        let era = shifted.div_euclid(Self::DAYS_PER_ERA);
        let day_of_era = shifted - era * Self::DAYS_PER_ERA;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = (shifted_month + 2) % 12 + 1;
        let year = year_of_era + era * Self::YEARS_PER_ERA + i64::from(month <= 2);
        (year as i32, month as u32, day as u32)
    }

    pub fn weekday_index(number: i64) -> i64 {
        (number + Self::THURSDAY_INDEX).rem_euclid(Self::DAYS_PER_WEEK)
    }

    pub fn iso_weeks_in_year(year: i32) -> u32 {
        let first = Self::weekday_index(Self::day_number(year, 1, 1));
        let long = first == Self::THURSDAY_INDEX
            || (Self::is_leap_year(year) && first == Self::WEDNESDAY_INDEX);
        if long {
            return Self::LONG_ISO_YEAR_WEEKS;
        }
        Self::SHORT_ISO_YEAR_WEEKS
    }

    pub fn iso_week_monday(year: i32) -> i64 {
        let fourth = Self::day_number(year, 1, 4);
        fourth - Self::weekday_index(fourth)
    }

    pub fn month_week(year: i32, month: u32, day: u32) -> u32 {
        let first = Self::weekday_index(Self::day_number(year, month, 1)) as u32;
        (day + first - 1) / 7 + 1
    }

    pub fn month_week_day(year: i32, month: u32, week: u32, weekday: u32) -> i64 {
        let first = Self::weekday_index(Self::day_number(year, month, 1));
        (i64::from(week) - 1) * Self::DAYS_PER_WEEK + i64::from(weekday) - first
    }
}
