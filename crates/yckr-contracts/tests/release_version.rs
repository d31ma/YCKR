use std::cmp::Ordering;

use yckr_contracts::ReleaseVersion;

const FIXTURES: [(i32, u32, u32, &str, &str); 10] = [
    (2026, 12, 20, "26.12.03.07", "26.12.307"),
    (2026, 12, 21, "26.12.04.01", "26.12.401"),
    (2026, 11, 1, "26.11.01.07", "26.11.107"),
    (2026, 11, 2, "26.11.02.01", "26.11.201"),
    (2026, 11, 29, "26.11.05.07", "26.11.507"),
    (2026, 11, 30, "26.11.06.01", "26.11.601"),
    (2026, 8, 31, "26.08.06.01", "26.8.601"),
    (2026, 12, 31, "26.12.05.04", "26.12.504"),
    (2027, 1, 1, "27.01.01.05", "27.1.105"),
    (2027, 1, 4, "27.01.02.01", "27.1.201"),
];

fn parsed(text: &str) -> ReleaseVersion {
    match ReleaseVersion::parse(text) {
        Ok(version) => version,
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn every_fixture_date_gives_its_four_part_and_three_part_text() {
    for (year, month, day, four, three) in FIXTURES {
        let version = ReleaseVersion::from_date(year, month, day, 0).expect("real date");
        assert_eq!(version.four_part(), four);
        assert_eq!(version.three_part(), three);
    }
}

#[test]
fn every_fixture_four_part_text_gives_its_date() {
    for (year, month, day, four, _) in FIXTURES {
        assert_eq!(parsed(four).date(), (year, month, day));
    }
}

#[test]
fn every_fixture_three_part_text_gives_its_date_and_four_part_text() {
    for (year, month, day, four, three) in FIXTURES {
        let version = parsed(three);
        assert_eq!(version.date(), (year, month, day));
        assert_eq!(version.four_part(), four);
    }
}

#[test]
fn the_old_form_reads_as_an_iso_week_date() {
    assert_eq!(parsed("26.46.02").date(), (2026, 11, 10));
    assert_eq!(parsed("26.45.07").date(), (2026, 11, 8));
    assert_eq!(parsed("26.01.01").date(), (2025, 12, 29));
}

#[test]
fn the_old_form_sorts_before_the_new_form_across_the_change() {
    assert!(parsed("26.46.02") < parsed("26.12.03.07"));
    assert!(parsed("26.46.03") < parsed("26.11.06.01"));
    assert_eq!(
        parsed("26.46.02").cmp(&parsed("26.11.03.02")),
        Ordering::Equal
    );
}

#[test]
fn a_same_day_suffix_sorts_after_the_plain_version_and_by_its_number() {
    let plain = parsed("26.12.03.07");
    let first = parsed("26.12.03.07-1");
    let second = parsed("26.12.03.07-2");
    let tenth = parsed("26.12.03.07-10");
    assert!(plain < first);
    assert!(first < second);
    assert!(second < tenth);
    assert!(tenth < parsed("26.12.04.01"));
    assert_eq!(first.sequence(), 1);
    assert_eq!(parsed("26.12.307-2"), second);
    assert_eq!(second.four_part(), "26.12.03.07-2");
    assert_eq!(second.three_part(), "26.12.307-2");
}

#[test]
fn the_year_change_sorts_in_date_order() {
    assert!(parsed("26.12.05.04") < parsed("27.01.01.05"));
    assert!(parsed("26.53.04") < parsed("27.01.01.05"));
}

#[test]
fn week_six_is_accepted_only_where_the_month_has_one() {
    assert_eq!(parsed("26.11.06.01").date(), (2026, 11, 30));
    assert!(ReleaseVersion::parse("26.11.06.02").is_err());
    assert!(ReleaseVersion::parse("26.12.06.01").is_err());
}

#[test]
fn an_impossible_date_is_refused() {
    assert!(ReleaseVersion::parse("26.11.01.01").is_err());
    assert!(ReleaseVersion::parse("26.02.05.07").is_err());
    assert!(ReleaseVersion::from_date(2026, 2, 29, 0).is_err());
    assert!(ReleaseVersion::from_date(2026, 13, 1, 0).is_err());
    assert!(ReleaseVersion::parse("26.11.601").is_ok());
    assert!(ReleaseVersion::parse("26.11.602").is_err());
}

#[test]
fn an_old_form_week_that_the_iso_year_does_not_have_is_refused() {
    assert!(ReleaseVersion::parse("26.53.01").is_ok());
    assert!(ReleaseVersion::parse("27.53.01").is_err());
    assert!(ReleaseVersion::parse("26.00.01").is_err());
}

#[test]
fn text_in_any_other_shape_is_refused_with_a_clear_error() {
    let refused = [
        "",
        "26",
        "26.12",
        "26.12.3.7",
        "26.12.03.08",
        "26.13.01.01",
        "26.12.00.01",
        "26.12.07.01",
        "26.12.03.07-0",
        "26.12.03.07-01",
        "26.12.03.07-",
        "v26.12.03.07",
        "26.12.0307",
        "26.012.307",
        "26.12.307.1",
        "2026.12.03.07",
        "26.12.03.07 ",
        "26.54.01",
        "26.46.08",
        "26.12.308",
        "26.12.700",
    ];
    for text in refused {
        let error = ReleaseVersion::parse(text).expect_err(text);
        assert!(error.to_string().contains("release version"), "{error}");
    }
}

#[test]
fn display_shows_the_four_part_text() {
    assert_eq!(parsed("26.12.307").to_string(), "26.12.03.07");
}
