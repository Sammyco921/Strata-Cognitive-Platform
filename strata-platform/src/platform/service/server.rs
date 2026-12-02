use std::sync::{Arc, Mutex};

use axum::routing::{get, post};
use axum::Router;

use crate::platform::api::public::PlatformApi;
use crate::platform::model::providers::ProviderManager;

use super::routes::{self, AppState, AppStateInner};
use super::types::ServiceConfig;
use super::dashboard;

/// Start the Strata Platform HTTP service.
///
/// Takes ownership of a PlatformApi and ProviderManager, then binds
/// to the configured address. The service is a thin transport layer
/// over ExternalApi and ProviderManager — no business logic.
pub async fn serve(api: PlatformApi, config: ServiceConfig) {
    let inner = AppStateInner {
        api,
        providers: ProviderManager::new(),
        started_at: std::time::Instant::now(),
    };
    let state: AppState = Arc::new(Mutex::new(inner));

    let app = Router::new()
        .route("/", get(dashboard::get_dashboard))
        .route("/dashboard", get(dashboard::get_dashboard))
        .route("/health", get(routes::get_health))
        .route("/system", get(routes::get_system))
        .route("/sessions", get(routes::get_sessions))
        .route("/sessions/import", post(routes::post_session_import))
        .route("/sessions/{id}", get(routes::get_session))
        .route("/sessions/{id}/export", get(routes::get_session_export))
        .route("/traces/{id}", get(routes::get_trace))
        .route("/sessions/{id}/traces", get(routes::get_session_traces))
        .route("/execution/{id}", get(routes::get_execution))
        .route("/chat", post(routes::post_chat))
        .route("/command", post(routes::post_command))
        .route("/policy/simulate", post(routes::post_policy_simulate))
        .route("/policy/rules", get(routes::get_policy_rules))
        .route("/policy/reload", post(routes::post_policy_reload))
        .route("/providers", get(routes::get_providers))
        .route("/providers/{id}", get(routes::get_provider))
        .route("/providers/{id}/capabilities", get(routes::get_provider_capabilities))
        .route("/providers/{id}/health", get(routes::get_provider_health))
        .with_state(state);

    let addr = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind service address");
    println!("Strata Platform service listening on http://{}", addr);
    axum::serve(listener, app)
        .await
        .expect("Service exited with error");
}
