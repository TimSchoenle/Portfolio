//! Application routes and the shared layout shell.

use dioxus::prelude::*;
use terrace_legal_dioxus::{LegalProvider, Shared, SharedTransport};

use crate::embedded::repos::ReposState;
use crate::i18n::use_i18n;
use crate::legal::{LegalIndexes, SiteRouting, SiteSkin, SiteText, SiteTransport, legal_indexes};
use crate::ui::footer::Footer;
use crate::ui::masthead::Masthead;
use crate::ui::palette::CommandPalette;

pub use route::Route;

/// Holds only the `Route` enum, so that the lint exception below covers the code `Routable`
/// derives and nothing written by hand.
// Rust 1.100 reports the derive's error mapping for the catch-all route as an unreachable call:
// `Vec<String>` parses from segments with `Infallible` as its error, so that arm can never run.
// The code belongs to `dioxus-router-macro` 0.7.10 and cannot be changed from here.
#[allow(
    unreachable_code,
    reason = "dioxus-router-macro maps the catch-all's Infallible parse error"
)]
mod route {
    use dioxus::prelude::*;

    use super::Shell;
    use crate::pages::{Home, LegalDocument, Licenses, NotFound};

    /// The site's routes, each wrapped in the `Shell` layout, with a trailing catch-all for the 404 page.
    #[derive(Routable, Clone, PartialEq)]
    pub enum Route {
        #[layout(Shell)]
        #[route("/")]
        Home {},
        /// A hosted legal document.
        ///
        /// Which slugs exist is configuration, so an unknown one renders the 404 page from inside the
        /// route instead of being refused by the router.
        #[route("/legal/:slug")]
        LegalDocument { slug: String },
        #[route("/licenses")]
        Licenses {},
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
    }
}

/// Remembers the last route the shell rendered, to tell a navigation to another page from a
/// change of the URL's fragment alone.
// Kept apart from the effect so the decision is testable without a browser, like `FrameSlot` in
// `hooks.rs`.
#[cfg(any(feature = "web", test))]
struct RouteTracker<R>(std::cell::RefCell<Option<R>>);

#[cfg(any(feature = "web", test))]
impl<R> Default for RouteTracker<R> {
    fn default() -> Self {
        Self(std::cell::RefCell::new(None))
    }
}

#[cfg(any(feature = "web", test))]
impl<R: PartialEq> RouteTracker<R> {
    /// Records `route` and reports whether it differs from the one recorded before.
    ///
    /// The first route is hydration rather than a navigation, so it reports `false`: the browser
    /// has already placed the page where the URL asked (a `#experience` deep link, or the position
    /// restored after a reload).
    fn changed(&self, route: R) -> bool {
        match self.0.replace(Some(route)) {
            None => false,
            Some(previous) => self.0.borrow().as_ref() != Some(&previous),
        }
    }
}

/// The id of the `<main>` landmark every page renders into, which the skip link targets.
const CONTENT_ID: &str = "content";

/// Renders the chrome around every page: the masthead, the routed page content, the footer and,
/// on the client, the command palette.
///
/// It also resolves the legal index and shares it as context and through [`LegalProvider`],
/// because the footer on every page links each published document.
// Those links have to be in the server render: an imprint a reader without JavaScript cannot
// reach is not "easily recognizable, directly accessible" (§ 5 DDG). The fetch has no reactive
// input, so it suspends once, on the server, and hydrates from the payload.
#[component]
fn Shell() -> Element {
    let mut palette_open = use_signal(|| false);
    let repos = use_context::<ReposState>();
    let i18n = use_i18n().i18n;

    let indexes = use_server_future(legal_indexes)?;
    // A failed fetch is only possible on the client, after hydration already had the answer;
    // an empty index then degrades to a footer without legal links rather than a broken shell.
    let indexes: LegalIndexes = indexes
        .read()
        .as_ref()
        .and_then(|result| result.as_ref().ok())
        .cloned()
        .unwrap_or(LegalIndexes::default());
    use_context_provider(|| indexes.clone());

    // Created once: the provider reads its handles on first render and compares them by
    // identity afterwards.
    let transport = use_hook(|| SharedTransport::new(SiteTransport::new(indexes.clone())));
    let text = use_hook(|| Shared::<dyn terrace_legal_dioxus::LegalText>::new(SiteText::new(i18n)));
    let routing = use_hook(|| Shared::<dyn terrace_legal_dioxus::LegalRouting>::new(SiteRouting));
    let skin = use_hook(|| Shared::<dyn terrace_legal_dioxus::LegalSkin>::new(SiteSkin));
    let language = use_memo(move || i18n.read().get_current_language().to_string());

    #[cfg(feature = "web")]
    {
        use crate::hooks::{ListenerGuard, add_window_listener};
        use std::cell::RefCell;
        use std::rc::Rc;
        use web_sys::wasm_bindgen::JsCast;

        // Global ⌘K / Ctrl+K toggles the palette; Escape closes it. The handler
        // reads the live open-state through the captured signal.
        let mut palette_open = palette_open;
        let _keys: Rc<RefCell<Option<ListenerGuard>>> = use_hook(|| {
            Rc::new(RefCell::new(add_window_listener(
                "keydown",
                false,
                move |e| {
                    let Some(key) = e.dyn_ref::<web_sys::KeyboardEvent>() else {
                        return;
                    };
                    if (key.meta_key() || key.ctrl_key()) && key.key() == "k" {
                        key.prevent_default();
                        let open = palette_open();
                        palette_open.set(!open);
                    } else if key.key() == "Escape" {
                        palette_open.set(false);
                    }
                },
            )))
        });

        // Reset scroll to the top on every route change (an SPA keeps the old
        // position otherwise). Reading `current()` subscribes this effect to
        // navigations, so it re-runs whenever the history entry changes.
        //
        // Only when the route itself differs: following an in-page `#section` anchor (the
        // chapter rail, the hero's scroll cue) also re-runs the effect with the same `Home`
        // route, and a reset there cut the anchor's smooth scroll short and sent the page up.
        let router = router();
        let last_route: Rc<RouteTracker<Route>> = use_hook(|| Rc::new(RouteTracker::default()));
        use_effect(move || {
            if !last_route.changed(router.current()) {
                return;
            }
            if let Some(win) = web_sys::window() {
                win.scroll_to_with_x_and_y(0.0, 0.0);
            }
        });
    }

    rsx! {
        LegalProvider {
            transport,
            text,
            routing,
            skin,
            language,
            div { class: "site",
                // First in tab order, so a keyboard reader can pass the masthead in one step.
                a { class: "skip-link", href: "#{CONTENT_ID}", {i18n.read().t("nav.skipToContent")} }
                Masthead { on_open_palette: move |()| palette_open.set(true) }
                // `tabindex` lets the skip link move focus here, not only the scroll position.
                // Not `main` as the id: Dioxus mounts the whole app into `<div id="main">`.
                main { id: CONTENT_ID, tabindex: "-1", class: "site-content",
                    Outlet::<Route> {}
                }
                Footer {}
                if palette_open() {
                    CommandPalette {
                        repos: repos.clone(),
                        on_close: move |()| palette_open.set(false),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Route, RouteTracker};

    /// Hydration is not a navigation: resetting the scroll there would lose a deep link.
    #[test]
    fn the_first_route_is_not_a_change() {
        let tracker = RouteTracker::default();
        assert!(!tracker.changed("home"));
    }

    /// Following a `#section` anchor re-emits the same route, which must not reset the scroll.
    #[test]
    fn the_same_route_again_is_not_a_change() {
        let tracker = RouteTracker::default();
        tracker.changed("home");
        assert!(!tracker.changed("home"));
        assert!(!tracker.changed("home"));
    }

    #[test]
    fn another_route_is_a_change_and_becomes_the_last() {
        let tracker = RouteTracker::default();
        tracker.changed("home");
        assert!(tracker.changed("licenses"));
        assert!(!tracker.changed("licenses"));
        assert!(tracker.changed("home"));
    }

    /// Two legal documents are two pages, even though the variant is the same.
    #[test]
    fn a_route_with_other_parameters_is_a_change() {
        let tracker = RouteTracker::default();
        tracker.changed(Route::LegalDocument {
            slug: "imprint".to_owned(),
        });
        assert!(tracker.changed(Route::LegalDocument {
            slug: "privacy".to_owned()
        }));
        assert!(!tracker.changed(Route::LegalDocument {
            slug: "privacy".to_owned()
        }));
    }
}
