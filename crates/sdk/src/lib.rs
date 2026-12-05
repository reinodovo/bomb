#![no_std]

mod host;
mod i2c;
mod instance;
mod macros;
mod module;
mod runner;
mod types;

pub use embedded_hal::i2c::{ErrorKind, I2c};
pub use host::{ControllerHost, Host};
pub use i2c::{Bus, BusError};
pub use instance::Instance;
pub use module::{Hardware, Module};
pub use rand::seq::{IteratorRandom, SliceRandom};
pub use rand_chacha::ChaCha8Rng as Rng;
pub use rand_chacha::rand_core::{RngCore, SeedableRng};
pub use runner::Runner;
pub use types::{Context, ModuleEvent, Seeds};

#[cfg(test)]
mod testing;

#[cfg(target_arch = "wasm32")]
mod ffi;

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
