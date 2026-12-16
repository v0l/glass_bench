use glass_bench_soft::PixelFormat;

#[test]
fn unpack_undoes_pack_for_the_two_byte_orders() {
    for fmt in [PixelFormat::Rgb, PixelFormat::Bgr] {
        for (r, g, b) in [
            (0, 0, 0),
            (255, 255, 255),
            (255, 0, 0),
            (0, 255, 0),
            (0, 0, 255),
            (12, 200, 99),
        ] {
            assert_eq!(fmt.unpack(fmt.pack(r, g, b)), (r, g, b), "{fmt:?}");
        }
    }
}

#[test]
fn unpack_undoes_pack_for_five_six_five_to_within_the_quantisation() {
    let fmt = PixelFormat::Bitmask {
        red: 0xf800,
        green: 0x07e0,
        blue: 0x001f,
    };
    assert_eq!(fmt.unpack(fmt.pack(255, 0, 0)), (255, 0, 0));
    assert_eq!(fmt.unpack(fmt.pack(0, 255, 0)), (0, 255, 0));
    assert_eq!(fmt.unpack(fmt.pack(0, 0, 255)), (0, 0, 255));
    let (r, g, b) = fmt.unpack(fmt.pack(128, 128, 128));
    assert!(
        r.abs_diff(128) <= 8 && g.abs_diff(128) <= 4 && b.abs_diff(128) <= 8,
        "{r} {g} {b}"
    );
}

#[test]
fn unpack_handles_ten_bit_masks_and_an_unused_alpha_byte() {
    let fmt = PixelFormat::Bitmask {
        red: 0x3ff0_0000,
        green: 0x000f_fc00,
        blue: 0x0000_03ff,
    };
    assert_eq!(fmt.unpack(fmt.pack(255, 0, 0)), (255, 0, 0));
    assert_eq!(fmt.unpack(fmt.pack(1, 2, 3)), (1, 2, 3));
    assert_eq!(PixelFormat::Bgr.unpack(0xff12_3456), (0x12, 0x34, 0x56));
}

#[test]
fn a_zero_mask_reads_as_zero_and_never_panics() {
    let fmt = PixelFormat::Bitmask {
        red: 0,
        green: 0,
        blue: 0,
    };
    assert_eq!(fmt.unpack(0xffff_ffff), (0, 0, 0));
}
