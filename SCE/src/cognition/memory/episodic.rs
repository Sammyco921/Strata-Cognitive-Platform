use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::cognition::semantic_interpreter::types::IntentType;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpisodicMemory {
    pub trace_id: String,
    pub input: String,
    pub intent_type: IntentType,
    pub success: bool,
    pub coherence_score: f64,
    pub timestamp: u64,
    pub access_count: u64,
}

impl EpisodicMemory {
    pub fn new(
        trace_id: &str,
        input: &str,
        intent_type: IntentType,
        success: bool,
        coherence_score: f64,
        timestamp: u64,
    ) -> Self {
        EpisodicMemory {
            trace_id: trace_id.to_string(),
            input: input.to_string(),
            intent_type,
            success,
            coherence_score,
            timestamp,
            access_count: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticFact {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub confidence: f64,
    pub source_trace_id: String,
}

impl SemanticFact {
    pub fn new(
        subject: &str,
        predicate: &str,
        object: &str,
        confidence: f64,
        source_trace_id: &str,
    ) -> Self {
        SemanticFact {
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            object: object.to_string(),
            confidence,
            source_trace_id: source_trace_id.to_string(),
        }
    }
}

pub fn jaccard_similarity(a: &str, b: &str) -> f64 {
    let a_tokens: std::collections::BTreeSet<&str> = a.split_whitespace().collect();
    let b_tokens: std::collections::BTreeSet<&str> = b.split_whitespace().collect();

    if a_tokens.is_empty() && b_tokens.is_empty() {
        return 1.0;
    }
    if a_tokens.is_empty() || b_tokens.is_empty() {
        return 0.0;
    }

    let intersection = a_tokens.intersection(&b_tokens).count();
    let union = a_tokens.union(&b_tokens).count();

    intersection as f64 / union as f64
}

pub fn decay_factor(update_counter: u64, decay_rate: f64) -> f64 {
    let n = update_counter as f64;
    (-decay_rate * n).exp()
}

pub fn consolidate_episodic(memories: &mut Vec<EpisodicMemory>, decay_rate: f64, update_counter: u64) {
    let factor = decay_factor(update_counter, decay_rate);

    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut to_remove = Vec::new();

    for mem in memories.iter_mut() {
        mem.access_count = (mem.access_count as f64 * factor).ceil() as u64;
    }

    for i in 0..memories.len() {
        let input = memories[i].input.clone();
        let access_count = memories[i].access_count;
        if let Some(&first_idx) = seen.get(&input) {
            if access_count > memories[first_idx].access_count {
                memories[first_idx].access_count = access_count;
            }
            to_remove.push(i);
        } else {
            seen.insert(input, i);
        }
    }

    let mut offset = 0;
    for idx in to_remove {
        memories.remove(idx - offset);
        offset += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jaccard_identical() {
        assert_eq!(jaccard_similarity("find nodes", "find nodes"), 1.0);
    }

    #[test]
    fn test_jaccard_disjoint() {
        assert_eq!(jaccard_similarity("find nodes", "describe graph"), 0.0);
    }

    #[test]
    fn test_jaccard_partial() {
        let sim = jaccard_similarity("find nodes with type", "find nodes with Person");
        assert!(sim > 0.0 && sim < 1.0);
    }

    #[test]
    fn test_jaccard_empty() {
        assert_eq!(jaccard_similarity("", ""), 1.0);
        assert_eq!(jaccard_similarity("", "find"), 0.0);
    }

    #[test]
    fn test_decay_factor() {
        assert!((decay_factor(0, 0.1) - 1.0).abs() < 0.001);
        assert!(decay_factor(10, 0.1) < 1.0);
        assert!(decay_factor(100, 0.1) < 0.1);
    }

    #[test]
    fn test_episodic_memory_creation() {
        let mem = EpisodicMemory::new("t1", "find nodes", IntentType::QueryGraph, true, 1.0, 12345);
        assert_eq!(mem.trace_id, "t1");
        assert_eq!(mem.access_count, 1);
    }

    #[test]
    fn test_semantic_fact_creation() {
        let fact = SemanticFact::new("node 1", "type", "Person", 0.9, "t1");
        assert_eq!(fact.subject, "node 1");
        assert_eq!(fact.confidence, 0.9);
    }

    #[test]
    fn test_consolidate_removes_duplicates() {
        let mut memories = vec![
            EpisodicMemory::new("t1", "find nodes", IntentType::QueryGraph, true, 1.0, 100),
            EpisodicMemory::new("t2", "find nodes", IntentType::QueryGraph, true, 1.0, 200),
            EpisodicMemory::new("t3", "describe graph", IntentType::DescribeGraph, true, 1.0, 300),
        ];
        consolidate_episodic(&mut memories, 0.1, 10);
        assert_eq!(memories.len(), 2);
    }

    #[test]
    fn test_consolidate_empty() {
        let mut memories: Vec<EpisodicMemory> = vec![];
        consolidate_episodic(&mut memories, 0.1, 10);
        assert!(memories.is_empty());
    }
}