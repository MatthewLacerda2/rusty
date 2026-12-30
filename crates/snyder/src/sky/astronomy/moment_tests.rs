use super::*;

#[test]
fn an_offset_is_taken_off_the_local_clock() {
    let utc = Moment::parse("2026-06-21T21:30:00Z").unwrap();
    for same in [
        "2026-06-21T18:30:00-03:00",
        "2026-06-21T18:30-03:00",
        "2026-06-22T03:15:00.000+05:45",
    ] {
        assert_eq!(Moment::parse(same).unwrap(), utc, "{same}");
    }
}

/// Julian Days from Meeus, *Astronomical Algorithms*, chapter 7's table.
#[test]
fn days_count_as_the_julian_day_does() {
    for (text, julian) in [
        ("2000-01-01T12:00Z", 2_451_545.0),
        ("1999-01-01T00:00Z", 2_451_179.5),
        ("1987-01-27T00:00Z", 2_446_822.5),
        ("1987-06-19T12:00Z", 2_446_966.0),
        ("1988-01-27T00:00Z", 2_447_187.5),
        ("1988-06-19T12:00Z", 2_447_332.0),
        ("1900-01-01T00:00Z", 2_415_020.5),
    ] {
        let days = Moment::parse(text).unwrap().days_ut();
        assert_eq!(days, julian - 2_451_545.0, "{text}");
    }
}

#[test]
fn a_moment_with_no_offset_is_refused_by_name() {
    for text in ["2026-06-21T18:30:00", "2026-06-21T18:30"] {
        let why = Moment::parse(text).unwrap_err();
        assert!(why.contains(text) && why.contains("no offset"), "{why}");
    }
}

#[test]
fn what_is_no_moment_is_refused_with_its_text() {
    for text in [
        "",
        "T",
        "Z",
        "noon",
        "2026-06-21",
        "2026-6-21T18:30Z",
        "2026-06-21T24:00Z",
        "2026-06-21T18:60Z",
        "2026-06-21T18:30:60Z",
        "2026-06-21T18:30:1.5Z",
        "2026-06-21T18:30:00.Z",
        "2026-06-21T18:30:00+3",
        "2026-06-21T18:30:00+15:00",
        "2026-06-21T18:30:00Zulu",
        "2026-02-29T00:00Z",
        "1900-02-29T00:00Z",
        "2026-13-01T00:00Z",
        "2026-00-10T00:00Z",
        "1500-01-01T00:00Z",
        "２026-06-21T18:30Z",
        "2026-06-21T18:３0é+03:00",
    ] {
        let why = Moment::parse(text).unwrap_err();
        assert!(why.contains(&format!("\"{text}\"")), "{why}");
    }
    assert!(Moment::parse("2024-02-29T00:00Z").is_ok());
    assert!(Moment::parse("2000-02-29T00:00Z").is_ok());
}
