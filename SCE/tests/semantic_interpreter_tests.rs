use strata_kill_test::cognition::semantic_interpreter::*;

#[test]
fn test_deterministic_output_identical_input() {
    let a = interpret("find all nodes with Person type");
    let b = interpret("find all nodes with Person type");
    assert_eq!(a.intent.id, b.intent.id);
    assert_eq!(a.intent.intent_type, b.intent.intent_type);
    assert_eq!(a.explanation, b.explanation);
    assert_eq!(a.query, b.query);
}

#[test]
fn test_classification_query_graph() {
    let res = interpret("show me nodes with edges");
    assert_eq!(res.intent.intent_type, IntentType::QueryGraph);
}

#[test]
fn test_classification_query_ontology() {
    let res = interpret("what ontology types exist");
    assert_eq!(res.intent.intent_type, IntentType::QueryOntology);
}

#[test]
fn test_classification_query_semantic() {
    let res = interpret("semantic query for patterns");
    assert_eq!(res.intent.intent_type, IntentType::QuerySemantic);
}

#[test]
fn test_classification_describe_node() {
    let res = interpret("describe node 42");
    assert_eq!(res.intent.intent_type, IntentType::DescribeNode);
}

#[test]
fn test_classification_describe_graph() {
    let res = interpret("describe graph");
    assert_eq!(res.intent.intent_type, IntentType::DescribeGraph);
}

#[test]
fn test_classification_unknown() {
    let res = interpret("hello world foo bar");
    assert_eq!(res.intent.intent_type, IntentType::Unknown);
}

#[test]
fn test_entity_extraction_correctness() {
    let res = interpret("find Person named Alice");
    assert!(res.intent.extracted_entities.contains_key("Person"));
    assert!(res.intent.extracted_entities.contains_key("Alice"));
}

#[test]
fn test_property_extraction_correctness() {
    let res = interpret("filter age:25 city:London");
    assert_eq!(res.intent.extracted_properties.get("age").unwrap(), "25");
    assert_eq!(res.intent.extracted_properties.get("city").unwrap(), "London");
}

#[test]
fn test_node_id_parsing() {
    let res = interpret("describe node 7");
    let q = res.query.unwrap();
    assert_eq!(q.nodes, Some(vec![7]));
}

#[test]
fn test_explanation_determinism() {
    let a = interpret("describe node 99");
    let b = interpret("describe node 99");
    assert_eq!(a.explanation, b.explanation);
}

#[test]
fn test_no_mutation_of_input_string() {
    let input = "describe node 42".to_string();
    let _ = interpret(&input);
    assert_eq!(input, "describe node 42");
}

#[test]
fn test_ordering_stability_extracted_entities() {
    let res = interpret("find Alice Bob Charlie");
    let keys: Vec<&String> = res.intent.extracted_entities.keys().collect();
    for i in 1..keys.len() {
        assert!(keys[i - 1] < keys[i], "Entities not sorted");
    }
}

#[test]
fn test_multi_word_input_handling() {
    let res = interpret("describe node 100 with all available properties");
    assert_eq!(res.intent.intent_type, IntentType::DescribeNode);
    let q = res.query.unwrap();
    assert_eq!(q.nodes, Some(vec![100]));
}

#[test]
fn test_mixed_case_determinism() {
    let a = interpret("Describe Node 5");
    let b = interpret("describe node 5");
    assert_eq!(a.intent.intent_type, IntentType::DescribeNode);
    assert_eq!(b.intent.intent_type, IntentType::DescribeNode);
    assert_eq!(a.query, b.query);
}

#[test]
fn test_whitespace_invariance_rules() {
    let a = interpret("  find  nodes  ");
    let b = interpret("find nodes");
    assert_eq!(a.intent.intent_type, b.intent.intent_type);
}

#[test]
fn test_regression_all_intent_types() {
    assert_eq!(interpret("find nodes").intent.intent_type, IntentType::QueryGraph);
    assert_eq!(interpret("ontology list").intent.intent_type, IntentType::QueryOntology);
    assert_eq!(interpret("semantic patterns").intent.intent_type, IntentType::QuerySemantic);
    assert_eq!(interpret("describe node 1").intent.intent_type, IntentType::DescribeNode);
    assert_eq!(interpret("describe").intent.intent_type, IntentType::DescribeGraph);
    assert_eq!(interpret("xyzzy").intent.intent_type, IntentType::Unknown);
}

#[test]
fn test_stability_100_runs() {
    let first = interpret("describe node 42 with age:30");
    for _ in 0..100 {
        let next = interpret("describe node 42 with age:30");
        assert_eq!(first.intent.id, next.intent.id);
        assert_eq!(first.intent.intent_type, next.intent.intent_type);
        assert_eq!(first.explanation, next.explanation);
        assert_eq!(first.query, next.query);
        assert_eq!(first.intent.extracted_entities, next.intent.extracted_entities);
        assert_eq!(first.intent.extracted_properties, next.intent.extracted_properties);
    }
}

#[test]
fn test_roundtrip_serialization() {
    let res = interpret("find Person with age:30");
    let json = serde_json::to_string(&res).unwrap();
    let parsed: SemanticResponse = serde_json::from_str(&json).unwrap();
    assert_eq!(res.intent.id, parsed.intent.id);
    assert_eq!(res.intent.intent_type, parsed.intent.intent_type);
    assert_eq!(res.intent.raw_input, parsed.intent.raw_input);
    assert_eq!(res.intent.extracted_entities, parsed.intent.extracted_entities);
    assert_eq!(res.intent.extracted_properties, parsed.intent.extracted_properties);
    assert_eq!(res.explanation, parsed.explanation);
    assert_eq!(res.query, parsed.query);
}

#[test]
fn test_roundtrip_serialization_unknown() {
    let res = interpret("gibberish input here");
    let json = serde_json::to_string(&res).unwrap();
    let parsed: SemanticResponse = serde_json::from_str(&json).unwrap();
    assert_eq!(res.intent.intent_type, IntentType::Unknown);
    assert_eq!(parsed.intent.intent_type, IntentType::Unknown);
}

#[test]
fn test_deep_traversal() {
    let res = interpret("find deep nodes");
    assert_eq!(res.intent.intent_type, IntentType::QueryGraph);
    let q = res.query.unwrap();
    assert_eq!(q.depth, Some(3));
}

#[test]
fn test_empty_input() {
    let res = interpret("");
    assert_eq!(res.intent.intent_type, IntentType::Unknown);
    assert!(res.query.is_none());
    assert!(res.explanation.contains("Unknown"));
}

#[test]
fn test_describe_graph_not_describe_node() {
    let res = interpret("describe");
    assert_eq!(res.intent.intent_type, IntentType::DescribeGraph);
    assert_ne!(res.intent.intent_type, IntentType::DescribeNode);
}
