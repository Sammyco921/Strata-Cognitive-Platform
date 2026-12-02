use super::state::ExecutionState;

/// Deterministic execution loop for structured model response processing.
///
/// Foundation only — wraps iteration state and provides a `step()` boundary.
/// Actual tool execution and response processing will be wired in a later version.
pub struct ExecutionLoop {
    state: ExecutionState,
}

impl ExecutionLoop {
    pub fn new(max_iterations: u64) -> Self {
        ExecutionLoop {
            state: ExecutionState::new(max_iterations),
        }
    }

    /// Advance one iteration. Returns false if the loop is already complete.
    /// Returns true after a valid advance, even if this advance reached max_iterations.
    /// Foundation — the step logic (execute tool, gather result) is deferred.
    pub fn step(&mut self) -> bool {
        if self.state.is_complete() {
            return false;
        }
        self.state.advance();
        true
    }

    pub fn state(&self) -> &ExecutionState {
        &self.state
    }

    pub fn reset(&mut self, max_iterations: u64) {
        self.state = ExecutionState::new(max_iterations);
    }

    pub fn is_running(&self) -> bool {
        !self.state.is_complete()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_loop_steps_up_to_max() {
        let mut loop_ = ExecutionLoop::new(3);
        assert!(loop_.is_running());
        assert!(loop_.step());
        assert!(loop_.step());
        assert!(loop_.step());
        assert!(!loop_.step()); // returns false once complete
        assert!(!loop_.is_running());
    }

    #[test]
    fn test_loop_zero_max() {
        let mut loop_ = ExecutionLoop::new(0);
        assert!(!loop_.step());
    }

    #[test]
    fn test_loop_reset() {
        let mut loop_ = ExecutionLoop::new(3);
        loop_.step();
        loop_.step();
        assert!(!loop_.state().is_complete());
        loop_.reset(5);
        assert!(loop_.is_running());
        assert_eq!(loop_.state().iteration, 0);
        assert_eq!(loop_.state().max_iterations, 5);
    }

    #[test]
    fn test_loop_exact_max_steps() {
        let mut loop_ = ExecutionLoop::new(5);
        for _ in 0..5 {
            assert!(loop_.step(), "expected step to return true within range");
        }
        assert!(!loop_.step(), "expected step to return false after max");
    }

    #[test]
    fn test_loop_state_reflects_iteration() {
        let mut loop_ = ExecutionLoop::new(10);
        loop_.step();
        loop_.step();
        assert_eq!(loop_.state().iteration, 2);
    }

    #[test]
    fn test_loop_deterministic_100_steps() {
        let mut reference: Option<u64> = None;
        for i in 0..100 {
            let mut loop_ = ExecutionLoop::new(5);
            loop_.step();
            loop_.step();
            let iter = loop_.state().iteration;
            if i == 0 {
                reference = Some(iter);
            } else {
                assert_eq!(iter, reference.unwrap(), "run {}: iteration mismatch", i);
            }
        }
    }
}
