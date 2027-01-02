#[cfg(target_os = "android")]
pub type MobilePads = crate::android_pads::AndroidPadInput;

#[cfg(target_os = "ios")]
pub type MobilePads = crate::ios_pads::IosPadInput;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct MobilePads;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl MobilePads {
    pub fn poll<A: Copy + PartialEq>(
        &mut self,
        _players: &mut [glasswork_game::controls::Controls<A>],
        _slot: usize,
    ) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(target_os = "android")]
impl MobilePads {
    pub fn poll<A: Copy + PartialEq>(
        &mut self,
        players: &mut [glasswork_game::controls::Controls<A>],
        slot: usize,
    ) -> Vec<String> {
        self.receive(players, slot)
    }
}
