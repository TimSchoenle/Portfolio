//! Optional Sentry error reporting and performance tracing.
//!
//! Off unless `sentry.enabled` is set, and then only with a DSN. [`SentryConfig::validate`]
//! refuses the combination without one before this module is reached, because a client that
//! reports nowhere produces an empty dashboard that looks exactly like a site with no errors.
//!
//! Three sinks, all fed from the one client [`init`] installs:
//!
//! - **`tracing`**: [`tracing_layer`] turns records into issues and breadcrumbs, under the two
//!   thresholds in [`SentryConfig`].
//! - **panics**: the SDK's own hook, added by `sentry::init`. A panic in a handler unwinds that
//!   request's task and leaves the process serving every other request, so without the hook it is
//!   invisible: no 500 is logged, and the reader sees a dropped connection.
//! - **HTTP**: [`http_layers`], mounted by [`super::router`].
//!
//! # This module owns the log subscriber, but only while Sentry is on
//!
//! A Sentry layer has to be a layer *of* the subscriber, and the serve loop (`dioxus::serve` in
//! development, `super::serve_until_signalled` in release) installs one through
//! `dioxus_logger::initialize_default`, which cannot be extended afterwards. It can, however, be
//! declined: it returns early when `tracing::dispatcher::has_been_set()`, so installing this
//! module's subscriber before the serve loop starts is the whole of the handover. [`init`] builds a
//! subscriber that keeps the framework's contract (`RUST_LOG`, the same default verbosity, the
//! same `hyper_util` mute) and adds the Sentry layer to it.
//!
//! With Sentry off, nothing here is constructed and the framework's subscriber stands exactly as
//! before. That asymmetry is deliberate: the default path must not change behavior to make an
//! opt-in feature possible.
//!
//! One visible difference on the opted-in path, and only in development: `dioxus_logger` drops
//! timestamps and targets when it detects that it is running under `dx`, and this does not,
//! because the detection lives in `dioxus-cli-config`, a crate the `server` feature does not
//! pull in and not one worth pulling in for the width of a log line.

use core::fmt;

use portfolio_config::{SentryConfig, SentryLevel};
use sentry::integrations::tracing::{BreadcrumbLayer, ErrorLayer, SpanLayer};
use tracing::{Level, Metadata};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::{FilterFn, LevelFilter, filter_fn};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, Registry};

/// The project name the default release tag puts ahead of the version.
///
/// The image, the contract and the GitHub repository all spell it this way, so an operator can
/// match an event's release against a tag without translating it.
const RELEASE_PREFIX: &str = "portfolio";

/// The module paths a stack trace should treat as application code.
///
/// The crate names as the linker spells them, so `apps/web`'s own frames and the workspace
/// libraries are in-app and everything under `dioxus`, `axum` and `hyper` is not. A trace then
/// opens on the handler instead of a framework internal ten frames above it.
const IN_APP: &[&str] = &[
    "portfolio_web",
    "portfolio_config",
    "portfolio_data",
    "portfolio_server",
];

/// Keeps the Sentry client alive.
///
/// Bind it (`let _telemetry = …`) for as long as the process should report; `let _ = …` drops it
/// immediately and closes the client before the server has served anything.
///
/// # The drop is the shutdown flush
///
/// `sentry::ClientInitGuard::drop` flushes what the transport has queued, waiting up to the SDK's
/// default shutdown timeout (two seconds). A release build reaches it: `SIGTERM` drains the
/// server and `serve` returns, dropping the guard on the way out. A development build runs under
/// `dioxus::serve`, which diverges, and never does. Either way the SDK's background transport
/// sends continuously, so the flush only covers what was queued in the final moments.
#[must_use = "dropping the guard closes the Sentry client and stops reporting"]
pub struct TelemetryGuard(Option<sentry::ClientInitGuard>);

// Hand-written because `ClientInitGuard` has no `Debug`, and because the only fact worth printing
// is the one an operator asks for: is anything reporting at all.
impl fmt::Debug for TelemetryGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TelemetryGuard")
            .field(&self.0.is_some())
            .finish()
    }
}

/// Installs the Sentry client and the subscriber that feeds it, or leaves both alone when Sentry
/// is off.
///
/// Call it before the serve loop starts, which is the only moment the handover described in the
/// module documentation is available, and hold the returned guard.
///
/// # Errors
///
/// Returns [`TelemetryError::Dsn`] when `sentry.dsn` is not a Sentry DSN, and
/// [`TelemetryError::Subscriber`] when a `tracing` subscriber is already installed, in which case
/// the Sentry layer would silently report nothing.
// The DSN is parsed here instead of in `portfolio-config`, which does not link the SDK.
pub fn init(config: &SentryConfig) -> Result<TelemetryGuard, TelemetryError> {
    // Off, or on with no DSN — the second already refused by `SentryConfig::validate`, and
    // treated here as off rather than re-reported, so this function has exactly one failure mode
    // per error variant.
    let Some(dsn) = config.enabled.then(|| config.dsn()).flatten() else {
        return Ok(TelemetryGuard(None));
    };

    // Parsed here rather than handed to `ClientOptions::dsn`, which panics on a malformed value.
    let dsn = dsn
        .parse::<sentry::types::Dsn>()
        .map_err(TelemetryError::Dsn)?;

    let mut options = sentry::ClientOptions::new()
        .debug(config.debug)
        .sample_rate(config.sample_rate)
        .traces_sample_rate(config.traces_sample_rate)
        .max_breadcrumbs(config.max_breadcrumbs)
        .attach_stacktrace(config.attach_stacktraces)
        .send_default_pii(config.send_default_pii)
        .environment(environment(config))
        .release(release(config))
        .in_app_include(IN_APP.to_vec());
    options.dsn = Some(dsn);
    if let Some(server_name) = config.server_name() {
        options = options.server_name(server_name.to_owned());
    }

    // Every field `apply_defaults` would otherwise fill from `SENTRY_DSN`, `SENTRY_RELEASE` or
    // `SENTRY_ENVIRONMENT` is set above, and that is the point: those variables are a second
    // configuration channel that bypasses the layered loader and the shadow-key rejection that
    // makes a rotated secret trustworthy, and an already-set field is one they cannot reach.
    //
    // Before the subscriber: the layer below reports onto this client, and the panic hook should
    // be in place for anything the subscriber build itself does.
    let guard = sentry::init(options);

    Registry::default()
        .with(env_filter())
        .with(tracing_layer(config))
        .with(tracing_subscriber::fmt::layer().with_target(true))
        .try_init()
        .map_err(|err| TelemetryError::Subscriber(err.to_string()))?;

    // After `try_init`, not beside `sentry::init`: a record emitted before the subscriber exists
    // goes nowhere, and "is Sentry actually on in this container" is the first question an
    // operator asks.
    tracing::info!(
        traces_sample_rate = config.traces_sample_rate,
        send_default_pii = config.send_default_pii,
        "Sentry reporting enabled"
    );

    Ok(TelemetryGuard(Some(guard)))
}

/// Returns the per-request hub layer and the request-metadata layer, or `None` when Sentry is off.
///
/// Call it after [`init`]: the metadata layer reads `send_default_pii` off the bound client to
/// decide whether to redact sensitive request headers, and with no client bound it decides against
/// a default instead of the configuration.
// The hub layer is not optional decoration. Without a hub per request, breadcrumbs from
// concurrently served requests all land on the main hub, and every issue arrives with a trail
// belonging to whoever else happened to be in flight.
pub fn http_layers(
    config: &SentryConfig,
) -> Option<(
    sentry::integrations::tower::NewSentryLayer<axum::extract::Request>,
    sentry::integrations::tower::SentryHttpLayer,
)> {
    if !config.is_active() {
        return None;
    }

    let http = sentry::integrations::tower::SentryHttpLayer::new();
    let http = if config.http_transactions {
        http.enable_transaction()
    } else {
        http
    };
    Some((
        sentry::integrations::tower::NewSentryLayer::new_from_top(),
        http,
    ))
}

/// Builds the `tracing` layers feeding the client.
///
/// One layer per sink, each under its own filter: [`SpanLayer`] for spans, [`BreadcrumbLayer`]
/// for events at `breadcrumb_level` that do not reach `capture_level`, and [`ErrorLayer`] for
/// events at `capture_level`, which become issues.
///
/// The layer sits under the subscriber's [`EnvFilter`], so a record `RUST_LOG` drops never reaches
/// it: tightening the log filter to `warn` also removes every `info` breadcrumb.
fn tracing_layer<S>(config: &SentryConfig) -> impl Layer<S>
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
{
    let capture = config.capture_level;
    let breadcrumb = config.breadcrumb_level;
    let span_attributes = config.span_attributes;

    // Not additionally gated on `traces_sample_rate`: whether a span is *recorded* is the
    // sampler's decision, and gating span creation here would also remove the spans that
    // give an issue its context, not only the ones that would have become a transaction.
    let spans = SpanLayer::new().with_filter(SPAN_LEVEL);

    let mut breadcrumbs = BreadcrumbLayer::new();
    let mut errors = ErrorLayer::new();
    if span_attributes {
        breadcrumbs = breadcrumbs.enable_span_attributes();
        errors = errors.enable_span_attributes();
    }

    // Disjoint, so an event becomes an issue or a breadcrumb but never both. Breadcrumbs sit
    // ahead of errors regardless, the order the SDK documents for a trail to be complete when
    // the error it leads up to is captured.
    let breadcrumbs = breadcrumbs.with_filter(event_filter(
        level_filter(breadcrumb),
        span_attributes,
        move |level| is_breadcrumb(capture, breadcrumb, level),
    ));
    let errors = errors.with_filter(event_filter(
        level_filter(capture),
        span_attributes,
        move |level| accepts(capture, level),
    ));

    // A `Vec` rather than `Layer::and_then`: a chain of filtered layers built with `and_then`
    // reports only its outermost filter's level hint once it sits on a `Registry`, which would
    // disable every callsite more verbose than the capture threshold. A `Vec` takes the most
    // verbose hint of its members, and notifies them in order.
    vec![spans.boxed(), breadcrumbs.boxed(), errors.boxed()]
}

/// Builds the verbosity filter `dioxus_logger::initialize_default` would have installed.
///
/// `RUST_LOG` wins, the default is `debug` for a development build and `info` otherwise, and
/// `hyper_util` is muted.
// Matching the framework means switching Sentry on does not also change what is logged.
// `hyper_util` leaves `debug!` calls on the connection accept path that drown everything else.
fn env_filter() -> EnvFilter {
    let default = if cfg!(debug_assertions) {
        Level::DEBUG
    } else {
        Level::INFO
    };
    let filter = EnvFilter::builder()
        .with_default_directive(default.into())
        .from_env_lossy();

    // A literal that cannot fail to parse, matched rather than unwrapped: a panic here would
    // take down a boot over a log directive, and the honest fallback is the filter without it.
    match "hyper_util=warn".parse() {
        Ok(directive) => filter.add_directive(directive),
        Err(_) => filter,
    }
}

/// Returns the environment tag, from the configuration or else from the build profile.
// The profile is the only distinction this workspace has: it ships one image, and what separates
// a developer's `dx serve` from the deployed container is what it was compiled as.
fn environment(config: &SentryConfig) -> String {
    config.environment().map_or_else(
        || {
            if cfg!(debug_assertions) {
                "development".to_owned()
            } else {
                "production".to_owned()
            }
        },
        str::to_owned,
    )
}

/// Returns the release tag, from the configuration or else from the version this binary was built
/// at.
// `CARGO_PKG_VERSION` instead of a `v`-prefixed tag: every deploy of this site is a new image cut
// from a new workspace version, so the bare version is what makes a regression attributable to
// one.
fn release(config: &SentryConfig) -> String {
    config.release().map_or_else(
        || format!("{RELEASE_PREFIX}@{}", env!("CARGO_PKG_VERSION")),
        str::to_owned,
    )
}

/// The level spans are collected at, matching the SDK's long-standing default.
const SPAN_LEVEL: LevelFilter = LevelFilter::INFO;

/// Whether an event at `level` becomes a breadcrumb: admitted by `breadcrumb`, and not already an
/// issue under `capture`.
fn is_breadcrumb(capture: SentryLevel, breadcrumb: SentryLevel, level: Level) -> bool {
    accepts(breadcrumb, level) && !accepts(capture, level)
}

/// The filter for one of the event layers.
///
/// `accept` decides events. Spans are admitted only with `span_attributes`, and then only at
/// [`SPAN_LEVEL`]: an event layer reads attributes off spans it has itself been shown, and only
/// the span layer records them, so admitting any other span would cost a callback and add
/// nothing. The level hint keeps the registry from building records no layer wants.
fn event_filter<F>(
    events: LevelFilter,
    span_attributes: bool,
    accept: F,
) -> FilterFn<impl Fn(&Metadata<'_>) -> bool>
where
    F: Fn(Level) -> bool,
{
    filter_fn(move |metadata| {
        if metadata.is_span() {
            span_attributes && *metadata.level() <= SPAN_LEVEL
        } else {
            accept(*metadata.level())
        }
    })
    .with_max_level_hint(if span_attributes {
        events.max(SPAN_LEVEL)
    } else {
        events
    })
}

/// Reports whether a record at `level` is at least as severe as `threshold`.
// `Level` orders `ERROR` lowest, so "at least as severe" is `<=`.
fn accepts(threshold: SentryLevel, level: Level) -> bool {
    level <= level_filter(threshold)
}

/// The subscriber-side spelling of a threshold. [`LevelFilter::OFF`] admits no level.
fn level_filter(threshold: SentryLevel) -> LevelFilter {
    match threshold {
        SentryLevel::Off => LevelFilter::OFF,
        SentryLevel::Error => LevelFilter::ERROR,
        SentryLevel::Warn => LevelFilter::WARN,
        SentryLevel::Info => LevelFilter::INFO,
        SentryLevel::Debug => LevelFilter::DEBUG,
        SentryLevel::Trace => LevelFilter::TRACE,
    }
}

/// A `[sentry]` block that loaded but cannot be installed.
///
/// [`portfolio_config::SentryConfigError`] covers everything the schema can decide on its own;
/// this covers what only the SDK and the process can answer. The caller refuses the boot on
/// either.
#[derive(Debug)]
#[non_exhaustive]
pub enum TelemetryError {
    /// `sentry.dsn` is not a Sentry DSN.
    Dsn(sentry::types::ParseDsnError),
    /// A `tracing` subscriber was already installed, so the Sentry layer has nothing to sit in.
    Subscriber(String),
}

impl fmt::Display for TelemetryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The DSN is deliberately not quoted: it is a credential, and this message reaches a
            // log stream that is shipped and retained.
            Self::Dsn(err) => write!(
                f,
                "sentry.dsn is not a valid Sentry DSN ({err}); the project settings page spells \
                 it https://<key>@<host>/<project>"
            ),
            Self::Subscriber(err) => write!(
                f,
                "a tracing subscriber was already installed ({err}), so the Sentry layer could \
                 not be added and nothing would be reported. This server installs the subscriber \
                 itself while sentry.enabled is set; something ran before it"
            ),
        }
    }
}

impl core::error::Error for TelemetryError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Dsn(err) => Some(err),
            Self::Subscriber(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{accepts, environment, http_layers, init, release};
    use portfolio_config::{SentryConfig, SentryLevel};
    use secrecy::SecretString;
    use tracing::Level;

    /// Wired into a subscriber with a bound client, an `ERROR` event is reported on its own, an
    /// `INFO` event rides along as its breadcrumb, and a `DEBUG` event is dropped.
    #[test]
    fn the_layers_route_each_event_to_one_sink() {
        // `capture_level = error`, `breadcrumb_level = info`, span attributes off.
        let config = SentryConfig {
            enabled: true,
            ..SentryConfig::default()
        };
        let events = capture(super::tracing_layer(&config), || {
            tracing::debug!("dropped");
            tracing::info!("trail");
            tracing::error!("report");
        });

        assert_eq!(events.len(), 1, "only the error is reported");
        let trail: Vec<_> = events[0]
            .breadcrumbs
            .values
            .iter()
            .filter_map(|breadcrumb| breadcrumb.message.as_deref())
            .collect();
        assert_eq!(trail, ["trail"]);
    }

    /// Runs `emit` under `layer` and a client whose transport keeps what it is sent.
    fn capture<L>(layer: L, emit: impl FnOnce()) -> Vec<::sentry::protocol::Event<'static>>
    where
        L: tracing_subscriber::Layer<tracing_subscriber::Registry> + Send + Sync,
    {
        use std::sync::{Arc, Mutex};
        use tracing_subscriber::layer::SubscriberExt as _;

        #[derive(Default)]
        struct Kept(Mutex<Vec<::sentry::protocol::Event<'static>>>);

        impl ::sentry::Transport for Kept {
            fn send_envelope(&self, envelope: ::sentry::Envelope) {
                if let Some(event) = envelope.event() {
                    self.0.lock().expect("not poisoned").push(event.clone());
                }
            }
        }

        let kept = Arc::new(Kept::default());
        let mut options = ::sentry::ClientOptions::new();
        options.dsn = Some("https://key@sentry.invalid/1".parse().expect("a valid DSN"));
        options.transport = Some(Arc::new(Arc::clone(&kept)));
        let hub = Arc::new(::sentry::Hub::new_from_top(::sentry::Hub::current()));
        hub.bind_client(Some(Arc::new(::sentry::Client::from_config(options))));

        let subscriber = tracing_subscriber::registry().with(layer);
        ::sentry::Hub::run(hub, || tracing::subscriber::with_default(subscriber, emit));

        std::mem::take(&mut *kept.0.lock().expect("not poisoned"))
    }

    /// An event is an issue or a breadcrumb, never both: the error layer would otherwise capture
    /// it with a copy of itself at the end of its own trail.
    #[test]
    fn an_event_lands_in_exactly_one_sink() {
        use super::{SentryLevel, accepts, is_breadcrumb};
        use tracing::Level;

        let (capture, breadcrumb) = (SentryLevel::Error, SentryLevel::Info);
        assert!(accepts(capture, Level::ERROR));
        assert!(!is_breadcrumb(capture, breadcrumb, Level::ERROR));
        assert!(is_breadcrumb(capture, breadcrumb, Level::WARN));
        assert!(is_breadcrumb(capture, breadcrumb, Level::INFO));
        assert!(!is_breadcrumb(capture, breadcrumb, Level::DEBUG));

        // A breadcrumb threshold less verbose than the capture threshold yields no breadcrumbs.
        for level in [Level::ERROR, Level::WARN, Level::INFO] {
            assert!(!is_breadcrumb(SentryLevel::Info, SentryLevel::Warn, level));
        }
    }

    /// [`Level`] sorts `ERROR` *below* `TRACE`, so a severity threshold reads as `<=` and not
    /// `>=`. Inverting it turns `capture_level = "error"` into "capture everything", which is a
    /// bill rather than a compile error.
    #[test]
    fn a_threshold_accepts_only_levels_at_least_as_severe() {
        assert!(accepts(SentryLevel::Error, Level::ERROR));
        assert!(!accepts(SentryLevel::Error, Level::WARN));
        assert!(!accepts(SentryLevel::Error, Level::TRACE));

        assert!(accepts(SentryLevel::Info, Level::ERROR));
        assert!(accepts(SentryLevel::Info, Level::WARN));
        assert!(accepts(SentryLevel::Info, Level::INFO));
        assert!(!accepts(SentryLevel::Info, Level::DEBUG));

        for level in [
            Level::ERROR,
            Level::WARN,
            Level::INFO,
            Level::DEBUG,
            Level::TRACE,
        ] {
            assert!(!accepts(SentryLevel::Off, level));
            assert!(accepts(SentryLevel::Trace, level));
        }
    }

    /// The default path installs nothing at all — not a client with an empty DSN, which still
    /// starts a transport thread and still queues events — and leaves the subscriber to the
    /// framework, which is what keeps this feature from changing a deployment that has not asked
    /// for it.
    #[test]
    fn the_default_configuration_installs_nothing() {
        let config = SentryConfig::default();
        let guard = init(&config).expect("an off block cannot fail to install nothing");
        assert_eq!(format!("{guard:?}"), "TelemetryGuard(false)");
        assert!(http_layers(&config).is_none());
        assert!(
            !tracing::dispatcher::has_been_set(),
            "the off path must leave the subscriber to `dioxus::serve`; taking it here would \
             change what a deployment that never asked for Sentry logs"
        );
    }

    /// `enabled` without a DSN is refused by `SentryConfig::validate` at boot; reaching this
    /// module anyway must still install nothing rather than a client pointing at nowhere.
    #[test]
    fn enabled_without_a_dsn_installs_nothing() {
        let config = SentryConfig {
            enabled: true,
            ..SentryConfig::default()
        };
        let guard = init(&config).expect("no DSN is not this module's failure to report");
        assert_eq!(format!("{guard:?}"), "TelemetryGuard(false)");
        assert!(http_layers(&config).is_none());
    }

    /// A DSN that is not one has to fail the boot rather than panic inside `ClientOptions`, which
    /// is what `ClientOptions::dsn` does with the same value.
    #[test]
    fn a_malformed_dsn_is_an_error_rather_than_a_panic() {
        let config = SentryConfig {
            enabled: true,
            dsn: Some(SecretString::from("not-a-dsn")),
            ..SentryConfig::default()
        };
        let err = init(&config).expect_err("a malformed DSN must not install a client");
        let message = err.to_string();
        assert!(message.contains("sentry.dsn"), "{message}");
        // The credential must not reach a log line, even the malformed one. An operator who
        // pasted the wrong secret into the right key would otherwise publish it.
        assert!(!message.contains("not-a-dsn"), "{message}");
    }

    /// Both tags fall back to something that identifies the build, because an untagged event is
    /// an event nobody can attribute to a deploy.
    #[test]
    fn the_release_and_environment_tags_have_defaults() {
        let config = SentryConfig::default();
        assert_eq!(
            release(&config),
            format!("portfolio@{}", env!("CARGO_PKG_VERSION"))
        );
        assert!(matches!(
            environment(&config).as_str(),
            "development" | "production"
        ));

        let overridden = SentryConfig {
            environment: Some("staging".to_owned()),
            release: Some("portfolio@custom".to_owned()),
            ..SentryConfig::default()
        };
        assert_eq!(environment(&overridden), "staging");
        assert_eq!(release(&overridden), "portfolio@custom");

        let blank = SentryConfig {
            environment: Some(String::new()),
            release: Some("  ".to_owned()),
            ..SentryConfig::default()
        };
        assert_eq!(environment(&blank), environment(&config));
        assert_eq!(release(&blank), release(&config));
    }
}
