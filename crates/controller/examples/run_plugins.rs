use bomb_controller::{Bomb, Plugin, State};
use embedded_hal::i2c::{ErrorType, I2c, Operation};
use sdk::{Context, ModuleEvent, Seeds};

struct NoopBus;

impl ErrorType for NoopBus {
    type Error = core::convert::Infallible;
}

impl I2c for NoopBus {
    fn transaction(&mut self, _: u8, _: &mut [Operation<'_>]) -> Result<(), Self::Error> {
        Ok(())
    }
}

const USAGE: &str = "usage: run_plugins <rules seed> <puzzle seed> [<file.wasm>]";

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let rules_seed: u64 = args.next().expect(USAGE).parse()?;
    let puzzle_seed: u64 = args.next().expect(USAGE).parse()?;

    let mut bomb = Bomb::new(3);
    bomb.arm();

    let mut plugins: Vec<Plugin<NoopBus>> = Vec::new();
    for (slot, path) in args.enumerate() {
        let seeds = Seeds {
            rules: rules_seed,
            puzzle: puzzle_seed.wrapping_add(slot as u64),
        };
        // TODO: get context from the bomb
        let plugin = Plugin::load(&std::fs::read(path)?, Context::default(), seeds, NoopBus)?;
        plugins.push(plugin);
    }

    const TICKS: u64 = 1000;

    for tick in 0..TICKS {
        let context = Context { now_ms: tick * 10 };
        for (slot, plugin) in plugins.iter_mut().enumerate() {
            match plugin.tick(context)? {
                ModuleEvent::Nothing => {}
                ModuleEvent::Strike => {
                    bomb.strike();
                    println!("tick {tick}: slot {slot} strike ({} total)", bomb.strikes());
                }
                ModuleEvent::Solved => println!("tick {tick}: slot {slot} solved"),
            }
        }
        if bomb.state() != State::Armed {
            break;
        }
    }
    println!("bomb is at state {:?} after {} ticks", bomb.state(), TICKS);

    Ok(())
}
