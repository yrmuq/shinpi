// Only stable packages opt in to the existing profile.
pub const DEV: bool = !cfg!(feature = "stable");
pub const NAME: &str = if DEV { "shinpi dev" } else { "shinpi" };
pub const SLUG: &str = if DEV { "shinpi-dev" } else { "shinpi" };
pub const ID: &str = if DEV {
    "io.github.yrmuq.shinpi.Devel"
} else {
    "io.github.yrmuq.shinpi"
};
pub const TITLE: &str = if DEV {
    "shinpi-devices dev"
} else {
    "shinpi-devices"
};
pub const PANEL: &str = if DEV {
    "shinpi-devices-dev"
} else {
    "shinpi-devices"
};

#[test]
fn channel_matches_packaging() {
    let profile = include_str!("../.github/project.yml");
    let field = if DEV { "dev_id" } else { "id" };
    assert!(profile
        .lines()
        .any(|line| line.trim() == format!("{field}: {ID}")));
    let suffix = if DEV { " dev" } else { "" };
    assert_eq!(NAME, format!("shinpi{suffix}"));
    assert_eq!(TITLE, format!("shinpi-devices{suffix}"));
    assert_eq!(SLUG, NAME.replace(' ', "-"));
    assert_eq!(PANEL, TITLE.replace(' ', "-"));
}
