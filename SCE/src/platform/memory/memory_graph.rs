use crate::platform::memory::memory_node::{MemoryNode, MemoryType};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type TopicKey = String;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryGraph {
    pub nodes: BTreeMap<String, MemoryNode>,
    pub edges: Vec<(String, String)>,
    pub reverse_index: BTreeMap<TopicKey, Vec<String>>,
    sequence_counter: u64,
}

impl MemoryGraph {
    pub fn new() -> Self {
        MemoryGraph {
            nodes: BTreeMap::new(),
            edges: Vec::new(),
            reverse_index: BTreeMap::new(),
            sequence_counter: 0,
        }
    }

    pub fn add_node(
        &mut self,
        memory_type: MemoryType,
        content: &str,
        importance_score: f64,
    ) -> String {
        let seq = self.sequence_counter;
        self.sequence_counter += 1;

        let node_id = format!("mem_{}_{}", memory_type.label(), seq);

        let node = MemoryNode {
            node_id: node_id.clone(),
            content: content.to_string(),
            memory_type,
            importance_score,
            timestamp_sequence: seq,
            links: Vec::new(),
        };

        let topic_words = Self::extract_topic_words(content);
        for word in &topic_words {
            self.reverse_index
                .entry(word.clone())
                .or_default()
                .push(node_id.clone());
        }
        self.reverse_index
            .entry(node.memory_type.label().to_string())
            .or_default()
            .push(node_id.clone());

        self.nodes.insert(node_id.clone(), node);
        node_id
    }

    pub fn link_nodes(&mut self, from: &str, to: &str) {
        if !self.nodes.contains_key(from) || !self.nodes.contains_key(to) {
            return;
        }
        if let Some(node) = self.nodes.get_mut(from) {
            if !node.links.contains(&to.to_string()) {
                node.links.push(to.to_string());
                node.links.sort();
            }
        }
        let edge = (from.to_string(), to.to_string());
        if !self.edges.contains(&edge) {
            self.edges.push(edge);
        }
    }

    pub fn retrieve_by_topic(&self, topic: &str) -> Vec<&MemoryNode> {
        let tl = topic.to_lowercase();
        let mut seen = BTreeSet::new();
        let mut results = Vec::new();
        for (key, ids) in &self.reverse_index {
            if key.to_lowercase().contains(&tl) || tl.contains(&key.to_lowercase()) {
                for id in ids {
                    if seen.insert(id.clone()) {
                        if let Some(node) = self.nodes.get(id) {
                            results.push(node);
                        }
                    }
                }
            }
        }
        results.sort_by(|a, b| {
            b.importance_score
                .partial_cmp(&a.importance_score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.node_id.cmp(&b.node_id))
        });
        results
    }

    pub fn retrieve_by_node_id(&self, node_id: &str) -> Option<&MemoryNode> {
        self.nodes.get(node_id)
    }

    pub fn compute_relevance_scores(&self, node_ids: &[String]) -> Vec<(String, f64)> {
        let total = self.nodes.len().max(1);
        let mut scored: Vec<(String, f64)> = node_ids
            .iter()
            .filter_map(|id| {
                self.nodes.get(id).map(|node| {
                    let recency = node.timestamp_sequence as f64 / (total as f64 - 1.0).max(1.0);
                    let combined = node.importance_score * 0.7 + recency * 0.3;
                    (id.clone(), combined)
                })
            })
            .collect();
        scored.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });
        scored
    }

    pub fn prune_low_importance(&mut self, threshold: f64) -> usize {
        let to_remove: Vec<String> = self
            .nodes
            .values()
            .filter(|n| n.importance_score < threshold)
            .map(|n| n.node_id.clone())
            .collect();
        let count = to_remove.len();
        for id in &to_remove {
            self.nodes.remove(id);
            self.edges.retain(|(a, b)| a != id && b != id);
        }
        // Clean dangling links in remaining nodes
        let removed_set: BTreeSet<&str> = to_remove.iter().map(|s| s.as_str()).collect();
        for node in self.nodes.values_mut() {
            node.links.retain(|link| !removed_set.contains(link.as_str()));
        }
        self.rebuild_reverse_index();
        count
    }

    pub fn rebuild_reverse_index(&mut self) {
        self.reverse_index.clear();
        for node in self.nodes.values() {
            let topic_words = Self::extract_topic_words(&node.content);
            for word in &topic_words {
                self.reverse_index
                    .entry(word.clone())
                    .or_default()
                    .push(node.node_id.clone());
            }
            self.reverse_index
                .entry(node.memory_type.label().to_string())
                .or_default()
                .push(node.node_id.clone());
        }
    }

    pub fn extract_topic_words(content: &str) -> Vec<String> {
        let mut words: Vec<String> = content
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect();
        words.sort();
        words.dedup();
        words
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn sequence_counter(&self) -> u64 {
        self.sequence_counter
    }
}

impl Default for MemoryGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_node() {
        let mut g = MemoryGraph::new();
        let id = g.add_node(MemoryType::Observation, "test content", 0.5);
        assert!(g.nodes.contains_key(&id));
        assert_eq!(g.node_count(), 1);
    }

    #[test]
    fn test_add_node_indexes_topics() {
        let mut g = MemoryGraph::new();
        g.add_node(MemoryType::ExecutionResult, "tool search executed", 0.8);
        assert!(g.reverse_index.contains_key("tool"));
        assert!(g.reverse_index.contains_key("search"));
        assert!(g.reverse_index.contains_key("executed"));
        assert!(g.reverse_index.contains_key("execution_result"));
    }

    #[test]
    fn test_link_nodes() {
        let mut g = MemoryGraph::new();
        let a = g.add_node(MemoryType::Observation, "node a", 0.5);
        let b = g.add_node(MemoryType::Observation, "node b", 0.5);
        g.link_nodes(&a, &b);
        assert_eq!(g.edge_count(), 1);
        assert!(g.nodes[&a].links.contains(&b));
    }

    #[test]
    fn test_retrieve_by_topic() {
        let mut g = MemoryGraph::new();
        g.add_node(MemoryType::ExecutionResult, "tool search result", 0.9);
        g.add_node(MemoryType::Observation, "general note", 0.3);
        let results = g.retrieve_by_topic("tool");
        assert_eq!(results.len(), 1);
        assert!(results[0].content.contains("tool search"));
    }

    #[test]
    fn test_retrieve_by_node_id() {
        let mut g = MemoryGraph::new();
        let id = g.add_node(MemoryType::Observation, "test", 0.5);
        assert!(g.retrieve_by_node_id(&id).is_some());
        assert!(g.retrieve_by_node_id("nonexistent").is_none());
    }

    #[test]
    fn test_retrieve_by_topic_sorted_by_importance() {
        let mut g = MemoryGraph::new();
        g.add_node(MemoryType::Observation, "low importance data", 0.1);
        g.add_node(MemoryType::Observation, "high importance data", 0.9);
        let results = g.retrieve_by_topic("data");
        assert_eq!(results.len(), 2);
        assert!(results[0].importance_score >= results[1].importance_score);
    }

    #[test]
    fn test_prune_low_importance() {
        let mut g = MemoryGraph::new();
        g.add_node(MemoryType::Observation, "keep", 0.8);
        g.add_node(MemoryType::Observation, "remove", 0.2);
        g.add_node(MemoryType::Observation, "also keep", 0.6);
        assert_eq!(g.prune_low_importance(0.5), 1);
        assert_eq!(g.node_count(), 2);
    }

    #[test]
    fn test_prune_preserves_edges() {
        let mut g = MemoryGraph::new();
        let a = g.add_node(MemoryType::Observation, "keep a", 0.8);
        let b = g.add_node(MemoryType::Observation, "keep b", 0.7);
        let c = g.add_node(MemoryType::Observation, "remove c", 0.1);
        g.link_nodes(&a, &b);
        g.link_nodes(&a, &c);
        assert_eq!(g.prune_low_importance(0.5), 1);
        assert_eq!(g.edge_count(), 1);
    }

    #[test]
    fn test_rebuild_reverse_index() {
        let mut g = MemoryGraph::new();
        g.add_node(MemoryType::Observation, "hello world", 0.5);
        let count_before = g.reverse_index.len();
        g.reverse_index.clear();
        assert_eq!(g.reverse_index.len(), 0);
        g.rebuild_reverse_index();
        assert_eq!(g.reverse_index.len(), count_before);
    }

    #[test]
    fn test_extract_topic_words() {
        let words = MemoryGraph::extract_topic_words("Hello World!");
        assert!(words.contains(&"hello".to_string()));
        assert!(words.contains(&"world".to_string()));
        assert_eq!(words.len(), 2);
    }

    #[test]
    fn test_extract_topic_words_deterministic() {
        let a = MemoryGraph::extract_topic_words("foo bar baz");
        let b = MemoryGraph::extract_topic_words("foo bar baz");
        assert_eq!(a, b);
        let c = MemoryGraph::extract_topic_words("test query data");
        for _ in 0..100 {
            assert_eq!(MemoryGraph::extract_topic_words("foo bar baz"), a);
            assert_eq!(MemoryGraph::extract_topic_words("test query data"), c);
        }
    }

    #[test]
    fn test_compute_relevance_scores() {
        let mut g = MemoryGraph::new();
        let a = g.add_node(MemoryType::Observation, "first", 0.8);
        let b = g.add_node(MemoryType::Observation, "second", 0.4);
        let scores = g.compute_relevance_scores(&[a.clone(), b.clone()]);
        assert_eq!(scores.len(), 2);
        assert!(scores[0].1 >= scores[1].1);
    }

    #[test]
    fn test_100_run_determinism() {
        let mut reference = MemoryGraph::new();
        reference.add_node(MemoryType::Observation, "ref data", 0.7);
        reference.add_node(MemoryType::ExecutionResult, "ref exec", 0.9);
        reference.link_nodes("mem_observation_0", "mem_execution_result_1");

        for _ in 0..100 {
            let mut g = MemoryGraph::new();
            g.add_node(MemoryType::Observation, "ref data", 0.7);
            g.add_node(MemoryType::ExecutionResult, "ref exec", 0.9);
            g.link_nodes("mem_observation_0", "mem_execution_result_1");
            assert_eq!(g.node_count(), reference.node_count());
            assert_eq!(g.edge_count(), reference.edge_count());
            for (id, node) in &reference.nodes {
                let other = &g.nodes[id];
                assert_eq!(node.memory_type, other.memory_type);
                assert!((node.importance_score - other.importance_score).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn test_prune_deterministic() {
        let mut g1 = MemoryGraph::new();
        g1.add_node(MemoryType::Observation, "high", 0.9);
        g1.add_node(MemoryType::Observation, "low", 0.1);
        g1.add_node(MemoryType::Observation, "medium", 0.5);
        let c1 = g1.prune_low_importance(0.3);

        for _ in 0..100 {
            let mut g2 = MemoryGraph::new();
            g2.add_node(MemoryType::Observation, "high", 0.9);
            g2.add_node(MemoryType::Observation, "low", 0.1);
            g2.add_node(MemoryType::Observation, "medium", 0.5);
            let c2 = g2.prune_low_importance(0.3);
            assert_eq!(c1, c2);
            assert_eq!(g1.node_count(), g2.node_count());
        }
    }
}
