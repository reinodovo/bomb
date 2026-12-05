use crate::{Bus, Context, ModuleEvent, Rng};

pub trait Hardware<State, B> {
    fn new(bus: B) -> Self;
    fn read(&mut self, state: &mut State);
    fn write(&mut self, state: &State);
}

pub trait Module {
    type Rules;
    type State: Default;
    type Hardware: Hardware<Self::State, Bus>;

    fn rules(rng: &mut Rng) -> Self::Rules;
    fn new(rules: Self::Rules, rng: Rng, state: &mut Self::State) -> Self;
    fn update(&mut self, ctx: Context, state: &mut Self::State) -> ModuleEvent;
}
