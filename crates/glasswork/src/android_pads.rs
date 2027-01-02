#![allow(unsafe_code)]

#[cfg(any(target_os = "android", test))]
use glasswork_game::android_pads::AndroidPads;
#[cfg(target_os = "android")]
use glasswork_game::controls::Controls;
use glasswork_game::pads_log::log_line;
#[cfg(target_os = "android")]
use jni::objects::{JObject, JString, JValue};
#[cfg(target_os = "android")]
use jni::refs::Global;
#[cfg(target_os = "android")]
use jni::{Env, JavaVM, jni_sig, jni_str};
#[cfg(target_os = "android")]
use winit::platform::android::activity::AndroidApp;

#[cfg(target_os = "android")]
use crate::android_bridge::Bridge;

#[cfg(target_os = "android")]
const CLASS: &str = "org.glasswork.pads.PadsBridge";

#[cfg(target_os = "android")]
pub struct AndroidPadInput {
    vm: JavaVM,
    bridge: Global<JObject<'static>>,
    pads: AndroidPads,
    seen: Vec<String>,
}

#[cfg(target_os = "android")]
impl AndroidPadInput {
    pub fn attach(app: &AndroidApp) -> Option<AndroidPadInput> {
        match Bridge::new(app, CLASS) {
            Ok(Bridge { vm, object }) => Some(AndroidPadInput {
                vm,
                bridge: object,
                pads: AndroidPads::new(),
                seen: Vec::new(),
            }),
            Err(e) => {
                log::warn!("no {CLASS} in the APK, gamepads do not reach the app: {e}");
                None
            }
        }
    }

    pub fn receive<A: Copy + PartialEq>(
        &mut self,
        players: &mut [Controls<A>],
        slot: usize,
    ) -> Option<Vec<String>> {
        let raw = self.vm.attach_current_thread(|env| {
            let mut lines = Vec::new();
            while let Some(line) = poll(env, &self.bridge)? {
                lines.push(line);
            }
            Ok::<_, jni::errors::Error>(lines)
        });
        let mut names_changed = None;
        match raw {
            Ok(lines) => {
                for line in lines {
                    apply(&mut self.pads, &line);
                }
                self.pads.drain_players(players, slot);
                if !self.seen.is_empty() || !self.pads.names().is_empty() {
                    let names = self.pads.names();
                    if names != self.seen {
                        self.seen = names.clone();
                        names_changed = Some(names);
                    }
                }
            }
            Err(e) => log::error!("reading gamepad events failed: {e}"),
        }
        names_changed
    }

    #[allow(dead_code)]
    pub fn describe(&self) -> Vec<String> {
        self.seen.clone()
    }
}

#[cfg(target_os = "android")]
fn poll(env: &mut Env, bridge: &JObject) -> jni::errors::Result<Option<String>> {
    let next = env
        .call_method(bridge, jni_str!("poll"), jni_sig!("()Ljava/lang/String;"), &[])?
        .l()?;
    if next.is_null() {
        return Ok(None);
    }
    let next = env.cast_local::<JString>(next)?;
    let text = next.try_to_string(env)?;
    env.delete_local_ref(next);
    Ok(Some(text))
}

fn apply(pads: &mut AndroidPads, line: &str) {
    let mut parts = line.split(',');
    let kind = parts.next().unwrap_or_default();
    match kind {
        "key" => {
            if let (Some(device), Some(key), Some(down)) = (
                parts.next().and_then(|v| v.parse().ok()),
                parts.next().and_then(|v| v.parse().ok()),
                parts.next().and_then(|v| v.parse().ok()),
            ) {
                pads.key(device, key, down);
            }
        }
        "motion" => {
            if let (Some(device), Some(axis), Some(value)) = (
                parts.next().and_then(|v| v.parse().ok()),
                parts.next().and_then(|v| v.parse().ok()),
                parts.next().and_then(|v| v.parse().ok()),
            ) {
                pads.motion(device, axis, value);
            }
        }
        "gone" => {
            if let Some(device) = parts.next().and_then(|v| v.parse().ok()) {
                pads.disconnected(device);
            }
        }
        _ => {}
    }
}

pub fn describe_line(id: u64, player: Option<usize>, event: &glasswork_game::pads::PadEvent) -> String {
    log_line(id, player, event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_parses_bridge_lines() {
        let mut pads = AndroidPads::new();
        apply(&mut pads, "key,3,96,1");
        apply(&mut pads, "motion,3,0,0.5");
        apply(&mut pads, "bogus");
        apply(&mut pads, "key,3,96");
        assert!(pads.connected());
    }
}
