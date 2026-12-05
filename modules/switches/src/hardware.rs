use crate::rules::SwitchState;
use bomb::{Bus, I2c};
use drivers::mcp23017;

const SWITCH_PINS: u8 = 0b00011111;
const ADDRESS: u8 = 0x20;

#[derive(Default)]
pub struct State {
    pub switches: SwitchState,
    pub target: SwitchState,
}

pub struct Hardware<B = Bus> {
    chip: mcp23017::Chip<B>,
}

impl<B: I2c> bomb::Hardware<State, B> for Hardware<B> {
    fn new(bus: B) -> Self {
        let mut chip = mcp23017::Chip::new(bus, ADDRESS);
        let _ = chip.set_pullups(mcp23017::Port::A, SWITCH_PINS);
        let _ = chip.set_outputs(mcp23017::Port::A, !SWITCH_PINS);
        let _ = chip.set_outputs(mcp23017::Port::B, 0b11111111);
        Self { chip }
    }

    fn read(&mut self, state: &mut State) {
        if let Ok(value) = self.chip.read(mcp23017::Port::A) {
            state.switches = SwitchState::from((!value & SWITCH_PINS) as usize);
        }
    }

    fn write(&mut self, state: &State) {
        let (port_a, port_b) = ports(state);
        let _ = self.chip.write(mcp23017::Port::A, port_a);
        let _ = self.chip.write(mcp23017::Port::B, port_b);
    }
}

fn ports(state: &State) -> (u8, u8) {
    let on = usize::from(state.target) as u8;
    let (up, down) = (on, !on & SWITCH_PINS);

    let port_a = (down >> 3) << 5;
    let port_b = up | (down << 5);
    (port_a, port_b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bomb::{ErrorKind, Hardware as _};
    use embedded_hal_mock::eh1::i2c::{Mock, Transaction};

    fn hardware(bus: &Mock) -> Hardware<Mock> {
        Hardware {
            chip: mcp23017::Chip::new(bus.clone(), ADDRESS),
        }
    }

    #[test]
    fn setup_configure_pullups_and_outputs_correctly() {
        let mut bus = Mock::new(&[
            Transaction::write(ADDRESS, vec![0x0C, 0b00011111]),
            Transaction::write(ADDRESS, vec![0x00, 0b00011111]),
            Transaction::write(ADDRESS, vec![0x01, 0b00000000]),
        ]);
        Hardware::new(bus.clone());
        bus.done();
    }

    #[test]
    fn reads_switch_as_on_when_pin_is_low() {
        let mut bus = Mock::new(&[Transaction::write_read(
            ADDRESS,
            vec![0x12],
            vec![0b00011011],
        )]);
        let mut state = State::default();
        hardware(&bus).read(&mut state);
        assert_eq!(state.switches, SwitchState::from(0b00100usize));
        bus.done();
    }

    #[test]
    fn failed_read_keeps_last_switches() {
        let mut bus = Mock::new(&[
            Transaction::write_read(ADDRESS, vec![0x12], vec![0]).with_error(ErrorKind::Other)
        ]);
        let mut state = State {
            switches: SwitchState::from(0b10101usize),
            ..Default::default()
        };
        hardware(&bus).read(&mut state);
        assert_eq!(state.switches, SwitchState::from(0b10101usize));
        bus.done();
    }

    #[test]
    fn writes_state_correctly() {
        let mut bus = Mock::new(&[
            Transaction::write(ADDRESS, vec![0x12, 0b010_00000]),
            Transaction::write(ADDRESS, vec![0x13, 0b010_01101]),
        ]);
        let state = State {
            target: SwitchState::from(0b01101usize),
            ..State::default()
        };
        hardware(&bus).write(&state);
        bus.done();
    }
}
