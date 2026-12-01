//! A build without the `e2e` feature cannot point the assistant client at
//! another host (ADR-017 Amendment 2, plan step C3). Integration tests
//! build the library without `cfg(test)`, as a release does.

#[cfg(not(feature = "e2e"))]
#[test]
fn a_release_build_should_have_no_url_override() {
    assert!(!loom_integrations::claude::api::overridable());
}

#[cfg(feature = "e2e")]
#[test]
fn the_e2e_feature_should_allow_the_override() {
    assert!(loom_integrations::claude::api::overridable());
}

/// No release package turns the feature on: the shell's manifest names
/// `loom-integrations` without it.
#[test]
fn the_shell_should_not_turn_the_feature_on_by_default() {
    let manifest = include_str!("../../loom-tauri/Cargo.toml");
    for line in manifest.lines() {
        if line.trim_start().starts_with("loom-integrations") {
            assert!(!line.contains("e2e"), "{line}");
        }
    }
    let default = manifest
        .lines()
        .skip_while(|l| l.trim() != "[features]")
        .find(|l| l.trim_start().starts_with("default"));
    if let Some(default) = default {
        assert!(!default.contains("e2e"), "{default}");
    }
}
