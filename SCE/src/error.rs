use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Suggestion {
    None,
    DidYouMean(String),
    AvailableOptions(Vec<String>),
    CheckConfig(String),
    Retry,
}

impl Suggestion {
    pub fn message(&self) -> String {
        match self {
            Suggestion::None => String::new(),
            Suggestion::DidYouMean(s) => format!("Did you mean '{}'?", s),
            Suggestion::AvailableOptions(opts) => {
                if opts.is_empty() {
                    "No options available.".to_string()
                } else {
                    format!("Available: {}", opts.join(", "))
                }
            }
            Suggestion::CheckConfig(s) => format!("Check configuration: {}", s),
            Suggestion::Retry => "Try again.".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum KernelError {
    DuplicateNodeId {
        id: u64,
        suggestion: Suggestion,
    },
    DuplicateEdgeId {
        id: u64,
        suggestion: Suggestion,
    },
    NodeNotFound {
        id: u64,
        available: Vec<u64>,
        suggestion: Suggestion,
    },
    EdgeNotFound {
        id: u64,
        available: Vec<u64>,
        suggestion: Suggestion,
    },
    ValidationFailed {
        errors: Vec<String>,
        suggestion: Suggestion,
    },
}

impl KernelError {
    pub fn suggestion(&self) -> &Suggestion {
        match self {
            KernelError::DuplicateNodeId { suggestion, .. } => suggestion,
            KernelError::DuplicateEdgeId { suggestion, .. } => suggestion,
            KernelError::NodeNotFound { suggestion, .. } => suggestion,
            KernelError::EdgeNotFound { suggestion, .. } => suggestion,
            KernelError::ValidationFailed { suggestion, .. } => suggestion,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterpreterError {
    EmptyInput {
        suggestion: Suggestion,
    },
    UnknownIntent {
        input: String,
        suggestion: Suggestion,
    },
    LlmUnavailable {
        reason: String,
        suggestion: Suggestion,
    },
    LlmParseError {
        raw_response: String,
        suggestion: Suggestion,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionError {
    UnknownCommandType {
        command_type: String,
        suggestion: Suggestion,
    },
    NodeNotFound {
        id: u64,
        available: Vec<u64>,
        suggestion: Suggestion,
    },
    EdgeNotFound {
        id: u64,
        available: Vec<u64>,
        suggestion: Suggestion,
    },
    InvalidPayload {
        reason: String,
        suggestion: Suggestion,
    },
    CommandFailed {
        command_id: String,
        reason: String,
        suggestion: Suggestion,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyError {
    RuleNotFound {
        rule_id: String,
        suggestion: Suggestion,
    },
    RuleParseError {
        line: usize,
        reason: String,
        suggestion: Suggestion,
    },
    NoRulesLoaded {
        path: String,
        suggestion: Suggestion,
    },
    RuleLoadFailed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageError {
    IoError {
        path: String,
        reason: String,
        suggestion: Suggestion,
    },
    SerializationError {
        reason: String,
        suggestion: Suggestion,
    },
    NotFound {
        id: String,
        suggestion: Suggestion,
    },
    CorruptionDetected {
        offset: u64,
        suggestion: Suggestion,
    },
}

impl std::fmt::Display for KernelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KernelError::DuplicateNodeId { id, .. } => write!(f, "Duplicate node ID: {}", id),
            KernelError::DuplicateEdgeId { id, .. } => write!(f, "Duplicate edge ID: {}", id),
            KernelError::NodeNotFound { id, .. } => write!(f, "Node not found: {}", id),
            KernelError::EdgeNotFound { id, .. } => write!(f, "Edge not found: {}", id),
            KernelError::ValidationFailed { errors, .. } => write!(f, "Validation failed: {}", errors.join("; ")),
        }
    }
}

impl std::fmt::Display for InterpreterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InterpreterError::EmptyInput { .. } => write!(f, "Empty input"),
            InterpreterError::UnknownIntent { input, .. } => write!(f, "Unknown intent for input: {}", input),
            InterpreterError::LlmUnavailable { reason, .. } => write!(f, "LLM unavailable: {}", reason),
            InterpreterError::LlmParseError { .. } => write!(f, "Failed to parse LLM response"),
        }
    }
}

impl std::fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecutionError::UnknownCommandType { command_type, .. } => write!(f, "Unknown command type: {}", command_type),
            ExecutionError::NodeNotFound { id, .. } => write!(f, "Node not found: {}", id),
            ExecutionError::EdgeNotFound { id, .. } => write!(f, "Edge not found: {}", id),
            ExecutionError::InvalidPayload { reason, .. } => write!(f, "Invalid payload: {}", reason),
            ExecutionError::CommandFailed { command_id, reason, .. } => write!(f, "Command {} failed: {}", command_id, reason),
        }
    }
}

impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PolicyError::RuleNotFound { rule_id, .. } => write!(f, "Rule not found: {}", rule_id),
            PolicyError::RuleParseError { line, reason, .. } => write!(f, "Rule parse error at line {}: {}", line, reason),
            PolicyError::NoRulesLoaded { path, .. } => write!(f, "No rules loaded from: {}", path),
            PolicyError::RuleLoadFailed(reason) => write!(f, "Rule load failed: {}", reason),
        }
    }
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageError::IoError { path, reason, .. } => write!(f, "IO error at {}: {}", path, reason),
            StorageError::SerializationError { reason, .. } => write!(f, "Serialization error: {}", reason),
            StorageError::NotFound { id, .. } => write!(f, "Not found: {}", id),
            StorageError::CorruptionDetected { offset, .. } => write!(f, "Corruption detected at offset {}", offset),
        }
    }
}

impl std::error::Error for KernelError {}
impl std::error::Error for InterpreterError {}
impl std::error::Error for ExecutionError {}
impl std::error::Error for PolicyError {}
impl std::error::Error for StorageError {}

pub fn suggest_similar<T: AsRef<str>>(input: &str, options: &[T]) -> Suggestion {
    let input_lower = input.to_lowercase();
    let mut best_match: Option<(usize, &str)> = None;

    for opt in options {
        let opt_str = opt.as_ref();
        let opt_lower = opt_str.to_lowercase();
        let dist = levenshtein(&input_lower, &opt_lower);
        if best_match.is_none() || dist < best_match.unwrap().0 {
            best_match = Some((dist, opt_str));
        }
    }

    match best_match {
        Some((dist, s)) if dist <= 3 => Suggestion::DidYouMean(s.to_string()),
        _ => {
            let opts: Vec<String> = options.iter().take(5).map(|o| o.as_ref().to_string()).collect();
            Suggestion::AvailableOptions(opts)
        }
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a_len = a.len();
    let b_len = b.len();
    if a_len == 0 { return b_len; }
    if b_len == 0 { return a_len; }

    let mut prev: Vec<usize> = (0..=b_len).collect();
    let mut curr: Vec<usize> = vec![0; b_len + 1];

    for i in 1..=a_len {
        curr[0] = i;
        for j in 1..=b_len {
            let cost = if a.as_bytes()[i - 1] == b.as_bytes()[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[b_len]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_suggestion_message() {
        assert_eq!(Suggestion::None.message(), "");
        assert_eq!(Suggestion::DidYouMean("node 4".into()).message(), "Did you mean 'node 4'?");
        assert_eq!(Suggestion::AvailableOptions(vec!["a".into(), "b".into()]).message(), "Available: a, b");
        assert_eq!(Suggestion::Retry.message(), "Try again.");
    }

    #[test]
    fn test_kernel_error_display() {
        let err = KernelError::NodeNotFound { id: 42, available: vec![1, 2], suggestion: Suggestion::None };
        assert_eq!(format!("{}", err), "Node not found: 42");
    }

    #[test]
    fn test_suggest_similar_exact() {
        let opts = vec!["node", "edge", "graph"];
        let s = suggest_similar("node", &opts);
        assert!(matches!(s, Suggestion::DidYouMean(ref m) if m == "node"));
    }

    #[test]
    fn test_suggest_similar_close() {
        let opts = vec!["node", "edge", "graph"];
        let s = suggest_similar("nod", &opts);
        assert!(matches!(s, Suggestion::DidYouMean(ref m) if m == "node"));
    }

    #[test]
    fn test_suggest_similar_far() {
        let opts = vec!["node", "edge", "graph"];
        let s = suggest_similar("xyz", &opts);
        assert!(matches!(s, Suggestion::AvailableOptions(_)));
    }

    #[test]
    fn test_levenshtein() {
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("", "abc"), 3);
        assert_eq!(levenshtein("abc", "abc"), 0);
    }

    #[test]
    fn test_all_errors_serializable() {
        let kernel = KernelError::DuplicateNodeId { id: 1, suggestion: Suggestion::None };
        let interpreter = InterpreterError::EmptyInput { suggestion: Suggestion::None };
        let execution = ExecutionError::UnknownCommandType { command_type: "Foo".into(), suggestion: Suggestion::None };
        let policy = PolicyError::RuleNotFound { rule_id: "R1".into(), suggestion: Suggestion::None };
        let storage = StorageError::NotFound { id: "s1".into(), suggestion: Suggestion::None };
        for json in [
            serde_json::to_string(&kernel).unwrap(),
            serde_json::to_string(&interpreter).unwrap(),
            serde_json::to_string(&execution).unwrap(),
            serde_json::to_string(&policy).unwrap(),
            serde_json::to_string(&storage).unwrap(),
        ] {
            assert!(!json.is_empty());
        }
    }
}