use embedded_hal::i2c::{Error, ErrorKind, ErrorType, I2c, Operation};

pub struct Bus;

#[derive(Debug)]
#[repr(i32)]
pub enum BusError {
    Other = -1,
}

impl BusError {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl Error for BusError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}

impl ErrorType for Bus {
    type Error = BusError;
}

#[cfg(not(target_arch = "wasm32"))]
impl I2c for Bus {
    fn transaction(
        &mut self,
        _address: u8,
        _operations: &mut [Operation<'_>],
    ) -> Result<(), BusError> {
        panic!("i2c bus is not available on native builds");
    }
}

#[cfg(target_arch = "wasm32")]
impl I2c for Bus {
    fn transaction(
        &mut self,
        address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), BusError> {
        let code = match operations {
            [Operation::Write(bytes)] => unsafe {
                crate::ffi::i2c_write(address, bytes.as_ptr(), bytes.len())
            },
            [Operation::Write(bytes), Operation::Read(buffer)] => unsafe {
                crate::ffi::i2c_write_read(
                    address,
                    bytes.as_ptr(),
                    bytes.len(),
                    buffer.as_mut_ptr(),
                    buffer.len(),
                )
            },
            _ => return Err(BusError::Other),
        };
        match code {
            0 => Ok(()),
            _ => Err(BusError::Other),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn error_maps_correctly() {
        assert_eq!(BusError::Other.kind(), ErrorKind::Other);
    }

    #[test]
    #[should_panic(expected = "not available on native builds")]
    fn native_bus_panics() {
        let _ = Bus.write(0x20, &[0x00]);
    }
}
