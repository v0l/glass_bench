#![allow(unsafe_code)]

use glass_bench_core::input::Ime;
use glass_bench_core::text_field::TextState;
use glass_bench_core::text_focus::KeyboardHint;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

use crate::android_text::{Action, TextMirror, utf16_offset};

const CLASS: &str = "org.glassbench.text.TextBridge";

pub struct AndroidInput {
    vm: JavaVM,
    bridge: Global<JObject<'static>>,
    mirror: TextMirror,
}

impl AndroidInput {
    pub fn attach(app: &AndroidApp) -> Option<AndroidInput> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        let activity = app.activity_as_ptr();
        let bridge = vm.attach_current_thread(|env| {
            let activity = unsafe { JObject::from_raw(env, activity.cast()) };
            let loader = env
                .call_method(
                    &activity,
                    jni_str!("getClassLoader"),
                    jni_sig!("()Ljava/lang/ClassLoader;"),
                    &[],
                )?
                .l()?;
            let name = JString::from_str(env, CLASS)?;
            let class = env
                .call_method(
                    &loader,
                    jni_str!("loadClass"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let class = env.cast_local::<JClass>(class)?;
            let bridge = env.new_object(
                &class,
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(&activity)],
            )?;
            env.new_global_ref(&bridge)
        });
        match bridge {
            Ok(bridge) => Some(AndroidInput {
                vm,
                bridge,
                mirror: TextMirror::default(),
            }),
            Err(e) => {
                log::warn!("no {CLASS} in the APK, soft keyboards send key events only: {e}");
                None
            }
        }
    }

    pub fn receive(&mut self) -> Vec<Ime> {
        let bridge = &self.bridge;
        let updates = self.vm.attach_current_thread(|env| {
            let mut updates = Vec::new();
            while let Some(update) = poll(env, bridge)? {
                updates.push(update);
            }
            Ok::<_, jni::errors::Error>(updates)
        });
        match updates {
            Ok(updates) => updates
                .iter()
                .filter_map(|u| self.mirror.receive(u))
                .collect(),
            Err(e) => {
                log::error!("reading the soft keyboard failed: {e}");
                Vec::new()
            }
        }
    }

    pub fn sync(&mut self, show_requested: bool, current: Option<(KeyboardHint, TextState)>) {
        let Some(action) = self.mirror.sync(show_requested, current) else {
            return;
        };
        let bridge = &self.bridge;
        let done = self
            .vm
            .attach_current_thread(|env| perform(env, bridge, &action));
        if let Err(e) = done {
            log::error!("driving the soft keyboard failed: {e}");
        }
    }
}

fn poll(env: &mut Env, bridge: &JObject) -> jni::errors::Result<Option<String>> {
    let next = env
        .call_method(
            bridge,
            jni_str!("poll"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    if next.is_null() {
        return Ok(None);
    }
    let next = env.cast_local::<JString>(next)?;
    let text = next.try_to_string(env)?;
    env.delete_local_ref(next);
    Ok(Some(text))
}

fn offsets(state: &TextState) -> (i32, i32) {
    let units = |at| i32::try_from(utf16_offset(&state.text, at)).unwrap_or(i32::MAX);
    (units(state.anchor), units(state.caret))
}

fn perform(env: &mut Env, bridge: &JObject, action: &Action) -> jni::errors::Result<()> {
    match action {
        Action::Show {
            generation,
            input_type,
            ime_options,
            state,
        } => {
            let text = JString::from_str(env, &state.text)?;
            let (anchor, caret) = offsets(state);
            env.call_method(
                bridge,
                jni_str!("show"),
                jni_sig!("(IIILjava/lang/String;II)V"),
                &[
                    JValue::Int(*generation),
                    JValue::Int(*input_type),
                    JValue::Int(*ime_options),
                    JValue::Object(&text),
                    JValue::Int(anchor),
                    JValue::Int(caret),
                ],
            )?;
        }
        Action::Update { generation, state } => {
            let text = JString::from_str(env, &state.text)?;
            let (anchor, caret) = offsets(state);
            env.call_method(
                bridge,
                jni_str!("update"),
                jni_sig!("(ILjava/lang/String;II)V"),
                &[
                    JValue::Int(*generation),
                    JValue::Object(&text),
                    JValue::Int(anchor),
                    JValue::Int(caret),
                ],
            )?;
        }
        Action::Hide => {
            env.call_method(bridge, jni_str!("hide"), jni_sig!("()V"), &[])?;
        }
    }
    Ok(())
}
