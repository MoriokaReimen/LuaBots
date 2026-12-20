//! What the web version of LuaBots needs besides macroquad: the memory
//! allocator, the dialogs of `Save` and `Load`, and the player's code in the
//! browser storage (see `specs/web-version/requirement.md`). Only for
//! `wasm32-unknown-unknown`.
//!
//! The unsafe code of the game is in this crate, so that the game itself can
//! keep `#![forbid(unsafe_code)]`. The imported functions `luabots_*` are in
//! `web/game.js`.
#![warn(missing_docs)]

use std::alloc::{GlobalAlloc, Layout};
use std::ffi::c_void;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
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
    /// Opens the dialog of `Save` for the UTF-8 texts at `name` and `code`.
    fn luabots_save(name: *const u8, name_len: usize, code: *const u8, code_len: usize);
    /// Opens the dialog of `Load`.
    fn luabots_open();
    /// Goes to the next answer of a dialog and returns its kind, 0 for none.
    fn luabots_answer() -> i32;
    /// Reads the file name of the answer and returns its length in bytes.
    fn luabots_name() -> i32;
    /// Reads the file of the answer, or the stored text when there is no
    /// answer, and returns its length in bytes, -1 for none.
    fn luabots_load() -> i32;
    /// Copies the bytes that `luabots_name` or `luabots_load` has read to `ptr`.
    fn luabots_take(ptr: *mut u8);
}

/// What the player and the browser did after [`save`] or [`open`].
pub enum Answer {
    /// The code is in the file, or the reason why the file was not written.
    Saved(Result<()>),
    /// The player chose a file, which [`read_to_string`] reads until the next
    /// call of [`answer`].
    Opened,
}

/// Asks the player for a file and writes `code` to it; the dialog suggests
/// the name `file`. A browser without this dialog downloads the file instead.
///
/// Returns at once: the result comes from [`answer`] in a later frame. Only
/// works shortly after the player has pressed a key or a mouse button.
pub fn save(file: &Path, code: &str) {
    let name = file.to_string_lossy();
    // SAFETY: the pointers and the lengths are those of `name` and `code`,
    // which are only read, and only during the call.
    unsafe { luabots_save(name.as_ptr(), name.len(), code.as_ptr(), code.len()) }
}

/// Asks the player for a file to read.
///
/// Returns at once, like [`save`], and needs a key or a mouse button as well.
pub fn open() {
    // SAFETY: the function has no arguments and does not touch the memory.
    unsafe { luabots_open() }
}

/// The next answer to [`save`] or [`open`] with the name of its file, `None`
/// while there is none. A dialog that is closed without a choice gives none.
pub fn answer() -> Option<(PathBuf, Answer)> {
    // SAFETY: the function has no arguments and does not touch the memory.
    let answer = match unsafe { luabots_answer() } {
        1 => Answer::Saved(Ok(())),
        2 => Answer::Saved(Err(Error::other("the browser did not write the file"))),
        3 => Answer::Opened,
        _ => return None,
    };
    Some((take(luabots_name).ok()?.into(), answer))
}

/// Reads the file of the last [`answer`], or the code in the browser storage
/// when there is none, in the place of [`std::fs::read_to_string`].
///
/// There is only this one file to read, so the path is not used.
///
/// # Errors
/// Returns an error when the browser cannot read the file, when it is not
/// UTF-8 text, or when no code is stored.
pub fn read_to_string(_path: &Path) -> Result<String> {
    take(luabots_load)
}

/// The text that `read` reads: `luabots_name` or `luabots_load`.
fn take(read: unsafe extern "C" fn() -> i32) -> Result<String> {
    // SAFETY: both functions have no arguments and do not touch the memory.
    let len = usize::try_from(unsafe { read() }).map_err(|_| ErrorKind::NotFound)?;
    let mut bytes = vec![0; len];
    // SAFETY: `bytes` has room for the `len` bytes that are copied.
    unsafe { luabots_take(bytes.as_mut_ptr()) };
    String::from_utf8(bytes).map_err(Error::other)
}
