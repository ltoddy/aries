#[derive(Clone, Copy, Debug)]
pub struct ContextWindow {
    pub context_window: u64,
}

impl ContextWindow {
    pub fn new(context_window: u64) -> Self {
        Self { context_window }
    }

    pub fn auto_compact_threshold(&self) -> u64 {
        self.sixty_percent_threshold()
    }

    pub fn sixty_percent_threshold(&self) -> u64 {
        self.context_window / 10 * 6
    }

    pub fn sixty_five_percent_threshold(&self) -> u64 {
        self.context_window / 100 * 65
    }

    pub fn seventy_percent_threshold(&self) -> u64 {
        self.context_window / 10 * 7
    }

    pub fn seventy_five_percent_threshold(&self) -> u64 {
        self.context_window / 100 * 75
    }

    pub fn eighty_percent_threshold(&self) -> u64 {
        self.context_window / 10 * 8
    }
}
