#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use core::time::Duration;

use glass_bench_uefi::firmware::{Options, start};
use glass_bench_uefi::plan::parse_wanted;
use uefi::prelude::*;
use uefi::{cstr16, system};
use uefi_demo::screen::DashboardScreen;

struct Conf {
    options: Options,
    strip: bool,
}

fn read_conf() -> Conf {
    let mut text = String::new();
    if let Ok(fs) = boot::get_image_file_system(boot::image_handle()) {
        let mut fs = uefi::fs::FileSystem::new(fs);
        if let Ok(t) = fs.read_to_string(uefi::fs::Path::new(cstr16!("\\glass.conf"))) {
            text = t;
        }
    }
    let mut c = Conf {
        options: Options {
            wanted: parse_wanted(&text),
            force_blt: false,
            quit_after: None,
        },
        strip: false,
    };
    for l in text.lines() {
        let l = l.trim();
        if l == "present=blt" {
            c.options.force_blt = true;
        }
        if l == "strip=1" {
            c.strip = true;
        }
        if let Some(v) = l.strip_prefix("quit_after=") {
            c.options.quit_after = v.trim().parse().ok();
        }
    }
    c
}

#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();
    let conf = read_conf();
    let mut display = match start(conf.options) {
        Ok(d) => d,
        Err(status) => {
            boot::stall(Duration::from_secs(5));
            return status;
        }
    };
    let info = format!("{}x{} {}", display.w, display.h, display.route_name());
    let mut screen = DashboardScreen::new(display.w, display.h, info, conf.strip);
    display.run(&mut screen);
    display.blank();
    system::with_stdout(|o| {
        let _ = o.clear();
    });
    Status::SUCCESS
}
