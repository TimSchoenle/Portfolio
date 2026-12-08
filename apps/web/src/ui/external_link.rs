//! The anchor every off-site link goes through.

use dioxus::prelude::*;

/// Renders a link to `href` that opens in a new tab.
///
/// `noopener` keeps the opened page from reaching back into this one through `window.opener`, and
/// `noreferrer` keeps this page's address out of its request. Both are spelled once here, so no
/// off-site link can drop either.
#[component]
pub fn ExternalLink(href: String, class: Option<String>, children: Element) -> Element {
    rsx! {
        a { href, class, target: "_blank", rel: "noopener noreferrer", {children} }
    }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    use crate::ui::test_render::render;

    #[test]
    fn opens_in_a_new_tab_without_opener_or_referrer() {
        let html = render("en", || {
            rsx! {
                ExternalLink { href: "https://example.com", class: "btn", "Example" }
            }
        });
        assert_eq!(
            html,
            r#"<a href="https://example.com" class="btn" target="_blank" rel="noopener noreferrer">Example</a>"#
        );
    }

    #[test]
    fn omits_the_class_when_none_is_given() {
        let html = render(
            "en",
            || rsx! { ExternalLink { href: "https://example.com", "x" } },
        );
        assert!(!html.contains("class="), "{html}");
    }
}
