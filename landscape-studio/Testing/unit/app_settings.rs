//! Defaults parsing and validation checks for hand-edited application settings.
use super::*;

#[test]
fn defaults_and_manual_overrides_are_validated() {
    assert!(AppSettings::default().render_distance >= MIN_DISTANCE);
    let edited = AppSettings::parse(r#"{"render_distance":850,"theme":"Blue"}"#).unwrap();
    assert_eq!(edited.render_distance, 850.0);
    assert!(edited.theme == AppTheme::Blue);
    for invalid in [
        r#"{"render_distance":0,"theme":"Green"}"#,
        r#"{"render_distance":2001,"theme":"Green"}"#,
        r#"{"render_distance":400,"theme":"Unknown"}"#,
        r#"{"render_distnce":400,"theme":"Green"}"#,
        "not json",
    ] {
        assert!(AppSettings::parse(invalid).is_err());
    }
}
