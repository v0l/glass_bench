use crate::scene::TextStyle;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextMetrics {
    pub width: f32,
    pub height: f32,
    pub lines: usize,
    pub truncated: bool,
}

pub trait TextMeasurer {
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> TextMetrics;
}
