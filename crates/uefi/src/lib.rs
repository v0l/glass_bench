#![no_std]
extern crate alloc;
#[cfg(not(target_os = "uefi"))]
extern crate std;

pub mod plan;
pub mod run;
pub mod seam;

#[cfg(feature = "firmware")]
pub mod firmware;

use glasswork_soft::Fonts;

pub fn fonts() -> Fonts {
    let mut f = Fonts::new();
    for (w, data) in [
        (400, glasswork_fonts::INTER[0]),
        (500, glasswork_fonts::INTER[1]),
        (700, glasswork_fonts::INTER[2]),
    ] {
        f.add(w, data);
    }
    f
}
