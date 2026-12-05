#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "bomb")]
unsafe extern "C" {
    pub fn now_ms() -> u64;

    pub fn strike();

    pub fn solved();

    pub fn i2c_write(address: u8, bytes: *const u8, len: usize) -> i32;

    pub fn i2c_write_read(
        address: u8,
        bytes: *const u8,
        len: usize,
        buffer: *mut u8,
        buffer_len: usize,
    ) -> i32;
}
