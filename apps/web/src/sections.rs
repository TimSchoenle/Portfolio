//! The single ordered source of the home-page sections: their numbered "§" labels, anchors and
//! navigation names.
//!
//! The position of a slug in [`SECTIONS`] *is* its section number, so the mono
//! labels, such as `§ 01 — about`, are derived and stay unique. Reordering or
//! inserting a section here renumbers everything downstream, and the masthead, the chapter rail
//! and the command palette all follow.

/// The home-page sections in page order, as `(section slug, i18n key of its navigation name)`.
///
/// The array index doubles as the section number rendered in the "§" labels.
pub const SECTIONS: [(&str, &str); 6] = [
    ("identity", "nav.intro"),
    ("about", "nav.about"),
    ("stack", "nav.skills"),
    ("work", "nav.projects"),
    ("experience", "nav.experience"),
    ("contact", "nav.contact"),
];

/// The sections after the identity hero, which the masthead and the command palette link to.
// The hero is the top of the page, reached through the logo, so only the chapter rail lists it.
pub const NAV_SECTIONS: &[(&str, &str)] = SECTIONS.split_at(1).1;

/// Returns the zero-based index of `slug` in [`SECTIONS`], or `0` for an unknown slug.
pub fn section_index(slug: &str) -> usize {
    SECTIONS.iter().position(|(s, _)| *s == slug).unwrap_or(0)
}

/// Formats the section number of `slug` as two zero-padded digits, such as `"01"` for `"about"`.
pub fn section_num(slug: &str) -> String {
    format!("{:02}", section_index(slug))
}

/// Formats the full mono label for a section, such as `"§ 01 — about"`.
pub fn section_label(slug: &str) -> String {
    format!("§ {} — {slug}", section_num(slug))
}

/// Returns the DOM anchor id for a section, such as `"s1"` for `"about"`.
pub fn section_id(slug: &str) -> String {
    format!("s{}", section_index(slug))
}
