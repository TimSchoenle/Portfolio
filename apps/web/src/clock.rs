//! Reading the wall clock, which the two build targets do differently.
//!
//! The "current date" is read from the JS `Date` on the wasm client and from the
//! system clock (`time`) on the server. The two use different zones (the client
//! reports local time, the server UTC), so around midnight, and for a few hours
//! either side of New Year, they can disagree by a day or a year. Only the
//! footer's copyright year, the hero's "years of experience" and the duration
//! badges of ongoing roles are derived from them. All are cosmetic, and the worst
//! case is that a freshly hydrated page corrects itself by one. Anything where the
//! exact date matters must not be built on these.

// Each `web` branch is gated on the wasm target as well as the feature, like `crate::console`:
// `--all-features` enables `web` in a native build, where every `js_sys` call panics.

/// Returns the current calendar year, such as `2026`.
pub fn current_year() -> i32 {
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    {
        i32::try_from(js_sys::Date::new_0().get_full_year()).unwrap_or(i32::MAX)
    }
    #[cfg(all(not(all(feature = "web", target_arch = "wasm32")), feature = "server"))]
    {
        time::OffsetDateTime::now_utc().year()
    }
    #[cfg(not(any(all(feature = "web", target_arch = "wasm32"), feature = "server")))]
    {
        2026
    }
}

/// Returns the current calendar month, `1..=12`.
pub fn current_month() -> u8 {
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    {
        u8::try_from(js_sys::Date::new_0().get_month()).map_or(1, |month| month + 1)
    }
    #[cfg(all(not(all(feature = "web", target_arch = "wasm32")), feature = "server"))]
    {
        u8::from(time::OffsetDateTime::now_utc().month())
    }
    #[cfg(not(any(all(feature = "web", target_arch = "wasm32"), feature = "server")))]
    {
        1
    }
}
