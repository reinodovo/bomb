use crate::{
    Bus, Context, ControllerHost, Hardware, Host, Module, ModuleEvent, Rng, SeedableRng, Seeds,
};

pub struct Runner<M: Module, H: Host = ControllerHost> {
    pub(crate) module: M,
    pub(crate) host: H,
    pub(crate) hardware: M::Hardware,
    pub(crate) state: M::State,
}

impl<M: Module, H: Host> Runner<M, H> {
    pub fn new(host: H, seeds: Seeds) -> Self {
        let mut state = M::State::default();
        let mut hardware = M::Hardware::new(Bus);
        let mut rules_rng = Rng::seed_from_u64(seeds.rules);
        let puzzle_rng = Rng::seed_from_u64(seeds.puzzle);

        let rules = M::rules(&mut rules_rng);

        hardware.read(&mut state);
        let module = M::new(rules, puzzle_rng, &mut state);
        hardware.write(&state);

        Self {
            module,
            hardware,
            state,
            host,
        }
    }

    pub fn tick(&mut self) {
        let ctx = Context {
            now_ms: self.host.now_ms(),
        };

        self.hardware.read(&mut self.state);
        let event = self.module.update(ctx, &mut self.state);
        self.hardware.write(&self.state);

        match event {
            ModuleEvent::Nothing => {}
            ModuleEvent::Strike => self.host.strike(),
            ModuleEvent::Solved => self.host.solved(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Rng, RngCore, SeedableRng,
        testing::{MockHost, MockModule},
    };

    const SEEDS: Seeds = Seeds {
        rules: 0,
        puzzle: 1,
    };

    #[test]
    fn module_events_reports_correctly() {
        let events = [
            ModuleEvent::Nothing,
            ModuleEvent::Strike,
            ModuleEvent::Solved,
        ];
        for event in events {
            let mut runner = Runner::<MockModule, MockHost>::new(MockHost::default(), SEEDS);
            runner.state.event = event;
            runner.tick();
            match event {
                ModuleEvent::Nothing => {
                    assert_eq!(runner.host.strikes, 0);
                    assert_eq!(runner.host.solves, 0);
                }
                ModuleEvent::Strike => {
                    assert_eq!(runner.host.strikes, 1);
                    assert_eq!(runner.host.solves, 0);
                }
                ModuleEvent::Solved => {
                    assert_eq!(runner.host.strikes, 0);
                    assert_eq!(runner.host.solves, 1);
                }
            }
        }
    }

    #[test]
    fn module_receives_correct_context() {
        let now_ms = 278u64;
        let mut runner = Runner::<MockModule, MockHost>::new(
            MockHost {
                now_ms,
                ..MockHost::default()
            },
            SEEDS,
        );
        runner.tick();
        assert_eq!(runner.state.ctx, Context { now_ms });
    }

    #[test]
    fn rules_and_puzzle_rngs_are_sent_correctly() {
        let runner = Runner::<MockModule, MockHost>::new(MockHost::default(), SEEDS);
        assert_eq!(
            runner.module.rules_first_rng,
            Rng::seed_from_u64(SEEDS.rules).next_u64()
        );
        assert_eq!(
            runner.module.puzzle_first_rng,
            Rng::seed_from_u64(SEEDS.puzzle).next_u64()
        );
    }

    #[test]
    fn hardware_runs_before_and_after_update() {
        let mut runner = Runner::<MockModule, MockHost>::new(MockHost::default(), SEEDS);
        assert_eq!(runner.hardware.written, 1);
        runner.state.input = runner.state.output;
        runner.tick();
        assert_eq!(runner.hardware.written, 2);
    }
}
