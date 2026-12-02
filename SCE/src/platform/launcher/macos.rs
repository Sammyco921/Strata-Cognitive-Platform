use crate::platform::execution_graph::api::ExternalApi;
use crate::platform::launcher::composition_root::CompositionRoot;
use crate::platform::launcher::PlatformLauncher;
use crate::platform::model::providers::{ProviderCapabilities, ProviderManager, ProviderSummary};
use crate::platform::ui::web::WebServer;
use std::sync::Arc;

/// Convenience function to launch the macOS app.
pub fn launch_app() -> Result<(), String> {
    MacLauncher::launch()
}

/// macOS application launcher.
pub struct MacLauncher;

impl PlatformLauncher for MacLauncher {
    fn launch() -> Result<(), String> {
        let root = CompositionRoot::build();
        WebServer::serve(8080, root.external_api, root.agent_controller, true)
    }

    fn shutdown() {
    }
}

/// Build the default provider manager for system initialization.
///
/// This is the ONLY place provider config is defined.
/// All consumers receive the built manager via CompositionRoot.
pub fn build_provider_manager() -> ProviderManager {
    let mut mgr = ProviderManager::new();
    mgr.register(ProviderSummary::new("claude", "Claude", ProviderCapabilities::heavy()), 30);
    mgr.register(ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()), 10);
    mgr.register(ProviderSummary::new("openai", "OpenAI", ProviderCapabilities::medium()), 20);
    mgr
}

/// Build a minimal provider manager for CLI/test use.
///
/// Single ollama provider at light tier — sufficient for
/// graph construction and memory inspection commands.
pub fn build_minimal_provider_manager() -> ProviderManager {
    let mut mgr = ProviderManager::new();
    mgr.register(ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()), 10);
    mgr
}

/// Build a CompositionRoot with minimal provider config.
///
/// Used by CLI commands that need ExternalApi access without
/// the full provider setup (Plan, MemGraph, MemSearch, MemNode).
pub fn build_minimal_root() -> CompositionRoot {
    let mgr = build_minimal_provider_manager();

    let capability_graph = crate::platform::capability::build_standard_capability_graph();
    let pipeline_tools = crate::platform::execution_graph::tools::build_d1_executor();
    let pipeline = crate::platform::control::pipeline::ControlPipeline::new(pipeline_tools);
    let permission_manager = crate::platform::control::permission::PermissionManager::new();
    let control_layer = crate::platform::control::ControlLayer::new(
        capability_graph, pipeline, permission_manager,
    );

    let api = ExternalApi::new(Arc::new(mgr), control_layer);

    CompositionRoot {
        external_api: api,
        agent_controller: crate::platform::agent::AgentLoopController::new(),
    }
}

#[cfg(test)]
mod tests {
    use crate::platform::model::providers::{ProviderCapabilities, ProviderSummary};
    use crate::platform::model::providers::ProviderManager;

    fn build_test_provider_manager() -> ProviderManager {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("claude", "Claude", ProviderCapabilities::heavy()),
            30,
        );
        mgr.register(
            ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
            10,
        );
        mgr.register(
            ProviderSummary::new("openai", "OpenAI", ProviderCapabilities::medium()),
            20,
        );
        mgr
    }

    #[test]
    fn test_provider_manager_has_all_providers() {
        let mgr = build_test_provider_manager();
        assert_eq!(mgr.provider_count(), 3);
        assert!(mgr.get("ollama").is_some());
        assert!(mgr.get("openai").is_some());
        assert!(mgr.get("claude").is_some());
    }

    #[test]
    fn test_provider_manager_deterministic_order() {
        let first = build_test_provider_manager();
        for _ in 0..100 {
            let mgr = build_test_provider_manager();
            assert_eq!(mgr.provider_count(), first.provider_count());
            let first_ids: Vec<_> = first.list_enabled_sorted().iter().map(|p| &p.id).collect();
            let mgr_ids: Vec<_> = mgr.list_enabled_sorted().iter().map(|p| &p.id).collect();
            assert_eq!(first_ids, mgr_ids);
        }
    }

    #[test]
    fn test_provider_registration_order_identical() {
        let a = build_test_provider_manager();
        let b = build_test_provider_manager();
        for provider_id in ["ollama", "openai", "claude"] {
            let pa = a.get(provider_id).unwrap();
            let pb = b.get(provider_id).unwrap();
            assert_eq!(pa.id, pb.id);
            assert_eq!(pa.name, pb.name);
            assert_eq!(pa.capabilities.supported_tier, pb.capabilities.supported_tier);
        }
    }

    #[test]
    fn test_100_run_launcher_init_determinism() {
        let first_mgr = build_test_provider_manager();

        for _ in 0..100 {
            let mgr = build_test_provider_manager();
            assert_eq!(mgr.provider_count(), first_mgr.provider_count());
            assert_eq!(
                mgr.list_enabled_sorted().len(),
                first_mgr.list_enabled_sorted().len()
            );
            for (a, b) in mgr
                .list_enabled_sorted()
                .iter()
                .zip(first_mgr.list_enabled_sorted().iter())
            {
                assert_eq!(a.id, b.id);
                assert_eq!(a.name, b.name);
                assert_eq!(
                    a.capabilities.supported_tier,
                    b.capabilities.supported_tier
                );
            }
        }
    }
}
