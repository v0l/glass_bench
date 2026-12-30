#![cfg(feature = "kit")]

use glasswork_render::image_out::decode_png;

#[test]
fn a_palette_picture_with_clear_pixels_becomes_rgba() {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 2, 1);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(vec![255, 0, 0, 0, 0, 255]);
    encoder.set_trns(vec![255, 0]);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[0, 1]).unwrap();
    writer.finish().unwrap();
    let (w, h, rgba) = decode_png(std::io::Cursor::new(file)).unwrap();
    assert_eq!((w, h), (2, 1));
    assert_eq!(rgba, [255, 0, 0, 255, 0, 0, 255, 0]);
}
