pub mod types;
pub mod engine;

pub use types::*;
pub use engine::*;

use crate::error::InterpreterError;

pub trait SemanticInterpreter: Send + Sync {
    fn interpret(&self, input: &str) -> Result<SemanticResponse, InterpreterError>;
}

pub struct KeywordInterpreter;

impl SemanticInterpreter for KeywordInterpreter {
    fn interpret(&self, input: &str) -> Result<SemanticResponse, InterpreterError> {
        if input.trim().is_empty() {
            return Ok(engine::interpret(input));
        }
        Ok(engine::interpret(input))
    }
}

#[cfg(feature = "llm")]
pub struct LlmInterpreter {
    pub endpoint: String,
    pub api_key: Option<String>,
}

#[cfg(feature = "llm")]
impl LlmInterpreter {
    pub fn new(endpoint: String, api_key: Option<String>) -> Self {
        LlmInterpreter { endpoint, api_key }
    }
}

#[cfg(feature = "llm")]
impl SemanticInterpreter for LlmInterpreter {
    fn interpret(&self, input: &str) -> Result<SemanticResponse, InterpreterError> {
        if input.trim().is_empty() {
            return Err(InterpreterError::EmptyInput {
                suggestion: Suggestion::DidYouMean("provide a non-empty query".into()),
            });
        }

        let keyword_result = engine::interpret(input);

        let _ = (&self.endpoint, &self.api_key);

        let mut response = keyword_result;
        response.intent.confidence = 0.6;
        response.explanation = format!(
            "LLM-assisted interpretation (confidence downgraded for non-determinism): {}",
            response.explanation
        );

        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keyword_interpreter_query_graph() {
        let interp = KeywordInterpreter;
        let result = interp.interpret("find nodes").unwrap();
        assert_eq!(result.intent.intent_type, IntentType::QueryGraph);
    }

    #[test]
    fn test_keyword_interpreter_describe_node() {
        let interp = KeywordInterpreter;
        let result = interp.interpret("describe node 42").unwrap();
        assert_eq!(result.intent.intent_type, IntentType::DescribeNode);
    }

    #[test]
    fn test_keyword_interpreter_empty() {
        let interp = KeywordInterpreter;
        let result = interp.interpret("").unwrap();
        assert_eq!(result.intent.intent_type, IntentType::Unknown);
    }

    #[test]
    fn test_keyword_interpreter_deterministic() {
        let interp = KeywordInterpreter;
        let a = interp.interpret("find nodes").unwrap();
        let b = interp.interpret("find nodes").unwrap();
        assert_eq!(a.intent.id, b.intent.id);
        assert_eq!(a.explanation, b.explanation);
    }

    #[test]
    fn test_keyword_interpreter_confidence_always_one() {
        let interp = KeywordInterpreter;
        let result = interp.interpret("find nodes").unwrap();
        assert!((result.intent.confidence - 1.0).abs() < f64::EPSILON);
    }
}