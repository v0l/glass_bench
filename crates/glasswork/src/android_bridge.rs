#![allow(unsafe_code)]

use jni::objects::{JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::{JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

pub(crate) struct Bridge {
    pub(crate) vm: JavaVM,
    pub(crate) object: Global<JObject<'static>>,
}

impl Bridge {
    pub(crate) fn new(app: &AndroidApp, class: &str) -> jni::errors::Result<Bridge> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        let activity = app.activity_as_ptr();
        let object = vm.attach_current_thread(|env| {
            let activity = unsafe { JObject::from_raw(env, activity.cast()) };
            let loader = env
                .call_method(
                    &activity,
                    jni_str!("getClassLoader"),
                    jni_sig!("()Ljava/lang/ClassLoader;"),
                    &[],
                )?
                .l()?;
            let name = JString::from_str(env, class)?;
            let class = env
                .call_method(
                    &loader,
                    jni_str!("loadClass"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let class = env.cast_local::<JClass>(class)?;
            let object = env.new_object(
                &class,
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(&activity)],
            )?;
            env.new_global_ref(&object)
        })?;
        Ok(Bridge { vm, object })
    }
}
