// Strata — Command handler plugin registry.
//
// The execution engine keeps its built-in graph command handlers for
// determinism. This registry is the *plugin surface*: external capabilities
// (shell, file, network, …) register a `CommandHandler` here. Handlers that
// touch the outside world set `is_external() = true` and flag their output,
// so governance (policy) and trust (verify) can treat them specially.
//
// Default builds register no external handlers; the `capabilities` feature
// adds sandboxed shell/file handlers.

use std::collections::BTreeMap;

use crate::kernel::Kernel;

#[cfg(feature = "capabilities")]
pub mod shell;
#[cfg(feature = "capabilities")]
pub mod file;

/// Read-only context passed to a handler.
pub struct CommandContext<'a> {
    pub kernel: &'a Kernel,
    pub payload: &'a BTreeMap<String, String>,
}

/// Uniform handler output. `external` marks non-deterministic side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerOutput {
    pub success: bool,
    pub result: String,
    pub error: Option<String>,
    pub external: bool,
}

impl HandlerOutput {
    pub fn ok(result: &str) -> Self {
        HandlerOutput { success: true, result: result.to_string(), error: None, external: false }
    }
    pub fn err(error: &str) -> Self {
        HandlerOutput { success: false, result: String::new(), error: Some(error.to_string()), external: false }
    }
    pub fn external(mut self) -> Self {
        self.external = true;
        self
    }
}

pub trait CommandHandler: Send + Sync {
    /// Canonical command_type this handler serves (e.g. "ShellExec").
    fn name(&self) -> &'static str;
    fn handles(&self, command_type: &str) -> bool {
        self.name() == command_type
    }
    fn execute(&self, ctx: &CommandContext) -> HandlerOutput;
    /// External handlers are non-deterministic and flagged in traces.
    fn is_external(&self) -> bool {
        false
    }
}

/// A collection of plugin handlers, queried by command_type.
pub struct HandlerRegistry {
    handlers: Vec<Box<dyn CommandHandler>>,
}

impl Default for HandlerRegistry {
    fn default() -> Self {
        HandlerRegistry::new()
    }
}

impl HandlerRegistry {
    pub fn new() -> Self {
        HandlerRegistry { handlers: Vec::new() }
    }

    /// Registry with the default (sandboxed) external handlers. On default
    /// builds this is empty; with `capabilities` it includes shell + file.
    pub fn with_builtins() -> Self {
        #[allow(unused_mut)]
        let mut r = HandlerRegistry::new();
        #[cfg(feature = "capabilities")]
        {
            r.register(Box::new(crate::cognition::execution_adapter::handlers::shell::ShellHandler::new()));
            r.register(Box::new(crate::cognition::execution_adapter::handlers::file::FileHandler::new()));
        }
        r
    }

    pub fn register(&mut self, handler: Box<dyn CommandHandler>) {
        // Last registration wins for a given name.
        self.handlers.retain(|h| h.name() != handler.name());
        self.handlers.push(handler);
    }

    pub fn get(&self, command_type: &str) -> Option<&dyn CommandHandler> {
        self.handlers
            .iter()
            .find(|h| h.handles(command_type))
            .map(|h| h.as_ref())
    }

    pub fn is_external(&self, command_type: &str) -> bool {
        self.get(command_type).map(|h| h.is_external()).unwrap_or(false)
    }

    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EchoHandler;
    impl CommandHandler for EchoHandler {
        fn name(&self) -> &'static str { "Echo" }
        fn execute(&self, _ctx: &CommandContext) -> HandlerOutput { HandlerOutput::ok("echo") }
    }

    struct ExtHandler;
    impl CommandHandler for ExtHandler {
        fn name(&self) -> &'static str { "Ext" }
        fn execute(&self, _ctx: &CommandContext) -> HandlerOutput { HandlerOutput::ok("ext").external() }
        fn is_external(&self) -> bool { true }
    }

    #[test]
    fn test_registry_lookup() {
        let mut r = HandlerRegistry::new();
        r.register(Box::new(EchoHandler));
        assert!(r.get("Echo").is_some());
        assert!(r.get("Nope").is_none());
    }

    #[test]
    fn test_registry_override_last_wins() {
        let mut r = HandlerRegistry::new();
        r.register(Box::new(EchoHandler));
        r.register(Box::new(EchoHandler));
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn test_external_flag() {
        let mut r = HandlerRegistry::new();
        r.register(Box::new(ExtHandler));
        assert!(r.is_external("Ext"));
        assert!(!r.is_external("Echo"));
    }

    #[test]
    fn test_default_builtins_empty_without_capabilities() {
        #[allow(unused_variables)]
        let r = HandlerRegistry::with_builtins();
        #[cfg(not(feature = "capabilities"))]
        assert!(r.is_empty());
    }
}