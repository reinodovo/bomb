use embedded_hal::i2c::I2c;
use sdk::{BusError, ModuleEvent};
use wasmi::{Caller, Linker, Memory};

use crate::plugin::HostState;

const UNIQUE_LINKER_FUNCTIONS: &str = "host function names are unique";

pub(crate) fn link<B: I2c + 'static>(linker: &mut Linker<HostState<B>>) {
    linker
        .func_wrap("bomb", "now_ms", now_ms::<B>)
        .expect(UNIQUE_LINKER_FUNCTIONS);
    linker
        .func_wrap("bomb", "solved", solved::<B>)
        .expect(UNIQUE_LINKER_FUNCTIONS);
    linker
        .func_wrap("bomb", "strike", strike::<B>)
        .expect(UNIQUE_LINKER_FUNCTIONS);
    linker
        .func_wrap("bomb", "i2c_write", i2c_write::<B>)
        .expect(UNIQUE_LINKER_FUNCTIONS);
    linker
        .func_wrap("bomb", "i2c_write_read", i2c_write_read::<B>)
        .expect(UNIQUE_LINKER_FUNCTIONS);
}

fn now_ms<B>(caller: Caller<'_, HostState<B>>) -> u64 {
    caller.data().ctx.now_ms
}

fn solved<B>(mut caller: Caller<'_, HostState<B>>) {
    caller.data_mut().event = ModuleEvent::Solved;
}

fn strike<B>(mut caller: Caller<'_, HostState<B>>) {
    caller.data_mut().event = ModuleEvent::Strike;
}

fn i2c_write<B: I2c>(
    mut caller: Caller<'_, HostState<B>>,
    address: u32,
    bytes_ptr: u32,
    len: u32,
) -> Result<i32, wasmi::Error> {
    let address = parse_i2c_address(address)?;
    let memory = plugin_memory(&caller)?;
    let bytes = read_plugin_bytes(memory, &caller, bytes_ptr, len)?;
    Ok(status(caller.data_mut().bus.write(address, &bytes)))
}

fn i2c_write_read<B: I2c>(
    mut caller: Caller<'_, HostState<B>>,
    address: u32,
    bytes_ptr: u32,
    len: u32,
    buffer_ptr: u32,
    buffer_len: u32,
) -> Result<i32, wasmi::Error> {
    let address = parse_i2c_address(address)?;
    let memory = plugin_memory(&caller)?;
    let bytes = read_plugin_bytes(memory, &caller, bytes_ptr, len)?;

    let mut reply = vec![0; buffer_len as usize];
    let result = caller
        .data_mut()
        .bus
        .write_read(address, &bytes, &mut reply);
    let code = status(result);
    if code != 0 {
        return Ok(code);
    }

    memory
        .write(&mut caller, buffer_ptr as usize, &reply)
        .map_err(|_| wasmi::Error::new("error writing I2C bytes to plugin memory"))?;
    Ok(0)
}

fn read_plugin_bytes<B>(
    memory: Memory,
    caller: &Caller<'_, HostState<B>>,
    bytes_ptr: u32,
    len: u32,
) -> Result<Vec<u8>, wasmi::Error> {
    let mut bytes = vec![0; len as usize];
    memory
        .read(caller, bytes_ptr as usize, &mut bytes)
        .map_err(|_| wasmi::Error::new("error reading I2C bytes from plugin memory"))?;
    Ok(bytes)
}

fn parse_i2c_address(address: u32) -> Result<u8, wasmi::Error> {
    u8::try_from(address)
        .map_err(|_| wasmi::Error::new(format!("invalid I2C address {address:#x}")))
}

fn plugin_memory<B>(caller: &Caller<'_, HostState<B>>) -> Result<Memory, wasmi::Error> {
    caller
        .get_export("memory")
        .and_then(|export| export.into_memory())
        .ok_or_else(|| wasmi::Error::new("plugin exports no memory"))
}

fn status<E>(result: Result<(), E>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(_) => BusError::Other.code(),
    }
}

#[cfg(test)]
mod tests {
    use crate::plugin::{HostState, link_and_instantiate};
    use embedded_hal::i2c::ErrorKind;
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction};
    use sdk::{Context, ModuleEvent};

    fn state(bus: Mock) -> HostState<Mock> {
        HostState {
            ctx: Context::default(),
            event: ModuleEvent::Nothing,
            bus,
        }
    }

    fn run(wat: &str, state: HostState<Mock>) -> anyhow::Result<HostState<Mock>> {
        let (mut store, instance) =
            link_and_instantiate(&wat::parse_str(wat).expect("test has parsable wat"), state)
                .expect("wat links and instantiates correctly");
        instance
            .get_typed_func::<(), ()>(&store, "run")
            .expect("test provides run function")
            .call(&mut store, ())?;
        Ok(store.into_data())
    }

    #[test]
    fn tick_reports_strike() {
        let mut bus = Mock::new(&[]);
        let store = run(
            r#"
            (module
                (import "bomb" "strike" (func $strike))
                (func (export "run") (call $strike))
            )
            "#,
            state(bus.clone()),
        )
        .unwrap();
        assert_eq!(store.event, ModuleEvent::Strike);
        bus.done();
    }

    #[test]
    fn tick_reports_solved() {
        let mut bus = Mock::new(&[]);
        let store = run(
            r#"
            (module
                (import "bomb" "solved" (func $solved))
                (func (export "run") (call $solved))
            )
            "#,
            state(bus.clone()),
        )
        .unwrap();
        assert_eq!(store.event, ModuleEvent::Solved);
        bus.done();
    }

    #[test]
    fn now_ms_reflects_data_in_context() {
        let mut bus = Mock::new(&[]);
        let mut state = state(bus.clone());
        state.ctx.now_ms = 278;
        state = run(
            r#"
            (module
                (import "bomb" "now_ms" (func $now_ms (result i64)))
                (import "bomb" "solved" (func $solved))
                (func (export "run")
                    (if (i64.eq (call $now_ms) (i64.const 278))
                        (then (call $solved))
                    )
                )
            )
            "#,
            state,
        )
        .unwrap();
        assert_eq!(state.event, ModuleEvent::Solved);
        bus.done();
    }

    const WRITE_TWO_BYTES_WAT: &str = r#"
    (module
        (import "bomb" "i2c_write" (func $i2c_write (param i32 i32 i32) (result i32)))
        (import "bomb" "solved" (func $solved))
        (import "bomb" "strike" (func $strike))
        (memory (export "memory") 1)
        (data (i32.const 0) "\f0\da")
        (func (export "run")
            (if (i32.eqz (call $i2c_write (i32.const 0x20) (i32.const 0) (i32.const 2)))
                (then (call $solved))
                (else (call $strike))
            )
        )
    )
    "#;

    #[test]
    fn i2c_write_writes_correctly() {
        let mut bus = Mock::new(&[Transaction::write(0x20, vec![0xf0, 0xda])]);
        let state = run(WRITE_TWO_BYTES_WAT, state(bus.clone())).unwrap();
        assert_eq!(state.event, ModuleEvent::Solved);
        bus.done();
    }

    #[test]
    fn i2c_write_errors_are_reported_to_module() {
        let mut bus =
            Mock::new(&[Transaction::write(0x20, vec![0xf0, 0xda]).with_error(ErrorKind::Other)]);
        let state = run(WRITE_TWO_BYTES_WAT, state(bus.clone())).unwrap();
        assert_eq!(state.event, ModuleEvent::Strike);
        bus.done();
    }

    #[test]
    fn i2c_write_fails_on_bad_address() {
        let mut bus = Mock::new(&[]);
        let result = run(
            r#"
            (module
                (import "bomb" "i2c_write" (func $i2c_write (param i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "run")
                    (drop (call $i2c_write (i32.const 0x200) (i32.const 0) (i32.const 1)))
                )
            )
            "#,
            state(bus.clone()),
        );
        let error = result.err().expect("an address over a byte should trap");
        assert!(error.to_string().contains("invalid I2C address"), "{error}");
        bus.done();
    }

    #[test]
    fn i2c_write_traps_on_bytes_outside_memory() {
        let mut bus = Mock::new(&[]);
        let result = run(
            r#"
            (module
                (import "bomb" "i2c_write" (func $i2c_write (param i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "run")
                    (drop (call $i2c_write (i32.const 0x20) (i32.const 70000) (i32.const 1)))
                )
            )
            "#,
            state(bus.clone()),
        );
        let error = result.err().expect("bytes outside memory should trap");
        assert!(error.to_string().contains("error reading I2C"), "{error}");
        bus.done();
    }

    #[test]
    fn i2c_write_traps_on_no_exported_memory() {
        let mut bus = Mock::new(&[]);
        let result = run(
            r#"
            (module
                (import "bomb" "i2c_write" (func $i2c_write (param i32 i32 i32) (result i32)))
                (func (export "run")
                    (drop (call $i2c_write (i32.const 0x20) (i32.const 0) (i32.const 1)))
                )
            )
            "#,
            state(bus.clone()),
        );
        let error = result.err().expect("no exported memory should trap");
        assert!(error.to_string().contains("exports no memory"), "{error}");
        bus.done();
    }

    const WRITE_TWO_BYTES_AND_READS_ONE_WAT: &str = r#"
    (module
        (import "bomb" "i2c_write_read" (func $i2c_write_read (param i32 i32 i32 i32 i32) (result i32)))
        (import "bomb" "solved" (func $solved))
        (import "bomb" "strike" (func $strike))
        (memory (export "memory") 1)
        (data (i32.const 0) "\f0\d1")
        (data (i32.const 50) "\d0")
        (func (export "run")
            (if (i32.eqz (call $i2c_write_read (i32.const 0x20) (i32.const 0) (i32.const 2) (i32.const 50) (i32.const 1)))
                (then
                    (if (i32.eq (i32.load8_u (i32.const 50)) (i32.const 0xda))
                        (then (call $solved))
                    )
                )
                (else
                    (if (i32.eq (i32.load8_u (i32.const 50)) (i32.const 0xd0))
                        (then (call $strike))
                    )
                )
            )
        )
    )
    "#;

    #[test]
    fn i2c_write_read_writes_and_reads_correctly() {
        let mut bus = Mock::new(&[Transaction::write_read(0x20, vec![0xf0, 0xd1], vec![0xda])]);
        let state = run(WRITE_TWO_BYTES_AND_READS_ONE_WAT, state(bus.clone())).unwrap();
        assert_eq!(state.event, ModuleEvent::Solved);
        bus.done();
    }

    #[test]
    fn i2c_write_read_errors_are_reported_to_module() {
        let mut bus = Mock::new(
            &[Transaction::write_read(0x20, vec![0xf0, 0xd1], vec![0xda])
                .with_error(ErrorKind::Other)],
        );
        let state = run(WRITE_TWO_BYTES_AND_READS_ONE_WAT, state(bus.clone())).unwrap();
        assert_eq!(state.event, ModuleEvent::Strike);
        bus.done();
    }

    #[test]
    fn i2c_write_read_fails_on_bad_address() {
        let mut bus = Mock::new(&[]);
        let result = run(
            r#"
            (module
                (import "bomb" "i2c_write_read" (func $i2c_write_read (param i32 i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "run")
                    (drop (call $i2c_write_read (i32.const 0x200) (i32.const 0) (i32.const 1) (i32.const 1) (i32.const 1)))
                )
            )
            "#,
            state(bus.clone()),
        );
        let error = result.err().expect("an address over a byte should trap");
        assert!(error.to_string().contains("invalid I2C address"), "{error}");
        bus.done();
    }

    #[test]
    fn i2c_write_read_traps_on_reading_bytes_outside_memory() {
        let mut bus = Mock::new(&[]);
        let result = run(
            r#"
            (module
                (import "bomb" "i2c_write_read" (func $i2c_write_read (param i32 i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "run")
                    (drop (call $i2c_write_read (i32.const 0x20) (i32.const 70000) (i32.const 1) (i32.const 1) (i32.const 1)))
                )
            )
            "#,
            state(bus.clone()),
        );
        let error = result.err().expect("bytes outside memory should trap");
        assert!(error.to_string().contains("error reading I2C"), "{error}");
        bus.done();
    }

    #[test]
    fn i2c_write_read_traps_on_writing_bytes_outside_memory() {
        let mut bus = Mock::new(&[Transaction::write_read(0x20, vec![0x42], vec![0x43])]);
        let result = run(
            r#"
            (module
                (import "bomb" "i2c_write_read" (func $i2c_write_read (param i32 i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "\42")
                (func (export "run")
                    (drop (call $i2c_write_read (i32.const 0x20) (i32.const 0) (i32.const 1) (i32.const 70000) (i32.const 1)))
                )
            )
            "#,
            state(bus.clone()),
        );
        let error = result.err().expect("bytes outside memory should trap");
        assert!(error.to_string().contains("error writing I2C"), "{error}");
        bus.done();
    }

    #[test]
    fn i2c_write_read_traps_on_no_exported_memory() {
        let mut bus = Mock::new(&[]);
        let result = run(
            r#"
            (module
                (import "bomb" "i2c_write_read" (func $i2c_write_read (param i32 i32 i32 i32 i32) (result i32)))
                (func (export "run")
                    (drop (call $i2c_write_read (i32.const 0x20) (i32.const 70000) (i32.const 1) (i32.const 1) (i32.const 1)))
                )
            )
            "#,
            state(bus.clone()),
        );
        let error = result.err().expect("no exported memory should trap");
        assert!(error.to_string().contains("exports no memory"), "{error}");
        bus.done();
    }
}
