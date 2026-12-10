//! Launch regression tests: admin mode is opt-in and rendering stays available.
//! Invalid flags must fail before any file output or GUI startup is attempted.
use super::*;

fn parse(args: &[&str]) -> Result<LaunchCommand, String> {
    LaunchCommand::parse(args.iter().map(OsString::from).collect())
}

#[test]
fn admin_mode_requires_an_explicit_editor_launch() {
    assert_eq!(
        parse(&[]).unwrap(),
        LaunchCommand::Editor(AppMode::Standard)
    );
    assert_eq!(
        parse(&["--admin"]).unwrap(),
        LaunchCommand::Editor(AppMode::Admin)
    );
    assert!(!AppMode::default().is_admin());
    assert!(AppMode::Admin.is_admin());
}

#[test]
fn render_and_help_commands_remain_available() {
    assert_eq!(parse(&["--help"]).unwrap(), LaunchCommand::Help);
    assert_eq!(
        parse(&["output.bmp"]).unwrap(),
        LaunchCommand::Render {
            input: None,
            output: "output.bmp".into(),
        }
    );
    assert_eq!(
        parse(&["--render", "scene.json", "output.bmp"]).unwrap(),
        LaunchCommand::Render {
            input: Some("scene.json".into()),
            output: "output.bmp".into(),
        }
    );
}

#[test]
fn invalid_flags_and_mixed_modes_are_rejected() {
    for args in [
        vec!["--admn"],
        vec!["--render"],
        vec!["--admin", "output.bmp"],
        vec!["--admin", "--admin"],
        vec!["--admin", "--render", "scene.json", "output.bmp"],
    ] {
        assert!(parse(&args).is_err(), "accepted {args:?}");
    }
}
