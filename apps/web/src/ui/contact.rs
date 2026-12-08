//! Contact section: a terminal block, the oversized email link, action buttons,
//! and the language-specific resume PDF with its SHA-256 fingerprint.
//!
//! The type-in animation, clipboard copy and scroll-trigger are client-only
//! enhancements re-added in the hydration phase; here the command renders in
//! full and the copy button gives immediate visual feedback.

use dioxus::prelude::*;
use portfolio_data::{CONFIG, display_url, language_or_default};

use crate::embedded::resume::load_resume_fingerprints;
use crate::i18n::use_i18n;
use crate::sections::{section_id, section_label};
use crate::ui::external_link::ExternalLink;
use crate::ui::reveal::Reveal;
use crate::ui::section_header::{LegacyAnchor, SectionHeader};

/// Renders the contact section, linking the resume for the language currently selected.
#[component]
pub fn Contact() -> Element {
    let i18n = use_i18n().i18n;
    let t = move |k: &str| i18n.read().t(k);
    let fingerprints = load_resume_fingerprints();

    let lang = i18n.read().get_current_language().to_string();
    let language = language_or_default(&lang);
    let resume_digest = fingerprints.as_ref().and_then(|f| {
        f.digest_for(&lang).map(|d| {
            let label = t("contact.fingerprintLabel").replace("{algorithm}", &f.algorithm);
            (label, d.to_string())
        })
    });

    let mailto = format!("mailto:{}", CONFIG.email);
    let (local, domain) = email_halves(CONFIG.email);
    let url_display = display_url(CONFIG.url);

    // The typed-in `ssh` command. Rendered in full on the server / no-JS view
    // and under reduced motion; on the client it is cleared while below the fold
    // and typed in, with jitter, once the section scrolls into view.
    let typed = use_signal(|| format!("ssh {}", CONFIG.email));

    #[cfg(feature = "web")]
    let mut section_el = use_signal(|| None::<web_sys::Element>);
    #[cfg(feature = "web")]
    use_type_in(typed, section_el);

    rsx! {
        section {
            id: section_id("contact"),
            class: "sec",
            onmounted: move |e| {
                #[cfg(feature = "web")]
                {
                    use dioxus::web::WebEventExt;
                    if let Some(node) = e.try_as_web_event() {
                        section_el.set(Some(node));
                    }
                }
                #[cfg(not(feature = "web"))]
                let _ = e;
            },
            LegacyAnchor { slug: "contact" }
            Reveal {
                SectionHeader {
                    num: section_label("contact"),
                    title: t("contact.title"),
                    intro: t("contact.intro"),
                }
            }

            div { class: "grid-12",
                div { class: "col-label" }
                div { class: "col-body",
                    Reveal { delay: 120,
                        Terminal { typed }
                    }

                    Reveal { delay: 200,
                        div { class: "contact-email-display",
                            span { class: "email-prefix text-accent", ">_" }
                            // Wraps after the `@` when it has to, not inside a word: each half is
                            // unbreakable and the `wbr` is the one break between them.
                            a { href: "{mailto}", class: "email-link",
                                span { class: "email-part", "{local}" }
                                wbr {}
                                span { class: "email-part", "{domain}" }
                            }
                        }
                    }

                    Reveal { delay: 260,
                        div { class: "contact-actions",
                            CopyEmailButton {
                                idle: t("contact.copy"),
                                copied: t("contact.copied"),
                                failed: t("contact.copyFailed"),
                            }
                            a { href: "{mailto}", class: "btn-outline",
                                span { class: "mono", {format!("{} →", t("contact.write"))} }
                            }
                            ExternalLink { href: CONFIG.github, class: "btn-outline",
                                span { class: "mono", "GitHub →" }
                            }
                            ExternalLink { href: CONFIG.linkedin, class: "btn-outline",
                                span { class: "mono", "LinkedIn →" }
                            }
                            ResumeDownload {
                                file: language.resume_file,
                                label: t(language.resume_label_key),
                                digest: resume_digest,
                                note: t("contact.fingerprintNote"),
                            }
                            ExternalLink { href: CONFIG.url, class: "btn-outline",
                                span { class: "mono", "{url_display} ↗" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Renders the terminal window showing the `ssh` command as typed so far.
#[component]
fn Terminal(typed: Signal<String>) -> Element {
    rsx! {
        div { class: "terminal-block",
            div { class: "terminal-head",
                span { class: "term-dots",
                    span {}
                    span {}
                    span {}
                }
                span { class: "mono text-muted", "~/contact — zsh" }
                span {}
            }
            div { class: "terminal-body",
                div { class: "term-line",
                    span { class: "term-prompt", "$" }
                    span { class: "term-cmd",
                        "{typed}"
                        span { class: "term-cursor", "▊" }
                    }
                }
                div { class: "term-output",
                    span { class: "mono text-muted", "connecting…" }
                    span { class: "mono text-accent ml-3", "ok" }
                }
            }
        }
    }
}

// The clipboard code below is gated on the wasm target as well as the feature, like
// `crate::console`: `--all-features` enables `web` in a native build, where every `web_sys` call
// panics.

/// How long the outcome of a copy stays on the button before it reads "copy" again.
#[cfg(all(feature = "web", target_arch = "wasm32"))]
const COPY_FEEDBACK_MS: u32 = 2400;

/// Renders the button that copies the email address and reports, for a moment afterwards,
/// whether the copy worked: `idle` is its resting label, `copied` and `failed` the two outcomes.
///
/// The label is a polite live region, so a screen reader announces the outcome too.
// The clipboard can refuse: no permission, an insecure context, a browser without the API. The
// outcome is read from the promise rather than assumed, so a refusal says so instead of claiming
// the address was copied.
#[component]
fn CopyEmailButton(idle: String, copied: String, failed: String) -> Element {
    // The outcome of the last copy while it is on show: `None` at rest, then whether it worked.
    let outcome = use_signal(|| None::<bool>);
    let label = copy_label(outcome(), idle, copied, failed);
    // Counts clicks, so the timer of an earlier copy does not clear the outcome of a later one.
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    let attempts = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(0u32)));
    rsx! {
        button {
            r#type: "button",
            class: "btn-accent",
            onclick: move |_| {
                #[cfg(all(feature = "web", target_arch = "wasm32"))]
                {
                    let mut outcome = outcome;
                    let attempt = attempts.get().wrapping_add(1);
                    attempts.set(attempt);
                    let attempts = attempts.clone();
                    // `spawn`, not `spawn_local`: the handler runs in this component's scope, so
                    // the task is dropped with the button rather than setting `outcome` after
                    // the section has unmounted.
                    spawn(async move {
                        // Clipboard writes need not settle in click order, so a result or a
                        // timer from an earlier click must not replace a later one's.
                        let worked = crate::ui::clipboard::copy_email().await;
                        if attempts.get() != attempt {
                            return;
                        }
                        outcome.set(Some(worked));
                        gloo_timers::future::TimeoutFuture::new(COPY_FEEDBACK_MS).await;
                        if attempts.get() == attempt {
                            outcome.set(None);
                        }
                    });
                }
            },
            span { class: "mono", "aria-live": "polite", "{label}" }
        }
    }
}

/// Splits an address into the part up to and including the `@` and the domain after it.
///
/// An address without an `@` is one half, with an empty domain.
fn email_halves(email: &str) -> (&str, &str) {
    match email.find('@') {
        Some(at) => email.split_at(at + 1),
        None => (email, ""),
    }
}

/// Picks the copy button's label: `idle` at rest, then `copied` or `failed` for the last outcome.
fn copy_label(outcome: Option<bool>, idle: String, copied: String, failed: String) -> String {
    match outcome {
        None => idle,
        Some(true) => copied,
        Some(false) => failed,
    }
}

/// Renders the resume download link, with a button that shows the PDF's fingerprint when one was
/// published.
///
/// `digest` is the fingerprint's label and its hex digest; `None` hides the button.
#[component]
fn ResumeDownload(
    file: &'static str,
    label: String,
    digest: Option<(String, String)>,
    note: String,
) -> Element {
    let mut show_fingerprint = use_signal(|| false);
    let fingerprint_open = show_fingerprint();
    rsx! {
        div { class: "resume-btn-group",
            a {
                href: "/resume/{file}",
                target: "_blank",
                rel: "noopener",
                class: "btn-outline resume-dl",
                span { class: "mono", "{label} ↓" }
            }
            if let Some((fingerprint_label, digest)) = digest {
                button {
                    r#type: "button",
                    class: "resume-info-btn",
                    "aria-label": "{fingerprint_label}",
                    "aria-expanded": "{fingerprint_open}",
                    title: "{fingerprint_label}",
                    onclick: move |e| {
                        e.prevent_default();
                        e.stop_propagation();
                        let cur = show_fingerprint();
                        show_fingerprint.set(!cur);
                    },
                    span { class: "mono", "ⓘ" }
                }
                if show_fingerprint() {
                    div { class: "fp-popup",
                        span { class: "mono text-muted", "{fingerprint_label}" }
                        div { class: "fp-row", title: "{digest}",
                            span { class: "text-fg/80 shrink-0", "{file}" }
                            span { class: "fp-digest", "{digest}" }
                        }
                        span { class: "text-muted text-[11.5px]", {note} }
                    }
                }
            }
        }
    }
}

/// Types `typed` in once the section scrolls into view.
///
/// Leaves the full command in place when the section is already on screen or the visitor
/// prefers reduced motion. Otherwise clears it while it is below the fold, and types it back in,
/// with jitter, on the first intersection.
#[cfg(feature = "web")]
fn use_type_in(typed: Signal<String>, section_el: Signal<Option<web_sys::Element>>) {
    use crate::hooks::{InViewGuard, element_in_view, observe_once, prefers_reduced_motion};
    use dioxus::core::{Runtime, current_scope_id};
    use std::cell::RefCell;
    use std::rc::Rc;

    let guard: Rc<RefCell<Option<InViewGuard>>> = use_hook(|| Rc::new(RefCell::new(None)));
    let full_command = use_hook(|| typed.peek().clone());
    // The observer calls back from outside the Dioxus runtime, where a bare `spawn` has no scope
    // to attach to. The runtime and this component's scope are captured here so the typing task
    // is spawned into the component: owned by it, the task is dropped when the section unmounts
    // instead of writing to a signal that no longer exists. `in_scope` needs that scope alive
    // whenever the callback runs, which `guard` ensures: it is a hook of this component, and its
    // drop disconnects the observer, so the callback cannot fire after unmount. Keep the guard
    // here; moved elsewhere, a late callback would panic on the missing scope.
    let runtime = use_hook(Runtime::current);
    let scope = current_scope_id();
    let mut typed = typed;
    use_effect(move || {
        let Some(el) = section_el() else { return };
        // Already on screen or reduced motion: keep the full command.
        if prefers_reduced_motion() || element_in_view(&el, 0.9) {
            return;
        }
        // Below the fold: clear now (unseen), type in on intersection.
        typed.set(String::new());
        let full_command = full_command.clone();
        let runtime = Rc::clone(&runtime);
        *guard.borrow_mut() = observe_once(&el, 0.3, move || {
            let target: Vec<char> = full_command.chars().collect();
            let mut typed = typed;
            runtime.in_scope(scope, || {
                spawn(async move {
                    for i in 0..=target.len() {
                        typed.set(target[..i].iter().collect());
                        // `random()` is in [0, 1), so the product is a whole number in 0..40.
                        #[expect(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            reason = "bounded to 0..40 by construction"
                        )]
                        let jitter = (js_sys::Math::random() * 40.0) as u32;
                        gloo_timers::future::TimeoutFuture::new(40 + jitter).await;
                    }
                });
            });
        });
    });
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    use crate::ui::test_render::{render, text};

    #[test]
    fn the_address_splits_after_the_at_sign() {
        assert_eq!(
            email_halves("contact@tim-schoenle.de"),
            ("contact@", "tim-schoenle.de")
        );
        assert_eq!(email_halves("no-at-sign"), ("no-at-sign", ""));
    }

    /// The split is markup only: the link reads, and copies, as the whole address.
    #[test]
    fn the_displayed_address_wraps_only_after_the_at_sign() {
        let html = render("en", || rsx! { Contact {} });
        crate::ui::section_header::assert_section_anchors(&html, "contact");
        let (local, domain) = email_halves(CONFIG.email);
        assert!(html.contains(&format!(
            r#"<span class="email-part">{local}</span><wbr/><span class="email-part">{domain}</span>"#
        )), "{html}");
    }

    #[test]
    fn the_copy_button_names_each_outcome() {
        let label = |outcome| {
            copy_label(
                outcome,
                "copy".to_owned(),
                "copied".to_owned(),
                "failed".to_owned(),
            )
        };
        assert_eq!(label(None), "copy");
        assert_eq!(label(Some(true)), "copied");
        assert_eq!(label(Some(false)), "failed");
    }

    /// The button rests on "copy", inside the live region that announces the outcome later.
    #[test]
    fn the_copy_button_starts_idle_in_a_live_region() {
        let html = render("en", || rsx! { Contact {} });
        let idle = text("en", "contact.copy");
        assert!(
            html.contains(&format!(
                r#"<span class="mono" aria-live="polite">{idle}</span>"#
            )),
            "{html}"
        );
    }

    #[test]
    fn links_the_address_and_types_the_full_command_on_the_server() {
        let html = render("en", || rsx! { Contact {} });
        assert!(html.contains(&format!(r#"id="{}""#, section_id("contact"))));
        assert!(html.contains(&format!(r#"href="mailto:{}""#, CONFIG.email)));
        // The server sends the finished command; only the client animates it.
        assert!(html.contains(&format!("ssh {}", CONFIG.email)));
        assert!(html.contains(&text("en", "contact.copy")));
    }

    #[test]
    fn links_the_resume_in_the_language_shown() {
        for lang in ["en", "de"] {
            let html = render(lang, || rsx! { Contact {} });
            let file = language_or_default(lang).resume_file;
            assert!(
                html.contains(&format!(r#"href="/resume/{file}""#)),
                "{lang}"
            );
            assert!(html.contains(&text(lang, "contact.title")), "{lang}");
        }
    }

    #[test]
    fn shows_the_bare_host_of_the_site_url() {
        let html = render("en", || rsx! { Contact {} });
        assert!(html.contains(&format!("{} ↗", display_url(CONFIG.url))));
    }

    #[test]
    fn offers_the_fingerprint_closed_when_one_was_published() {
        let html = render("en", || {
            rsx! {
                ResumeDownload {
                    file: "resume.pdf",
                    label: "Resume".to_owned(),
                    digest: Some(("SHA-256 fingerprint".to_owned(), "00ff".to_owned())),
                    note: "Compare it.".to_owned(),
                }
            }
        });
        assert!(html.contains(r#"href="/resume/resume.pdf""#));
        assert!(html.contains(r#"aria-label="SHA-256 fingerprint""#));
        assert!(html.contains(r#"aria-expanded="false""#));
        // The digest itself waits behind the button.
        assert!(!html.contains("fp-popup"));
    }

    #[test]
    fn omits_the_fingerprint_button_when_none_was_published() {
        let html = render("en", || {
            rsx! {
                ResumeDownload {
                    file: "resume.pdf",
                    label: "Resume".to_owned(),
                    digest: None,
                    note: "Compare it.".to_owned(),
                }
            }
        });
        assert!(html.contains("resume-dl"));
        assert!(!html.contains("resume-info-btn"));
    }
}
