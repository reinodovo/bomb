use crate::{host::Host, *};

#[derive(Default)]
pub(crate) struct MockHost {
    pub(crate) now_ms: u64,
    pub(crate) strikes: u32,
    pub(crate) solves: u32,
}

#[derive(Default)]
pub(crate) struct MockState {
    pub(crate) event: ModuleEvent,
    pub(crate) ctx: Context,
    pub(crate) input: u32,
    pub(crate) output: u32,
}

#[derive(Default)]
pub(crate) struct MockHardware {
    pub(crate) read: u32,
    pub(crate) written: u32,
}

impl Hardware<MockState, Bus> for MockHardware {
    fn new(_: Bus) -> Self {
        MockHardware::default()
    }

    fn read(&mut self, state: &mut MockState) {
        self.read = state.input;
    }

    fn write(&mut self, state: &MockState) {
        self.written = state.output;
    }
}

pub(crate) struct MockModule {
    pub(crate) rules_first_rng: u64,
    pub(crate) puzzle_first_rng: u64,
}

impl Module for MockModule {
    type Rules = u64;
    type State = MockState;
    type Hardware = MockHardware;

    fn rules(rng: &mut Rng) -> Self::Rules {
        rng.next_u64()
    }

    fn new(rules: Self::Rules, mut rng: Rng, state: &mut Self::State) -> Self {
        state.output = state.input + 1;
        Self {
            rules_first_rng: rules,
            puzzle_first_rng: rng.next_u64(),
        }
    }

    fn update(&mut self, ctx: Context, state: &mut Self::State) -> ModuleEvent {
        state.output = state.input + 1;
        state.ctx = ctx;
        state.event
    }
}

impl Host for MockHost {
    fn now_ms(&self) -> u64 {
        self.now_ms
    }

    fn strike(&mut self) {
        self.strikes += 1;
    }

    fn solved(&mut self) {
        self.solves += 1;
    }
}
