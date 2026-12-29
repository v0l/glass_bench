#![no_std]
extern crate alloc;
#[cfg(not(target_os = "uefi"))]
extern crate std;

pub mod dashboard;
pub mod screen;

pub use glasswork_uefi::fonts;
