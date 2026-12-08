//! The heading every home-page section opens with.

use dioxus::prelude::*;

use crate::sections::legacy_section_id;

/// Renders the empty marker that keeps a section reachable by the numbered id it had before ids
/// became slugs, or nothing for a section that never had one.
///
/// A marker element, not a script that rewrites the hash, so an old `/#s4` link lands on the
/// section before hydration and without JavaScript. It sits inside the section's top padding, so
/// an old link scrolls the heading, not the section's edge, to just below the masthead.
#[component]
pub fn LegacyAnchor(slug: &'static str) -> Element {
    let Some(id) = legacy_section_id(slug) else {
        return rsx! {};
    };
    rsx! {
        span { id }
    }
}

/// Asserts that a rendered section carries its slug id and its own legacy id, once each, and no
/// other section's legacy id: the two are wired by hand at each call site.
#[cfg(all(test, feature = "server"))]
pub fn assert_section_anchors(html: &str, slug: &str) {
    use crate::sections::{LEGACY_IDS, section_id};

    assert_eq!(
        html.matches(&format!(r#"id="{}""#, section_id(slug)))
            .count(),
        1,
        "{slug}"
    );
    for (owner, id) in LEGACY_IDS {
        let expected = usize::from(owner == slug);
        assert_eq!(
            html.matches(&format!(r#"id="{id}""#)).count(),
            expected,
            "{slug}: {id}"
        );
    }
}

/// Renders a `grid-12` row: the mono section label and the title in the label column, the intro
/// sentence in the body column.
///
/// `num` is a whole rendered label such as `"§ 02 — about"`, from
/// [`crate::sections::section_label`].
#[component]
pub fn SectionHeader(num: String, title: String, intro: String) -> Element {
    rsx! {
        div { class: "section-header grid-12",
            div { class: "col-label",
                span { class: "mono text-muted", "{num}" }
                h2 { class: "section-title", "{title}" }
            }
            div { class: "col-body section-intro", "{intro}" }
        }
    }
}
