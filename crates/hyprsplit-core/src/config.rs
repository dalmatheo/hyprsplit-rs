pub const MIN_COUNT: u32 = 1;
pub const MAX_COUNT: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitConfig {
    pub count: u32,
    pub keep_focused: bool,
    pub enable_notifications: bool,
    pub enable_persistent_workspaces: bool,
    pub enable_wrapping: bool,
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self {
            count: 5,
            keep_focused: false,
            enable_notifications: false,
            enable_persistent_workspaces: true,
            enable_wrapping: true,
        }
    }
}

impl SplitConfig {
    pub fn sanitized(self) -> Self {
        Self {
            count: self.count.clamp(MIN_COUNT, MAX_COUNT),
            ..self
        }
    }
}
