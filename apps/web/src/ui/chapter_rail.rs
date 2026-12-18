//! Fixed left-hand chapter rail: roman-numeral dots that reveal the section name.
//!
//! Which chapter is active is scroll position, so the server has no answer for it and renders
//! the first one active. The client takes over after hydration.

use dioxus::prelude::*;

use crate::i18n::use_t;
use crate::sections::{SECTIONS, chapter_id, chapter_label};

/// The viewport narrowed to a 1% band at the 35% line, which the section under that line overlaps.
#[cfg(feature = "web")]
const ACTIVE_BAND: &str = "-35% 0px -64% 0px";

/// Renders the rail, whose dots are plain `#id` anchors that navigate without JavaScript.
#[component]
pub fn ChapterRail() -> Element {
    let t = use_t();
    // First chapter active on the server / no-JS; the client tracks the real
    // active section on scroll.
    let active = use_signal(|| 0usize);

    #[cfg(feature = "web")]
    {
        use crate::hooks::{InViewGuard, observe_band};
        use std::cell::RefCell;
        use std::rc::Rc;

        let mut active = active;
        // The browser reports when a section crosses the 35% line, so scrolling reads no layout.
        // The observer also reports the section under the line when it starts, which sets the
        // initial chapter. The signal is written only when the chapter changes.
        let guard: Rc<RefCell<Option<InViewGuard>>> = use_hook(|| Rc::new(RefCell::new(None)));
        use_effect(move || {
            let ids: Vec<String> = SECTIONS.iter().map(|(slug, _)| chapter_id(slug)).collect();
            *guard.borrow_mut() = observe_band(&ids, ACTIVE_BAND, move |i| {
                if *active.peek() != i {
                    active.set(i);
                }
            });
        });
    }

    let active = active();
    let rail_label = t("nav.sectionNav");
    rsx! {
        nav { class: "chapter-rail", "aria-label": "{rail_label}",
            {SECTIONS.iter().enumerate().map(|(i, (slug, key))| {
                let id = chapter_id(slug);
                let label = chapter_label(slug);
                let name = t(key);
                let cls = if i == active { "chapter-dot active" } else { "chapter-dot" };
                rsx! {
                    a { key: "{slug}", href: "#{id}", class: "{cls}", title: "{name}",
                        span { class: "chapter-label", "{label}" }
                        span { class: "chapter-name", "{name}" }
                    }
                }
            })}
        }
    }
}
