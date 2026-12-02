use super::kernel_bridge::CognitionSystemOutput;

#[derive(Debug, Clone)]
pub struct KernelCall {
    pub raw_input: String,
    pub trace_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct KernelCallResult {
    pub output: CognitionSystemOutput,
    pub trace_id: String,
}

impl KernelCall {
    pub fn new(raw_input: &str) -> Self {
        KernelCall {
            raw_input: raw_input.to_string(),
            trace_id: None,
        }
    }

    pub fn with_trace_id(raw_input: &str, trace_id: &str) -> Self {
        KernelCall {
            raw_input: raw_input.to_string(),
            trace_id: Some(trace_id.to_string()),
        }
    }
}
