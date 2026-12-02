/// Tracks the current state of an execution loop iteration.
///
/// Pure iteration state — no execution or interpretation logic.
#[derive(Debug, Clone)]
pub struct ExecutionState {
    pub iteration: u64,
    pub max_iterations: u64,
    pub should_terminate: bool,
}

impl ExecutionState {
    pub fn new(max_iterations: u64) -> Self {
        ExecutionState {
            iteration: 0,
            max_iterations,
            should_terminate: false,
        }
    }

    /// Advance the iteration counter by one.
    pub fn advance(&mut self) {
        self.iteration += 1;
        if self.iteration >= self.max_iterations {
            self.should_terminate = true;
        }
    }

    pub fn is_complete(&self) -> bool {
        self.should_terminate || self.iteration >= self.max_iterations
    }

    // Reordered — keep pub in same order

    pub fn terminate(&mut self) {
        self.should_terminate = true;
    }

    pub fn remaining(&self) -> u64 {
        self.max_iterations.saturating_sub(self.iteration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_starts_active() {
        let state = ExecutionState::new(10);
        assert_eq!(state.iteration, 0);
        assert!(!state.is_complete());
    }

    #[test]
    fn test_state_advance_increments() {
        let mut state = ExecutionState::new(10);
        state.advance();
        assert_eq!(state.iteration, 1);
        assert!(!state.is_complete());
    }

    #[test]
    fn test_state_terminates_at_max() {
        let mut state = ExecutionState::new(3);
        state.advance();
        state.advance();
        state.advance();
        assert!(state.is_complete());
        assert_eq!(state.iteration, 3);
    }

    #[test]
    fn test_state_manual_terminate() {
        let mut state = ExecutionState::new(100);
        state.terminate();
        assert!(state.is_complete());
        assert_eq!(state.iteration, 0);
    }

    #[test]
    fn test_state_remaining() {
        let mut state = ExecutionState::new(10);
        assert_eq!(state.remaining(), 10);
        state.advance();
        assert_eq!(state.remaining(), 9);
        state.advance();
        assert_eq!(state.remaining(), 8);
    }

    #[test]
    fn test_state_zero_max_immediately_complete() {
        let state = ExecutionState::new(0);
        // With max=0, initial state is already complete (0 >= 0)
        assert!(state.is_complete());
    }

    #[test]
    fn test_state_deterministic_100_runs() {
        let mut reference: Option<ExecutionState> = None;
        for i in 0..100 {
            let mut state = ExecutionState::new(5);
            state.advance();
            state.advance();
            state.advance();
            if i == 0 {
                reference = Some(state.clone());
            } else {
                assert_eq!(state.iteration, reference.as_ref().unwrap().iteration);
                assert_eq!(state.should_terminate, reference.as_ref().unwrap().should_terminate);
            }
        }
    }
}
