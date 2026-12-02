//! Tool input/output schema definitions.
//!
//! Each tool in the system has a defined input schema and output schema.
//! These are static JSON Schema strings used for validation and documentation.
//! NO interpretation, NO validation logic — just schema definitions.

/// Registered schema definitions for all tools.
#[derive(Debug, Clone)]
pub struct SchemaRegistry {
    schemas: std::collections::BTreeMap<String, SchemaEntry>,
}

#[derive(Debug, Clone)]
pub struct SchemaEntry {
    pub schema_id: String,
    pub schema_json: String,
    pub description: &'static str,
}

impl SchemaRegistry {
    pub fn new() -> Self {
        SchemaRegistry {
            schemas: std::collections::BTreeMap::new(),
        }
    }

    pub fn register(&mut self, id: impl Into<String>, json: impl Into<String>, desc: &'static str) {
        let id = id.into();
        let entry = SchemaEntry {
            schema_id: id.clone(),
            schema_json: json.into(),
            description: desc,
        };
        self.schemas.insert(id, entry);
    }

    pub fn get(&self, schema_id: &str) -> Option<&SchemaEntry> {
        self.schemas.get(schema_id)
    }

    pub fn list_ids(&self) -> Vec<&str> {
        self.schemas.keys().map(|s| s.as_str()).collect()
    }
}

impl Default for SchemaRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the standard schema registry for all platform tools.
pub fn build_standard_registry() -> SchemaRegistry {
    let mut r = SchemaRegistry::new();

    r.register("file_read_input",
        r#"{"path": {"type": "string", "description": "absolute file path"}}"#,
        "Input for read_file: a single file path");

    r.register("file_read_output",
        r#"{"content": {"type": "string", "description": "file contents"}}"#,
        "Output from read_file: file content as string");

    r.register("file_write_input",
        r#"{"path": {"type": "string"}, "content": {"type": "string"}}"#,
        "Input for write_file: path and content");

    r.register("file_write_output",
        r#"{"bytes_written": {"type": "integer"}}"#,
        "Output from write_file: bytes written count");

    r.register("file_move_input",
        r#"{"source": {"type": "string"}, "destination": {"type": "string"}}"#,
        "Input for move_file: source and destination paths");

    r.register("file_move_output",
        r#"{"success": {"type": "boolean"}}"#,
        "Output from move_file: success status");

    r.register("file_list_directory_input",
        r#"{"path": {"type": "string", "description": "absolute directory path"}}"#,
        "Input for list_directory: directory path");

    r.register("file_list_directory_output",
        r#"{"entries": {"type": "array", "items": {"type": "string"}}}"#,
        "Output from list_directory: directory entries");

    r.register("file_create_directory_input",
        r#"{"path": {"type": "string", "description": "absolute directory path"}}"#,
        "Input for create_directory: directory path");

    r.register("file_create_directory_output",
        r#"{"success": {"type": "boolean"}}"#,
        "Output from create_directory: success status");

    r.register("file_delete_input",
        r#"{"path": {"type": "string", "description": "absolute file path"}}"#,
        "Input for delete_file: file path");

    r.register("file_delete_output",
        r#"{"success": {"type": "boolean"}}"#,
        "Output from delete_file: success status");

    r.register("file_search_input",
        r#"{"query": {"type": "string"}, "root_path": {"type": "string", "optional": true}}"#,
        "Input for search_files: query and optional root");

    r.register("file_search_output",
        r#"{"results": {"type": "array", "items": {"type": "string"}}}"#,
        "Output from search_files: matching file paths");

    r.register("quit_app_input",
        r#"{"bundle_id": {"type": "string", "description": "bundle identifier of app to quit"}}"#,
        "Input for quit_app: bundle identifier");

    r.register("quit_app_output",
        r#"{"success": {"type": "boolean"}}"#,
        "Output from quit_app: success status");

    r.register("list_apps_input",
        r#"{}"#,
        "Input for list_apps: no parameters required");

    r.register("list_apps_output",
        r#"{"apps": {"type": "array", "items": {"type": "object"}}}"#,
        "Output from list_apps: running applications list");

    r.register("check_app_installed_input",
        r#"{"bundle_id": {"type": "string", "description": "bundle identifier to check"}}"#,
        "Input for check_app_installed: bundle identifier");

    r.register("check_app_installed_output",
        r#"{"installed": {"type": "boolean"}}"#,
        "Output from check_app_installed: installation status");

    r.register("system_diagnostics_input",
        r#"{"category": {"type": "string", "enum": ["cpu", "memory", "disk", "network", "all"]}}"#,
        "Input for system_diagnostics: category selector");

    r.register("system_diagnostics_output",
        r#"{"results": {"type": "object"}}"#,
        "Output from system_diagnostics: diagnostic data");

    r.register("compatibility_check_input",
        r#"{"application": {"type": "string"}, "system_version": {"type": "string"}}"#,
        "Input for compatibility_check: app and version");

    r.register("compatibility_check_output",
        r#"{"compatible": {"type": "boolean"}, "notes": {"type": "string"}}"#,
        "Output from compatibility_check: result and notes");

    r.register("resource_awareness_input",
        r#"{"resource": {"type": "string", "enum": ["cpu", "memory", "disk", "battery", "network"]}}"#,
        "Input for resource_awareness: resource type");

    r.register("resource_awareness_output",
        r#"{"usage": {"type": "number"}, "available": {"type": "number"}}"#,
        "Output from resource_awareness: usage metrics");

    // ── D3 System Introspection ──────────────────────────────────
    r.register("get_cpu_usage_input",
        r#"{}"#,
        "Input for get_cpu_usage: no parameters required");

    r.register("get_cpu_usage_output",
        r#"{"cpu_percent": {"type": "number"}, "raw": {"type": "string"}}"#,
        "Output from get_cpu_usage: CPU usage metrics");

    r.register("get_memory_pressure_input",
        r#"{}"#,
        "Input for get_memory_pressure: no parameters required");

    r.register("get_memory_pressure_output",
        r#"{"pages_active": {"type": "integer"}, "pages_wired": {"type": "integer"}, "pages_free": {"type": "integer"}, "raw": {"type": "string"}}"#,
        "Output from get_memory_pressure: memory metrics");

    r.register("get_battery_health_input",
        r#"{}"#,
        "Input for get_battery_health: no parameters required");

    r.register("get_battery_health_output",
        r#"{"charging": {"type": "boolean"}, "percent": {"type": "number"}, "raw": {"type": "string"}}"#,
        "Output from get_battery_health: battery metrics");

    r.register("get_storage_usage_input",
        r#"{}"#,
        "Input for get_storage_usage: no parameters required");

    r.register("get_storage_usage_output",
        r#"{"total_gb": {"type": "number"}, "used_gb": {"type": "number"}, "free_gb": {"type": "number"}, "raw": {"type": "string"}}"#,
        "Output from get_storage_usage: storage metrics");

    r.register("get_system_uptime_input",
        r#"{}"#,
        "Input for get_system_uptime: no parameters required");

    r.register("get_system_uptime_output",
        r#"{"uptime_seconds": {"type": "number"}, "boot_time": {"type": "string"}, "raw": {"type": "string"}}"#,
        "Output from get_system_uptime: uptime metrics");

    r.register("get_installed_applications_inventory_input",
        r#"{}"#,
        "Input for get_installed_applications_inventory: no parameters required");

    r.register("get_installed_applications_inventory_output",
        r#"{"apps": {"type": "array", "items": {"type": "string"}}, "raw": {"type": "string"}}"#,
        "Output from get_installed_applications_inventory: installed apps list");

    r.register("get_disk_health_input",
        r#"{}"#,
        "Input for get_disk_health: no parameters required");

    r.register("get_disk_health_output",
        r#"{"healthy": {"type": "boolean"}, "raw": {"type": "string"}}"#,
        "Output from get_disk_health: disk health status");

    r
}
