//! A descriptor for the player, with callbacks on Android's HandlerThread.
//! Callback handles index weak references. A late read can never dereference a
//! released Rust pointer or accidentally use a different film's URL.
use crate::network::relay::Relay;
use jni::{
    errors::{Error, Result},
    objects::{GlobalRef, JByteArray, JObject, JThrowable},
    JNIEnv, JavaVM, NativeMethod,
};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicI64, Ordering},
    Arc, LazyLock, Mutex, Weak,
};
static NEXT: AtomicI64 = AtomicI64::new(1);
static FILES: LazyLock<Mutex<HashMap<i64, Weak<Relay>>>> = LazyLock::new(Default::default);

fn handle(env: &mut JNIEnv, obj: &JObject) -> Result<i64> {
    env.get_field(obj, "dockHandle", "J")?.j()
}
fn get(env: &mut JNIEnv, obj: &JObject) -> Option<Arc<Relay>> {
    let id = handle(env, obj).ok()?;
    FILES.lock().ok()?.get(&id)?.upgrade()
}
fn failure(env: &mut JNIEnv) {
    if env.exception_check().unwrap_or(true) {
        return;
    }
    let report = |env: &mut JNIEnv| -> Result<()> {
        let op = env.new_string("lecture vidéo")?;
        let err = env.new_object(
            "android/system/ErrnoException",
            "(Ljava/lang/String;I)V",
            &[(&op).into(), libc::EIO.into()],
        )?;
        env.throw(JThrowable::from(err))
    };
    let _ = report(env);
}
extern "system" fn size(mut env: JNIEnv, obj: JObject) -> i64 {
    if let Some(session) = get(&mut env, &obj) {
        session.length as i64
    } else {
        failure(&mut env);
        0
    }
}
extern "system" fn read(
    mut env: JNIEnv,
    obj: JObject,
    offset: i64,
    n: i32,
    out: JByteArray,
) -> i32 {
    let mut serve = || -> Option<i32> {
        if offset < 0 || n < 0 || n > env.get_array_length(&out).ok()? {
            return None;
        }
        let data = get(&mut env, &obj)?.read(offset as u64, n as usize).ok()?;
        // jbyte and u8 have identical size, alignment and bit patterns.
        let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<i8>(), data.len()) };
        env.set_byte_array_region(&out, 0, bytes).ok()?;
        Some(data.len() as i32)
    };
    match serve() {
        Some(n) => n,
        None => {
            failure(&mut env);
            0
        }
    }
}
extern "system" fn release(mut env: JNIEnv, obj: JObject) {
    if let Ok(id) = handle(&mut env, &obj) {
        if let Some(session) = FILES
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&id))
            .and_then(|w| w.upgrade())
        {
            session.revoke()
        }
    }
}

pub(super) struct Descriptor {
    vm: JavaVM,
    thread: GlobalRef,
    fd: Option<GlobalRef>,
    session: Arc<Relay>,
    id: i64,
}
impl Descriptor {
    pub fn new(env: &mut JNIEnv, ctx: &JObject, session: Arc<Relay>) -> Result<Self> {
        let class = super::load_class(env, ctx, "fr.estrasse.flux.rust.DockMediaFile")?;
        env.register_native_methods(
            &class,
            &[
                NativeMethod {
                    name: "onGetSize".into(),
                    sig: "()J".into(),
                    fn_ptr: size as *mut _,
                },
                NativeMethod {
                    name: "onRead".into(),
                    sig: "(JI[B)I".into(),
                    fn_ptr: read as *mut _,
                },
                NativeMethod {
                    name: "onRelease".into(),
                    sig: "()V".into(),
                    fn_ptr: release as *mut _,
                },
            ],
        )?;
        let obj = env.new_object(class, "()V", &[])?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        env.set_field(&obj, "dockHandle", "J", id.into())?;
        let name = env.new_string("Dock VOD")?;
        let thread = env.new_object(
            "android/os/HandlerThread",
            "(Ljava/lang/String;)V",
            &[(&name).into()],
        )?;
        let mut this = Self {
            vm: env.get_java_vm()?,
            thread: env.new_global_ref(&thread)?,
            fd: None,
            session,
            id,
        };
        FILES
            .lock()
            .map_err(|_| Error::NullPtr("relais"))?
            .insert(id, Arc::downgrade(&this.session));
        env.call_method(&thread, "start", "()V", &[])?;
        let looper = env
            .call_method(&thread, "getLooper", "()Landroid/os/Looper;", &[])?
            .l()?;
        let handler = env.new_object(
            "android/os/Handler",
            "(Landroid/os/Looper;)V",
            &[(&looper).into()],
        )?;
        let storage = env.new_string("storage")?;
        let manager = env
            .call_method(
                ctx,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[(&storage).into()],
            )?
            .l()?;
        let fd=env.call_method(manager,"openProxyFileDescriptor","(ILandroid/os/ProxyFileDescriptorCallback;Landroid/os/Handler;)Landroid/os/ParcelFileDescriptor;",&[0x10000000i32.into(),(&obj).into(),(&handler).into()])?.l()?;
        this.fd = Some(env.new_global_ref(fd)?);
        Ok(this)
    }
    pub fn file<'a>(&self, env: &mut JNIEnv<'a>) -> Result<JObject<'a>> {
        env.call_method(
            self.fd.as_ref().ok_or(Error::NullPtr("descripteur"))?,
            "getFileDescriptor",
            "()Ljava/io/FileDescriptor;",
            &[],
        )?
        .l()
    }
    pub fn received(&self) -> u64 {
        self.session.delivered.load(Ordering::Relaxed)
    }
    pub fn revoke(&self) {
        self.session.revoke()
    }
}
impl Drop for Descriptor {
    fn drop(&mut self) {
        self.revoke();
        if let Ok(mut map) = FILES.lock() {
            map.remove(&self.id);
        }
        if let Ok(mut env) = self.vm.attach_current_thread() {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            if let Some(fd) = self.fd.take() {
                super::release(&mut env, &fd, "close");
            }
            if env
                .call_method(&self.thread, "quitSafely", "()Z", &[])
                .is_err()
            {
                let _ = env.exception_clear();
            }
        }
    }
}
