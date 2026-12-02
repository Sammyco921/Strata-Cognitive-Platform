// Strata Platform — Observability dashboard.
//
// Serves a self-contained single-page dashboard that polls the existing
// read-only endpoints (/health, /system, /sessions, /traces, /execution).
// No business logic lives here — transport only.

use axum::response::Html;

/// Embedded dashboard asset (no external network dependencies).
pub const DASHBOARD_HTML: &str = include_str!("../../../assets/dashboard.html");

/// GET / and /dashboard — serve the observability dashboard.
pub async fn get_dashboard() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dashboard_html_has_title() {
        assert!(DASHBOARD_HTML.contains("<title>Strata"));
    }

    #[test]
    fn test_dashboard_references_existing_endpoints() {
        assert!(DASHBOARD_HTML.contains("/health"));
        assert!(DASHBOARD_HTML.contains("/system"));
        assert!(DASHBOARD_HTML.contains("/sessions"));
        assert!(DASHBOARD_HTML.contains("/execution/"));
    }

    #[test]
    fn test_dashboard_is_self_contained() {
        // No external CDN/script sources.
        assert!(!DASHBOARD_HTML.contains("src=\"http"));
        assert!(!DASHBOARD_HTML.contains("href=\"http"));
    }
}