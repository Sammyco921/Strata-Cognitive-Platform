//! # Metrics — Phase L
//!
//! Runtime metrics collection.
//!
//! ## Metrics
//!
//! - Intent throughput
//! - Execution latency
//! - Tool success/failure rate
//! - Queue depth
//! - Session count
//!
//! ## Rules
//!
//! - Purely observational
//! - Never affects execution path

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A single recorded metric data point.
#[derive(Debug, Clone)]
pub struct MetricPoint {
    pub name: String,
    pub value: f64,
    pub timestamp: u64,
    pub labels: Vec<(String, String)>,
}

/// A counter metric (cumulative).
#[derive(Debug, Clone)]
pub struct Counter {
    name: String,
    value: u64,
    #[allow(dead_code)]
    labels: Vec<(String, String)>,
}

impl Counter {
    pub fn new(name: &str, labels: Vec<(String, String)>) -> Self {
        Counter {
            name: name.to_string(),
            value: 0,
            labels,
        }
    }

    pub fn increment(&mut self) {
        self.value += 1;
    }

    pub fn add(&mut self, delta: u64) {
        self.value += delta;
    }

    pub fn value(&self) -> u64 {
        self.value
    }
}

/// A histogram metric for tracking distributions.
#[derive(Debug, Clone)]
pub struct Histogram {
    name: String,
    buckets: Vec<f64>,
    counts: Vec<u64>,
    total: u64,
    sum: f64,
}

impl Histogram {
    pub fn new(name: &str, buckets: Vec<f64>) -> Self {
        let count = buckets.len();
        Histogram {
            name: name.to_string(),
            buckets,
            counts: vec![0; count + 1],
            total: 0,
            sum: 0.0,
        }
    }

    pub fn observe(&mut self, value: f64) {
        self.total += 1;
        self.sum += value;
        for (i, bucket) in self.buckets.iter().enumerate() {
            if value <= *bucket {
                self.counts[i] += 1;
                return;
            }
        }
        self.counts[self.buckets.len()] += 1;
    }

    pub fn count(&self) -> u64 {
        self.total
    }

    pub fn average(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.sum / self.total as f64
        }
    }
}

/// Runtime metrics collector.
pub struct MetricsCollector {
    counters: Vec<Counter>,
    histograms: Vec<Histogram>,
    points: Vec<MetricPoint>,
}

impl MetricsCollector {
    pub fn new() -> Self {
        MetricsCollector {
            counters: Vec::new(),
            histograms: Vec::new(),
            points: Vec::new(),
        }
    }

    /// Record a metric data point.
    pub fn record_metric(&mut self, name: &str, value: f64, labels: Vec<(String, String)>) {
        self.points.push(MetricPoint {
            name: name.to_string(),
            value,
            timestamp: now_millis(),
            labels,
        });
    }

    /// Get or create a counter.
    pub fn counter(&mut self, name: &str) -> &mut Counter {
        let pos = self.counters.iter().position(|c| c.name == name);
        if let Some(idx) = pos {
            return &mut self.counters[idx];
        }
        self.counters.push(Counter::new(name, vec![]));
        self.counters.last_mut().unwrap()
    }

    /// Get or create a histogram.
    pub fn histogram(&mut self, name: &str, buckets: Vec<f64>) -> &mut Histogram {
        let pos = self.histograms.iter().position(|h| h.name == name);
        if let Some(idx) = pos {
            return &mut self.histograms[idx];
        }
        self.histograms.push(Histogram::new(name, buckets));
        self.histograms.last_mut().unwrap()
    }

    /// Take a snapshot of all current metrics.
    pub fn snapshot_metrics(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            counters: self.counters.iter().map(|c| (c.name.clone(), c.value)).collect(),
            histograms: self
                .histograms
                .iter()
                .map(|h| (h.name.clone(), h.average()))
                .collect(),
            points: self.points.clone(),
        }
    }

    /// Export metrics to a string for logging.
    pub fn export_metrics(&self) -> String {
        let snapshot = self.snapshot_metrics();
        let mut lines = Vec::new();
        for (name, value) in &snapshot.counters {
            lines.push(format!("counter {} = {}", name, value));
        }
        for (name, avg) in &snapshot.histograms {
            lines.push(format!("histogram {} avg = {:.2}", name, avg));
        }
        lines.join("\n")
    }
}

/// A snapshot of all metrics at a point in time.
#[derive(Debug, Clone)]
pub struct MetricsSnapshot {
    pub counters: Vec<(String, u64)>,
    pub histograms: Vec<(String, f64)>,
    pub points: Vec<MetricPoint>,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::from_secs(0))
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_counter_increment() {
        let mut collector = MetricsCollector::new();
        let counter = collector.counter("intents_processed");
        counter.increment();
        counter.increment();
        assert_eq!(counter.value(), 2);
    }

    #[test]
    fn test_counter_add() {
        let mut collector = MetricsCollector::new();
        let counter = collector.counter("events_received");
        counter.add(10);
        assert_eq!(counter.value(), 10);
    }

    #[test]
    fn test_histogram() {
        let mut collector = MetricsCollector::new();
        let hist = collector.histogram("execution_latency", vec![10.0, 50.0, 100.0]);
        hist.observe(5.0);
        hist.observe(30.0);
        hist.observe(200.0);
        assert_eq!(hist.count(), 3);
        assert!((hist.average() - 78.33).abs() < 0.1);
    }

    #[test]
    fn test_record_metric() {
        let mut collector = MetricsCollector::new();
        collector.record_metric("cpu_usage", 45.5, vec![("core".into(), "0".into())]);
        let snapshot = collector.snapshot_metrics();
        assert_eq!(snapshot.points.len(), 1);
    }

    #[test]
    fn test_export_metrics() {
        let mut collector = MetricsCollector::new();
        let c = collector.counter("test_count");
        c.increment();
        let h = collector.histogram("test_latency", vec![1.0, 10.0]);
        h.observe(5.0);
        let export = collector.export_metrics();
        assert!(export.contains("test_count"));
        assert!(export.contains("test_latency"));
    }

    #[test]
    fn test_snapshot_consistency() {
        let mut collector = MetricsCollector::new();
        collector.counter("c1").increment();
        collector.counter("c2").add(5);
        collector.histogram("h1", vec![1.0, 10.0]).observe(3.0);
        let snap = collector.snapshot_metrics();
        assert_eq!(snap.counters.len(), 2);
        assert_eq!(snap.histograms.len(), 1);
    }
}
