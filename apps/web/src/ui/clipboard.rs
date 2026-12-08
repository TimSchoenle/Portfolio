//! Copying the contact address to the clipboard, shared by the contact section and the palette.
//!
//! Gated on the wasm target as well as the feature, like `crate::console`: `--all-features`
//! enables `web` in a native build, where every `web_sys` call panics.

use portfolio_data::CONFIG;

/// Copies the email address to the clipboard and reports whether it worked.
// `navigator.clipboard` is undefined outside a secure context and in browsers without the API,
// where calling `writeText` on it would throw through this future instead of failing it. A
// refused permission rejects the promise, which reads as `false` here rather than surfacing as an
// unhandled rejection.
pub(crate) async fn copy_email() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let clipboard = win.navigator().clipboard();
    if clipboard.is_undefined() {
        return false;
    }
    wasm_bindgen_futures::JsFuture::from(clipboard.write_text(CONFIG.email))
        .await
        .is_ok()
}
