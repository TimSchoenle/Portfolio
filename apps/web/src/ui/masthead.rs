//! Top masthead: logo, section nav, command-palette trigger, language toggle.

use dioxus::prelude::*;
use portfolio_data::CONFIG;

use crate::i18n::{switch_language, use_i18n};
use crate::routes::Route;
use crate::sections::{NAV_SECTIONS, section_id, section_num};
use portfolio_data::{SITE_LANGUAGES, next_language};

/// Navigates to a home-page section from anywhere in the app.
///
/// On the home page it scrolls there. Elsewhere it routes home first and scrolls once the target
/// section has mounted.
#[cfg(feature = "web")]
pub fn goto_section(on_home: bool, id: String) {
    if on_home {
        crate::hooks::scroll_to(&id);
    } else {
        navigator().push(Route::Home {});
        crate::hooks::scroll_to_soon(id);
    }
}

/// Reports whether a user agent string belongs to an Apple platform, whose keyboards have ⌘.
#[cfg(any(all(feature = "web", target_arch = "wasm32"), test))]
fn is_apple_platform(user_agent: &str) -> bool {
    ["Macintosh", "Mac OS X", "iPhone", "iPad"]
        .iter()
        .any(|marker| user_agent.contains(marker))
}

/// Returns the palette shortcut as an Apple keyboard spells it, or else the translated `ctrl`
/// spelling.
fn shortcut_hint(apple: bool, ctrl: impl FnOnce() -> String) -> String {
    if apple { "⌘K".to_owned() } else { ctrl() }
}

/// Renders the fixed top bar and raises `on_open_palette` when the palette trigger is clicked.
///
/// The Ctrl+K / ⌘K shortcut is a window listener in [`crate::routes`], which owns the palette's open
/// state, so this component never learns whether the palette is showing.
#[component]
pub fn Masthead(on_open_palette: EventHandler<()>) -> Element {
    let ctx = use_i18n();
    let i18n = ctx.i18n;
    let t = move |k: &str| i18n.read().t(k);

    let lang = i18n.read().get_current_language().to_string();
    let next_lang = next_language(&lang).code;

    // Mirror the active language onto <html lang> for a11y/SEO. Re-runs on
    // language change (reads the i18n signal); client-only.
    #[cfg(feature = "web")]
    use_effect(move || {
        let current = i18n.read().get_current_language().to_string();
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        {
            let _ = el.set_attribute("lang", &current);
        }
    });

    // Section links smooth-scroll (routing home first when off the home page)
    // rather than triggering a full navigation to `/#id`.
    #[cfg(feature = "web")]
    let on_home = matches!(use_route::<Route>(), Route::Home {});

    // The shortcut as this keyboard spells it. The server cannot know the platform, so it renders
    // the Mac spelling and the client corrects it after hydration. The other spelling is a
    // translation: German keyboards label the key "Strg".
    let apple = use_signal(|| true);
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    {
        let mut apple = apple;
        use_effect(move || {
            let on_apple = web_sys::window()
                .and_then(|w| w.navigator().user_agent().ok())
                .is_some_and(|agent| is_apple_platform(&agent));
            if !on_apple {
                apple.set(false);
            }
        });
    }
    let shortcut = shortcut_hint(apple(), || t("nav.shortcutCtrl"));

    let search_label = t("nav.search");
    let palette_title = t("nav.paletteTitle");
    let lang_aria = t("nav.languageToggle");

    rsx! {
        header { class: "masthead",
            div { class: "masthead-left",
                // On the home page the push changes no route, so the shell's reset (which runs
                // only on a real route change, see `RouteTracker`) leaves the scroll alone and the
                // logo scrolls to the top itself. Off the home page that reset does it.
                Link {
                    to: Route::Home {},
                    class: "logo-mark",
                    onclick: move |_| {
                        #[cfg(feature = "web")]
                        if on_home && let Some(win) = web_sys::window() {
                            win.scroll_to_with_x_and_y(0.0, 0.0);
                        }
                    },
                    img { class: "logo-img", src: "/favicon.svg", alt: "{CONFIG.full_name}", width: "28", height: "28" }
                }
            }

            nav { class: "masthead-nav",
                {NAV_SECTIONS.iter().map(|(slug, key)| {
                    let id = section_id(slug);
                    let num = section_num(slug);
                    let label = t(key);
                    rsx! {
                        a {
                            key: "{slug}",
                            href: "/#{id}",
                            onclick: move |e| {
                                #[cfg(feature = "web")]
                                {
                                    e.prevent_default();
                                    goto_section(on_home, section_id(slug));
                                }
                                #[cfg(not(feature = "web"))]
                                let _ = e;
                            },
                            span { class: "mono text-muted", "{num}" }
                            span { class: "mono text-fg ml-1.5", "{label}" }
                        }
                    }
                })}
            }

            div { class: "masthead-right",
                // The descriptions are hidden text, not `aria-label`s, so each button's accessible
                // name still starts with the words on it, which is what voice control matches.
                button {
                    class: "cmdk-trigger",
                    onclick: move |_| on_open_palette.call(()),
                    title: "{palette_title}",
                    span { class: "cmdk-key", "{shortcut}" }
                    span { class: "mono text-muted ml-2", "{search_label}" }
                    span { class: "sr-only", " {palette_title}" }
                }
                button {
                    class: "lang-toggle",
                    onclick: move |_| switch_language(&ctx, next_lang),
                    title: "{lang_aria}",
                    span { class: "mono",
                        for (i, language) in SITE_LANGUAGES.iter().enumerate() {
                            if i > 0 {
                                " · "
                            }
                            span {
                                class: if language.code == lang { "lang-on" } else { "lang-off" },
                                {language.code.to_uppercase()}
                            }
                        }
                    }
                    span { class: "sr-only", " {lang_aria}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_apple_platform, shortcut_hint};

    #[test]
    fn the_hint_spells_the_shortcut_for_the_keyboard() {
        assert_eq!(shortcut_hint(true, || "Strg K".to_owned()), "⌘K");
        assert_eq!(shortcut_hint(false, || "Strg K".to_owned()), "Strg K");
    }

    #[test]
    fn recognizes_apple_user_agents_only() {
        assert!(is_apple_platform(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15"
        ));
        assert!(is_apple_platform(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X)"
        ));
        assert!(!is_apple_platform(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"
        ));
        assert!(!is_apple_platform("Mozilla/5.0 (X11; Linux x86_64)"));
    }
}
