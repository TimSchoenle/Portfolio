//! Reveal-on-scroll wrapper from the v4 design.
//!
//! Renders visible by default so the server-side render and the no-JS view show
//! the content (good for SEO and progressive enhancement). After hydration,
//! blocks still below the fold are hidden and then fade/slide in when they
//! scroll into view. Blocks already on screen, and everything under reduced
//! motion, stay visible with no animation, so nothing above the fold flashes.

use dioxus::prelude::*;

/// Where a [`Reveal`] block is in its entrance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "web"), allow(dead_code))]
enum RevealPhase {
    /// Fully visible with no animation: the server render, the first client render, blocks on
    /// screen at mount, and everything under reduced motion.
    #[default]
    Visible,
    /// Hidden, waiting to scroll into view.
    Pre,
    /// Animating in.
    In,
}

impl RevealPhase {
    /// Returns the CSS class this phase adds to the block, empty for [`Visible`](Self::Visible).
    const fn class(self) -> &'static str {
        match self {
            Self::Visible => "",
            Self::Pre => "reveal-pre",
            Self::In => "reveal-in",
        }
    }
}

/// Wraps `children` so they fade in when scrolled to, `delay` milliseconds after the block
/// above them.
///
/// Stagger a row by giving each item a larger `delay`. Nothing is delayed on the server or under
/// reduced motion, where the children stay visible.
#[component]
pub fn Reveal(#[props(default = 0)] delay: u32, children: Element) -> Element {
    // Empty on the server and on the first client render (identical to the SSR
    // HTML, so hydration matches). The client may switch it to `reveal-pre`
    // (hidden) and then `reveal-in` (animating in) for below-the-fold blocks.
    let phase = use_signal(RevealPhase::default);

    // The observed DOM node, captured from `onmounted` (client only).
    #[cfg(feature = "web")]
    let mut el = use_signal(|| None::<web_sys::Element>);

    #[cfg(feature = "web")]
    {
        use crate::hooks::{
            SharedObserveGuard, element_in_view, observe_shared, prefers_reduced_motion,
        };
        use std::cell::RefCell;
        use std::rc::Rc;

        // Kept for the component's lifetime; the observer disconnects on drop.
        let guard: Rc<RefCell<Option<SharedObserveGuard>>> =
            use_hook(|| Rc::new(RefCell::new(None)));
        let mut phase = phase;

        use_effect(move || {
            let Some(el) = el() else { return };
            // Reduced motion or already on screen: leave fully visible, no
            // animation and (for above-the-fold blocks) no flash.
            if prefers_reduced_motion() || element_in_view(&el, 0.9) {
                return;
            }
            phase.set(RevealPhase::Pre);
            *guard.borrow_mut() = observe_shared(&el, move || {
                phase.set(RevealPhase::In);
            });
        });
    }

    rsx! {
        div {
            class: "reveal {phase().class()}",
            style: "transition-delay: {delay}ms",
            onmounted: move |e| {
                #[cfg(feature = "web")]
                {
                    use dioxus::web::WebEventExt;
                    if let Some(node) = e.try_as_web_event() {
                        el.set(Some(node));
                    }
                }
                #[cfg(not(feature = "web"))]
                let _ = e;
            },
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RevealPhase;

    #[test]
    fn the_default_phase_adds_no_class_so_ssr_html_is_unchanged() {
        assert_eq!(RevealPhase::default(), RevealPhase::Visible);
        assert_eq!(RevealPhase::Visible.class(), "");
        assert_eq!(RevealPhase::Pre.class(), "reveal-pre");
        assert_eq!(RevealPhase::In.class(), "reveal-in");
    }
}
