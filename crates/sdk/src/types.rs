#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub struct Context {
    pub now_ms: u64,
}

#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum ModuleEvent {
    #[default]
    Nothing,
    Strike,
    Solved,
}

pub struct Seeds {
    pub rules: u64,
    pub puzzle: u64,
}
