//! Site footer: identity, social/legal/meta columns, sign-off line.

use dioxus::prelude::*;
use portfolio_data::{CONFIG, display_url};

use terrace_legal_dioxus::legal_title;
use terrace_legal_model::LegalIndexEntry;

use crate::clock::current_year;
use crate::i18n::use_i18n;
use crate::legal::{SiteText, is_hosted, use_legal_entries};
use crate::routes::Route;
use crate::ui::external_link::ExternalLink;

/// Renders the footer, with the copyright year read from the clock at render time.
///
/// The legal column lists every document the operator published, in the configured order and
/// under the configured titles, followed by the site's license inventory and colophon.
#[component]
pub fn Footer() -> Element {
    let i18n = use_i18n().i18n;
    let t = move |k: &str| i18n.read().t(k);
    let lang = i18n.read().get_current_language().to_string();
    let legal = use_legal_entries(&lang);
    let text = SiteText::new(i18n);

    let url_display = display_url(CONFIG.url);
    let year = current_year();
    let identity = format!("{} · PORTFOLIO", CONFIG.full_name.to_uppercase());

    rsx! {
        footer { class: "site-footer",
            div { class: "footer-top",
                div {
                    span { class: "mono text-fg", "{identity}" }
                    div { class: "footer-tagline", {t("footer.credit")} }
                }
                div { class: "footer-cols",
                    div { class: "footer-col",
                        span { class: "mono text-muted", {t("footer.social")} }
                        ExternalLink { href: CONFIG.github, "GitHub" }
                        ExternalLink { href: CONFIG.linkedin, "LinkedIn" }
                        a { href: CONFIG.url, "{url_display}" }
                    }
                    div { class: "footer-col",
                        span { class: "mono text-muted", {t("footer.legal")} }
                        for entry in legal.iter() {
                            {legal_link(entry, &legal_title(&text, entry))}
                        }
                        Link { to: Route::Licenses {}, {t("footer.licenses")} }
                        ExternalLink { href: CONFIG.repository, {t("footer.colophon")} }
                    }
                    div { class: "footer-col",
                        span { class: "mono text-muted", {t("footer.meta")} }
                        span { "© {year} {CONFIG.full_name}" }
                        span { {t("common.country")} }
                        span { {t("footer.built")} }
                    }
                }
            }
            div { class: "footer-bottom",
                span { class: "mono text-muted", {t("footer.signoff")} }
            }
        }
    }
}

/// Renders one legal document's footer link: through the router for a document this site hosts,
/// and as a plain anchor for one hosted elsewhere.
fn legal_link(entry: &LegalIndexEntry, title: &str) -> Element {
    match entry.url.as_deref().filter(|_| !is_hosted(entry)) {
        Some(url) => rsx! {
            ExternalLink { key: "{entry.slug}", href: "{url}", "{title}" }
        },
        None => rsx! {
            Link { key: "{entry.slug}", to: Route::LegalDocument { slug: entry.slug.clone() }, "{title}" }
        },
    }
}
