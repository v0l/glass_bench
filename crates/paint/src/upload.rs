use crate::TextureId;

pub trait TextureUpload {
    fn create_texture(&mut self, w: u32, h: u32, rgba: &[u8]) -> TextureId;
    fn remove_texture(&mut self, id: TextureId);
    fn max_texture_side(&self) -> u32;
    fn texture_bytes(&self, w: u32, h: u32) -> usize {
        w as usize * h as usize * 4
    }
}
