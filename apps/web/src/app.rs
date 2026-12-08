//! Root component: the i18n provider wrapping the router, plus the document
//! head shared across routes.

use dioxus::prelude::*;
use i18nrs::dioxus::I18nProvider;
use portfolio_data::{
    CONFIG, LANG_STORAGE_KEY, OG_IMAGE_FILE, OG_IMAGE_SIZE, SITE_LANGUAGES, document_title,
    language_or_default,
};

use crate::i18n::{use_i18n, use_t};
use crate::routes::Route;

/// The web font faces the first paint uses, which the head preloads: the hero name, the largest
/// contentful element on the page, and the monospace labels in the masthead and chapter rail.
///
/// The paths must match `assets/fonts.css` and the embedded table in `server::assets`.
// `fonts.css` is a separate stylesheet, so without a hint the browser cannot discover these
// faces until it has fetched and parsed it: HTML, then CSS, then font, three round trips deep.
// `font-display: swap` keeps the page readable throughout; the preload shortens the swap.
// Only these two: every other face is below the fold or in a weight the first screen never
// reaches, and a preload the page does not consume within a few seconds is bandwidth taken from
// the wasm bundle and a console warning besides.
const PRELOADED_FONTS: [&str; 2] = [
    "/fonts/space-grotesk-latin-700-normal.woff2",
    "/fonts/jetbrains-mono-latin-400-normal.woff2",
];

/// Provides the i18n context and the parsed repository listing, then renders the router.
///
/// Every component that calls [`crate::i18n::use_i18n`] or reads
/// [`crate::embedded::repos::ReposState`] out of context has to sit under this one.
#[component]
pub fn App() -> Element {
    let translations = SITE_LANGUAGES
        .iter()
        .map(|language| (language.code, language.translations))
        .collect();

    // The embedded repo list, parsed once and shared with the projects section
    // and the command palette. Identical on the server and client, so it
    // hydrates without a mismatch.
    use_context_provider(crate::embedded::repos::load_repos);

    // Initial language. On the server it is negotiated from the request (cookie
    // / Accept-Language) and written back as a cookie; on the client it is read
    // synchronously from that same `lang` cookie, so SSR and hydration agree
    // without any server round-trip.
    let default_language: String = {
        #[cfg(any(feature = "server", feature = "web"))]
        {
            crate::i18n::detect_locale()
        }
        #[cfg(not(any(feature = "server", feature = "web")))]
        {
            portfolio_data::DEFAULT_LANGUAGE.code.to_owned()
        }
    };

    // i18nrs starts the client in whatever language its storage key holds, ahead of
    // `default_language`, so a language stored by an earlier visit would override the one the
    // server rendered and tear the page in two. Writing the detected language there first, before
    // the provider below reads it, keeps one source of truth: the page's own `<html lang>`.
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    {
        let language = default_language.clone();
        use_hook(move || store_language(&language));
    }

    rsx! {
        // Declared before the stylesheets so the browser meets them as early in
        // the document as this component can put them.
        for href in PRELOADED_FONTS {
            document::Link {
                key: "{href}",
                rel: "preload",
                r#as: "font",
                r#type: "font/woff2",
                href,
                // Fonts are fetched in CORS mode even from their own origin, so
                // a preload without this is a second, separate request rather
                // than a warm cache entry for the one the stylesheet makes.
                crossorigin: "anonymous",
            }
        }

        document::Stylesheet { href: asset!("/assets/tailwind.css") }
        document::Stylesheet { href: asset!("/assets/fonts.css") }
        // Stable path served by the server (see server::assets), matching the
        // masthead logo and the web manifest icon.
        document::Link { rel: "icon", r#type: "image/svg+xml", href: "/favicon.svg" }
        // Served by `server::seo`; without this link no browser ever finds it.
        document::Link { rel: "manifest", href: "/site.webmanifest" }
        document::Link { rel: "apple-touch-icon", href: "/apple-touch-icon.png" }

        I18nProvider {
            translations: translations,
            default_language: default_language,
            storage_name: LANG_STORAGE_KEY.to_string(),
            SiteHead {}
            Router::<Route> {}
        }
    }
}

/// Renders the site-wide, route-independent `<head>` metadata in the page's language.
///
/// It renders on the server, so crawlers and link unfurlers see it in the initial HTML, and on the
/// client, where hydration re-applies it. The per-page `<title>` and `rel="canonical"` live with
/// each page.
///
/// The values are fixed at mount, in the language the server rendered: `document::Meta` writes its
/// element once and ignores later props, so following a client-side language switch would leave
/// a head that is half one language and half the other. Only crawlers and unfurlers read these
/// tags, and they read the server's HTML.
// The title and description are the translated forms of `CONFIG.title` and `CONFIG.description`:
// a German page whose preview card is English reads as a page that was never translated.
#[component]
fn SiteHead() -> Element {
    let t = use_t();
    let i18n = use_i18n().i18n;
    let (lang, title, description) = use_hook(move || {
        (
            i18n.read().get_current_language().to_string(),
            document_title(&t("common.jobTitle")),
            t("meta.description"),
        )
    });
    let keywords = CONFIG.keywords.join(", ");
    // The generated 1200×630 card, not the favicon: every consumer of these tags
    // — Facebook, LinkedIn, Slack, X — refuses SVG, so pointing at one produced a
    // tag that was well-formed and showed nothing anywhere. Absolute, because a
    // relative `og:image` is not resolved by most of them.
    let image = format!("{}/{}", CONFIG.url, OG_IMAGE_FILE);
    let (image_width, image_height) = OG_IMAGE_SIZE;
    let og_locale = language_or_default(&lang).og_locale;
    let alternate_locales = alternate_locales(og_locale);

    rsx! {
        // Core description / indexing hints.
        Meta { name: "description", content: description.clone() }
        Meta { name: "keywords", content: keywords }
        Meta { name: "author", content: CONFIG.full_name }
        Meta { name: "theme-color", content: "#0a0d14" }

        // Open Graph (Facebook, LinkedIn, Slack, …).
        Meta { property: "og:type", content: "website" }
        Meta { property: "og:site_name", content: CONFIG.full_name }
        Meta { property: "og:title", content: title.clone() }
        Meta { property: "og:description", content: description.clone() }
        Meta { property: "og:url", content: CONFIG.url }
        Meta { property: "og:image", content: image.clone() }
        // Declared so a consumer can reserve the space before the bytes arrive;
        // both come from the constant the generator renders to.
        Meta { property: "og:image:width", content: image_width.to_string() }
        Meta { property: "og:image:height", content: image_height.to_string() }
        Meta { property: "og:image:alt", content: title.clone() }
        Meta { property: "og:image:type", content: "image/png" }
        Meta { property: "og:locale", content: og_locale }
        for locale in alternate_locales {
            Meta { key: "{locale}", property: "og:locale:alternate", content: locale }
        }

        // Twitter / X card. `summary_large_image` rather than `summary`: the card
        // is the 1.91:1 shape that variant expects, and the small variant would
        // crop it to a square thumbnail.
        Meta { name: "twitter:card", content: "summary_large_image" }
        Meta { name: "twitter:title", content: title.clone() }
        Meta { name: "twitter:description", content: description }
        Meta { name: "twitter:image", content: image }
        Meta { name: "twitter:image:alt", content: title }
    }
}

/// Writes `code` under the storage key the i18n provider reads its starting language from.
#[cfg(all(feature = "web", target_arch = "wasm32"))]
fn store_language(code: &str) {
    let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
    if let Some(storage) = storage {
        // A browser that refuses storage (private mode, a full quota) has nothing stored to
        // override the page, so there is nothing to correct.
        let _ = storage.set_item(LANG_STORAGE_KEY, code);
    }
}

/// Returns the `og:locale` of every site language but `current`, for `og:locale:alternate`.
fn alternate_locales(current: &str) -> impl Iterator<Item = &'static str> + '_ {
    SITE_LANGUAGES
        .iter()
        .map(|language| language.og_locale)
        .filter(move |locale| *locale != current)
}

#[cfg(test)]
mod tests {
    use super::alternate_locales;

    #[test]
    fn the_alternates_are_every_other_language() {
        assert_eq!(alternate_locales("de_DE").collect::<Vec<_>>(), ["en_US"]);
        assert_eq!(alternate_locales("en_US").collect::<Vec<_>>(), ["de_DE"]);
    }
}
