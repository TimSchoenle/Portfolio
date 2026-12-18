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

/// Returns the DOM anchor id for a section, its slug, such as `"about"`.
///
/// A slug reads as what it links to in a shared URL (`/#experience`), and it does not move when a
/// section is inserted before it.
pub fn section_id(slug: &str) -> String {
    slug.to_owned()
}

/// Returns the anchor id of the element a rail dot or nav link targets: `top` for the identity
/// hero, which is the page top, otherwise the [`section_id`].
pub fn chapter_id(slug: &str) -> String {
    if slug == "identity" {
        "top".to_owned()
    } else {
        section_id(slug)
    }
}

/// Formats `n` as a lowercase roman numeral, such as `"iv"` for 4.
fn to_roman(mut n: usize) -> String {
    const TABLE: [(usize, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for (value, symbol) in TABLE {
        while n >= value {
            out.push_str(symbol);
            n -= value;
        }
    }
    out
}

/// Returns the chapter rail label for `slug`: `"00"` for the identity hero, otherwise the roman
/// numeral of its section number.
pub fn chapter_label(slug: &str) -> String {
    match section_index(slug) {
        0 => "00".to_owned(),
        n => to_roman(n),
    }
}

/// Returns the numbered anchor id a section had before ids became slugs, such as `"s1"` for
/// `"about"`.
///
/// Links shared before the change still carry these, so every section keeps one as an empty
/// marker. They are frozen at the order the sections had then: the number is not recomputed when
/// [`SECTIONS`] changes.
pub fn legacy_section_id(slug: &str) -> Option<&'static str> {
    LEGACY_IDS
        .iter()
        .find(|(known, _)| *known == slug)
        .map(|&(_, id)| id)
}

/// The numbered ids of the sections that had one, as `(section slug, id)`.
pub(crate) const LEGACY_IDS: [(&str, &str); 5] = [
    ("about", "s1"),
    ("stack", "s2"),
    ("work", "s3"),
    ("experience", "s4"),
    ("contact", "s5"),
];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{
        LEGACY_IDS, SECTIONS, chapter_id, chapter_label, legacy_section_id, section_id, to_roman,
    };

    #[test]
    fn labels_the_hero_00_and_the_rest_with_roman_numerals() {
        assert_eq!(chapter_label("identity"), "00");
        assert_eq!(chapter_label("about"), "i");
        assert_eq!(chapter_label("contact"), "v");
    }

    #[test]
    fn the_hero_anchors_at_top_and_other_chapters_at_their_section_id() {
        assert_eq!(chapter_id("identity"), "top");
        assert_eq!(chapter_id("work"), section_id("work"));
    }

    #[test]
    fn roman_numerals_cover_subtractive_forms() {
        assert_eq!(to_roman(4), "iv");
        assert_eq!(to_roman(9), "ix");
        assert_eq!(to_roman(14), "xiv");
    }

    /// A renamed slug would leave its marker unrendered and its old links dead, and a legacy id
    /// equal to a current one would put two targets on the page.
    #[test]
    fn every_legacy_id_belongs_to_a_section_and_collides_with_nothing() {
        let current: HashSet<_> = SECTIONS.iter().map(|(slug, _)| section_id(slug)).collect();
        let mut seen = HashSet::new();
        for (slug, id) in LEGACY_IDS {
            assert!(SECTIONS.iter().any(|(known, _)| *known == slug), "{slug}");
            assert_eq!(legacy_section_id(slug), Some(id));
            assert!(seen.insert(id), "{id} is used twice");
            assert!(!current.contains(id), "{id} is also a current id");
        }
    }

    /// A section added after the change has no numbered id to keep.
    #[test]
    fn a_section_without_a_past_has_no_legacy_id() {
        assert_eq!(legacy_section_id("identity"), None);
    }
}
