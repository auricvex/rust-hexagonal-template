//! HTTP API layer built on Axum: routes, handlers, and request/response
//! types. The only entry point for external traffic.
//!
//! Every route is wrapped in spectro's [`TelemetryLayer`]: one server
//! span per request (incoming `traceparent` honoured, so traces continue
//! across services), plus the `http.server.request.duration` histogram
//! and `http.server.active_requests` gauge when the composition root
//! passes a metrics handle. Handler logs land inside the request span,
//! so they carry its trace and span IDs.

use axum::Router;
use axum::routing::get;
use spectro::Metrics;
use spectro::tower::TelemetryLayer;

/// Builds the HTTP router with telemetry middleware applied.
///
/// Pass the metrics handle from the spectro guard
/// (`guard.metrics()`); with `None` — console-only mode, no OTLP
/// endpoint configured — the layer still records spans and the metrics
/// instruments are simply absent.
pub fn router(metrics: Option<&Metrics>) -> Router {
    let mut layer = TelemetryLayer::new();
    if let Some(metrics) = metrics {
        layer = layer.with_metrics(metrics);
    }

    Router::new().route("/health", get(health)).layer(layer)
}

/// Liveness probe: the process is up and serving. Keep it dependency-
/// free; readiness checks that touch the database belong on a separate
/// route so a database outage does not restart-loop the container.
async fn health() -> &'static str {
    tracing::info!("health check");
    "ok"
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use super::router;

    #[tokio::test]
    async fn health_returns_ok() {
        let response = router(None)
            .oneshot(Request::builder().uri("/health").body(Body::empty()).expect("valid request"))
            .await
            .expect("router responds");
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn unknown_route_returns_404() {
        let response = router(None)
            .oneshot(Request::builder().uri("/nope").body(Body::empty()).expect("valid request"))
            .await
            .expect("router responds");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
