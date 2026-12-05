use crate::imports;
use embedded_hal::i2c::I2c;
use sdk::{Context, ModuleEvent, Seeds};
use wasmi::{Engine, Instance, Linker, Module, Store, TypedFunc};

pub(crate) struct HostState<B> {
    pub(crate) ctx: Context,
    pub(crate) event: ModuleEvent,
    pub(crate) bus: B,
}

pub struct Plugin<B> {
    store: Store<HostState<B>>,
    tick: TypedFunc<(), ()>,
}

pub(crate) fn link_and_instantiate<B: I2c + 'static>(
    wasm: &[u8],
    state: HostState<B>,
) -> anyhow::Result<(Store<HostState<B>>, Instance)> {
    let engine = Engine::default();
    let module = Module::new(&engine, wasm)?;
    let mut store = Store::new(&engine, state);

    let mut linker = Linker::new(&engine);
    imports::link(&mut linker);

    let instance = linker.instantiate_and_start(&mut store, &module)?;
    Ok((store, instance))
}

impl<B: I2c + 'static> Plugin<B> {
    pub fn load(wasm: &[u8], ctx: Context, seeds: Seeds, bus: B) -> anyhow::Result<Self> {
        let state = HostState {
            ctx,
            event: ModuleEvent::Nothing,
            bus,
        };
        let (mut store, instance) = link_and_instantiate(wasm, state)?;

        let tick = instance.get_typed_func::<(), ()>(&store, "tick")?;
        let setup = instance.get_typed_func::<(u64, u64), ()>(&store, "setup")?;
        setup.call(&mut store, (seeds.rules, seeds.puzzle))?;

        Ok(Self { store, tick })
    }

    pub fn tick(&mut self, ctx: Context) -> anyhow::Result<ModuleEvent> {
        let data = self.store.data_mut();
        data.ctx = ctx;
        data.event = ModuleEvent::Nothing;
        self.tick.call(&mut self.store, ())?;
        Ok(std::mem::take(&mut self.store.data_mut().event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::Bus;
    use wat::parse_str;

    const SEEDS: Seeds = Seeds {
        rules: 0,
        puzzle: 0,
    };

    fn load(wat: &str) -> anyhow::Result<Plugin<Bus>> {
        Plugin::load(
            &parse_str(wat).expect("test has parsable wat"),
            Context::default(),
            SEEDS,
            Bus,
        )
    }

    #[test]
    fn tick_returns_the_event_the_plugin_reported() {
        let mut plugin = load(
            r#"
            (module
                (import "bomb" "strike" (func $strike))
                (func (export "setup") (param i64 i64))
                (func (export "tick") (call $strike))
            )
            "#,
        )
        .unwrap();
        assert_eq!(
            plugin.tick(Context::default()).unwrap(),
            ModuleEvent::Strike
        );
    }

    #[test]
    fn load_fails_on_bad_wasm() {
        assert!(Plugin::load(b"rubish", Context::default(), SEEDS, Bus).is_err());
    }

    #[test]
    fn load_fails_when_module_imports_an_unknown_function() {
        let result = load(
            r#"
            (module
                (import "bomb" "not_a_function" (func $not_a_function))
                (func (export "setup") (param i64 i64))
                (func (export "tick"))
            )
            "#,
        );
        assert!(result.is_err());
    }

    #[test]
    fn load_fails_when_module_has_no_setup() {
        let result = load(
            r#"
            (module
                (func (export "tick"))
            )
            "#,
        );
        assert!(result.is_err());
    }

    #[test]
    fn load_fails_when_module_has_no_tick() {
        let result = load(
            r#"
            (module
                (func (export "setup") (param i64 i64))
            )
            "#,
        );
        assert!(result.is_err());
    }

    #[test]
    fn load_fails_when_module_setup_fails() {
        let result = load(
            r#"
            (module
                (func (export "setup") (param i64 i64) unreachable)
                (func (export "tick"))
            )
            "#,
        );
        assert!(result.is_err());
    }

    #[test]
    fn tick_fails_when_module_tick_fails() {
        let mut plugin = load(
            r#"
            (module
                (func (export "setup") (param i64 i64))
                (func (export "tick") unreachable)
            )
            "#,
        )
        .unwrap();
        let result = plugin.tick(Context::default());
        assert!(result.is_err());
    }
}
