use jni::objects::JValue;
use jni::{jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

use crate::android_bridge::Bridge;

const CLASS: &str = "org.glasswork.screen.ScreenBridge";

pub(crate) struct AndroidScreen {
    bridge: Bridge,
}

impl AndroidScreen {
    pub(crate) fn new(app: &AndroidApp) -> Option<AndroidScreen> {
        match Bridge::new(app, CLASS) {
            Ok(bridge) => Some(AndroidScreen { bridge }),
            Err(e) => {
                log::warn!("no {CLASS} in the APK, full screen is not available: {e}");
                None
            }
        }
    }

    pub(crate) fn fullscreen(&self, on: bool) -> bool {
        let done = self.bridge.vm.attach_current_thread(|env| {
            env.call_method(
                &self.bridge.object,
                jni_str!("fullscreen"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(on)],
            )?;
            Ok::<_, jni::errors::Error>(())
        });
        if let Err(e) = &done {
            log::error!("changing full screen failed: {e}");
        }
        done.is_ok()
    }
}
