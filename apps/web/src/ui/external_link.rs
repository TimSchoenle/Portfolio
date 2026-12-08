//! The anchor every off-site link goes through.

use dioxus::prelude::*;

/// Renders a link to `href` that opens in a new tab, or its content as plain text when `href` is
/// not an `http(s)` address.
///
/// `noopener` keeps the opened page from reaching back into this one through `window.opener`, and
/// `noreferrer` keeps this page's address out of its request. Both are spelled once here, so no
/// off-site link can drop either.
// Some of these addresses come from data, such as a dependency's declared repository, so the
// scheme is checked here rather than trusted: a `javascript:` or `data:` address renders as text.
#[component]
pub fn ExternalLink(href: String, class: Option<String>, children: Element) -> Element {
    if is_web_url(&href) {
        rsx! {
            a { href, class, target: "_blank", rel: "noopener noreferrer", {children} }
        }
    } else {
        rsx! {
            span { class, {children} }
        }
    }
}

/// Reports whether `href` is an absolute `http` or `https` address with something after the
/// scheme.
fn is_web_url(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    ["https://", "http://"].iter().any(|scheme| {
        lower
            .strip_prefix(scheme)
            .is_some_and(|rest| !rest.is_empty())
    })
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

    #[test]
    fn only_http_and_https_addresses_count_as_web_urls() {
        assert!(is_web_url("https://example.com"));
        assert!(is_web_url("HTTP://example.com/x"));
        assert!(!is_web_url("javascript:alert(1)"));
        assert!(!is_web_url("data:text/html,x"));
        assert!(!is_web_url(" https://example.com"));
        assert!(!is_web_url("https://"));
        assert!(!is_web_url("/relative"));
    }

    #[test]
    fn renders_any_other_address_as_text() {
        let html = render("en", || {
            rsx! {
                ExternalLink { href: "javascript:alert(1)", class: "repo", "repo" }
            }
        });
        assert_eq!(html, r#"<span class="repo">repo</span>"#);
    }
}
