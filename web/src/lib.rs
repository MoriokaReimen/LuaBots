//! What the web version of LuaBots needs besides macroquad: the memory
//! allocator, and the player's code in the browser storage (see
//! `specs/web-version/requirement.md`). Only for `wasm32-unknown-unknown`.
//!
//! The unsafe code of the game is in this crate, so that the game itself can
//! keep `#![forbid(unsafe_code)]`. The imported functions `luabots_*` are in
//! `web/game.js`.
#![warn(missing_docs)]

use std::alloc::{GlobalAlloc, Layout};
use std::ffi::c_void;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use std::ptr;

/// The allocator of the WASI libc that Lua is linked with. Both grow the one
/// WebAssembly memory, so Rust must not bring an allocator of its own.
struct WasiAllocator;

unsafe extern "C" {
    fn posix_memalign(out: *mut *mut c_void, align: usize, size: usize) -> i32;
    fn free(ptr: *mut c_void);
}

// SAFETY: `posix_memalign` gives a block of the asked size and alignment that
// stays valid until `free`, and a failure is reported as a null pointer.
unsafe impl GlobalAlloc for WasiAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut out = ptr::null_mut();
        // `posix_memalign` refuses an alignment below the size of a pointer.
        let align = layout.align().max(size_of::<usize>());
        // SAFETY: `out` is writable, and `align` is a power of two.
        match unsafe { posix_memalign(&mut out, align, layout.size()) } {
            0 => out.cast(),
            _ => ptr::null_mut(),
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
        // SAFETY: the caller passes a block that `alloc` returned.
        unsafe { free(ptr.cast()) };
    }
}

#[global_allocator]
static ALLOCATOR: WasiAllocator = WasiAllocator;

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// Stores the UTF-8 text at `ptr`; returns whether the browser took it.
    fn luabots_save(ptr: *const u8, len: usize) -> bool;
    /// Reads the stored text and returns its length in bytes, -1 for none.
    fn luabots_load() -> i32;
    /// Copies the text that `luabots_load` has read to `ptr`.
    fn luabots_take(ptr: *mut u8);
}

/// Writes `code` to the browser storage, in the place of [`std::fs::write`].
///
/// The storage holds one file, the player's code, so the path is not used.
///
/// # Errors
/// Returns an error when the browser refuses to store the code, e.g. because
/// the storage is full or turned off.
pub fn write(_path: &Path, code: &str) -> Result<()> {
    // SAFETY: the pointer and the length are those of `code`, which is only read.
    if unsafe { luabots_save(code.as_ptr(), code.len()) } {
        Ok(())
    } else {
        Err(Error::other("the browser refused to store the code"))
    }
}

/// Reads the code from the browser storage, in the place of
/// [`std::fs::read_to_string`].
///
/// The storage holds one file, the player's code, so the path is not used.
///
/// # Errors
/// Returns an error when no code is stored or the browser refuses to read it.
pub fn read_to_string(_path: &Path) -> Result<String> {
    // SAFETY: the function has no arguments and does not touch the memory.
    let len = usize::try_from(unsafe { luabots_load() }).map_err(|_| ErrorKind::NotFound)?;
    let mut bytes = vec![0; len];
    // SAFETY: `bytes` has room for the `len` bytes that are copied.
    unsafe { luabots_take(bytes.as_mut_ptr()) };
    String::from_utf8(bytes).map_err(Error::other)
}
