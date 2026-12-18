//! LuaBots: a game in which robots controlled by Lua scripts fight each other.
//!
//! The library holds the battle engine; the binaries only parse arguments,
//! run a match and show or print it.
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod arena;
pub mod battle;
pub mod buffer;
pub mod editor;
pub mod formatter;
pub mod highlight;
pub mod hud;
pub mod layout;
pub mod script;
