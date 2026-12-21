use std::path::PathBuf;
use std::sync::Arc;

use glass_bench_render::image_out::{diff, read_png};
use glass_bench_render::showcase::showcase;
use glass_bench_render::{Gpu, Renderer};

const PINNED: &[(&str, u64)] = &[
    (
        "llvmpipe (LLVM 19.1.7, 256 bits) | llvmpipe | Mesa 25.0.7-2+deb13u1 (LLVM 19.1.7)",
        0x3bffb06d6aba7bc1,
    ),
    (
        "llvmpipe (LLVM 20.1.2, 256 bits) | llvmpipe | Mesa 25.2.8-0ubuntu0.24.04.5 (LLVM 20.1.2)",
        0xba295054f2ef1776,
    ),
];

const GOLDEN_TOLERANCE: u8 = 3;
const GOLDEN_BAD_FRACTION: f64 = 0.0005;

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn render(r: &mut Renderer) -> Vec<u8> {
    let p = showcase(r, 640.0, 360.0);
    r.render(&p).unwrap();
    r.read_rgba().unwrap().2
}

#[test]
fn sdr_showcase_is_byte_identical_to_the_pinned_hash() {
    let gpu = Arc::new(Gpu::software().unwrap());
    let info = gpu.adapter.get_info();
    let driver = format!("{} | {} | {}", info.name, info.driver, info.driver_info);
    let mut r = Renderer::new(gpu).unwrap();
    let first = render(&mut r);
    let h = fnv(&first);
    match PINNED.iter().find(|(d, _)| *d == driver) {
        Some((_, want)) => assert_eq!(h, *want, "{driver}: {h:016x}"),
        None => {
            eprintln!("unpinned driver {driver} hash {h:016x}");
            let second = render(&mut r);
            assert_eq!(h, fnv(&second), "{driver} is not self identical");
            let path =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/showcase_640x360.png");
            let (_, _, want) = read_png(&path).unwrap();
            let d = diff(&first, &want, GOLDEN_TOLERANCE);
            assert!(d.bad_fraction <= GOLDEN_BAD_FRACTION, "{driver}: {d:?}");
        }
    }
}
