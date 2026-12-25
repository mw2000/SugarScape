use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tracing::Subscriber;
use tracing::span::Id;
use tracing_subscriber::fmt::format::FmtSpan;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, filter::LevelFilter};

/// Installs the process's subscriber.
pub(crate) struct Telemetry;

impl Telemetry {
    /// Closed spans and events as JSON lines on stderr, filtered by `RUST_LOG`, `info` by default.
    pub(crate) fn log() {
        let filter = EnvFilter::builder().with_default_directive(LevelFilter::INFO.into());
        let json = tracing_subscriber::fmt::layer()
            .json()
            .with_writer(io::stderr)
            .with_span_events(FmtSpan::CLOSE);
        tracing_subscriber::registry().with(filter.from_env_lossy()).with(json).init();
    }

    /// Total time per span name instead of logs.
    pub(crate) fn phases() -> Phases {
        let phases = Phases::default();
        tracing_subscriber::registry().with(phases.clone()).init();
        phases
    }
}

/// Adds up the time spent inside spans, by name.
#[derive(Clone, Default)]
pub(crate) struct Phases(Arc<Mutex<BTreeMap<&'static str, Duration>>>);

impl Phases {
    /// Forget everything before the measured section.
    pub(crate) fn clear(&self) {
        self.0.lock().expect("no panic while locked").clear();
    }

    /// Milliseconds per span name.
    pub(crate) fn milliseconds(&self) -> BTreeMap<&'static str, f64> {
        let totals = self.0.lock().expect("no panic while locked");
        totals.iter().map(|(name, time)| (*name, time.as_secs_f64() * 1e3)).collect()
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Phases {
    fn on_enter(&self, id: &Id, context: Context<'_, S>) {
        let span = context.span(id).expect("an entered span is registered");
        span.extensions_mut().replace(Instant::now());
    }

    fn on_exit(&self, id: &Id, context: Context<'_, S>) {
        let span = context.span(id).expect("an exited span is registered");
        let entered = span.extensions_mut().remove::<Instant>().expect("an exit follows an enter");
        let mut totals = self.0.lock().expect("no panic while locked");
        *totals.entry(span.name()).or_default() += entered.elapsed();
    }
}
