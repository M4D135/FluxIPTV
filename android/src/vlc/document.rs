//! A one-shot SAF grant. No activity or file path crosses into the worker.
use super::*;
use jni::JavaVM;

pub struct Document {
    parcel: GlobalRef,
    vm: Arc<JavaVM>,
    ui: std::thread::ThreadId,
}

pub struct DocumentRequest {
    pending: Pending<Document>,
    signal: GlobalRef,
    vm: Arc<JavaVM>,
}

impl DocumentRequest {
    pub fn take(request: &mut Option<Self>) -> Option<std::result::Result<Document, String>> {
        let result = crate::browse::take_finished(&mut request.as_mut()?.pending)?;
        *request = None;
        Some(result)
    }
}

fn off_thread(
    vm: Arc<JavaVM>,
    action: impl FnOnce(&mut JNIEnv) + Send + 'static,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .spawn(move || {
            if let Ok(mut env) = vm.attach_current_thread() {
                action(&mut env);
            }
        })
        .map(drop)
}

impl Drop for DocumentRequest {
    fn drop(&mut self) {
        // A consumed result disarms cancellation. Otherwise close any queued
        // descriptor and notify the provider off the UI thread (Binder IPC).
        let Some(pending) = self.pending.take() else {
            return;
        };
        let signal = self.signal.clone();
        let _ = off_thread(self.vm.clone(), move |env| {
            drop(pending);
            release(env, &signal, "cancel");
        });
    }
}

impl Document {
    pub fn request(env: &mut JNIEnv, ctx: &JObject, play: &Play) -> Result<DocumentRequest> {
        let app = env
            .call_method(
                ctx,
                "getApplicationContext",
                "()Landroid/content/Context;",
                &[],
            )?
            .l()?;
        let resolver = env
            .call_method(
                app,
                "getContentResolver",
                "()Landroid/content/ContentResolver;",
                &[],
            )?
            .l()?;
        let resolver = env.new_global_ref(resolver)?;
        if resolver.is_null() {
            return Err(Error::NullPtr("resolver"));
        }
        let signal = env.new_object("android/os/CancellationSignal", "()V", &[])?;
        let signal = env.new_global_ref(signal)?;
        if signal.is_null() {
            return Err(Error::NullPtr("cancel"));
        }
        let cancel = signal.clone();
        let vm = Arc::new(env.get_java_vm()?);
        let opener = vm.clone();
        let address = play.item.url.clone();
        let position = play.position;
        let retries = play.retries;
        let ui = std::thread::current().id();
        let pending = worker(move || {
            let parcel = {
                let mut env = opener
                    .attach_current_thread()
                    .map_err(|_| "Sélecteur indisponible.")?;
                let result = Self::open(&mut env, &resolver, &address, &cancel);
                drop(resolver);
                drop(cancel);
                let parcel = result.map_err(|_| {
                    let _ = env.exception_clear();
                    "Document indisponible."
                })?;
                // This hint changes neither the position nor the VLC buffer.
                // Some document providers lack a size or do not support advice.
                if Self::warm(&mut env, &parcel, position, retries).is_err() {
                    let _ = env.exception_clear();
                }
                parcel
            };
            Ok(Self {
                parcel,
                vm: opener,
                ui,
            })
        });
        Ok(DocumentRequest {
            pending,
            signal,
            vm,
        })
    }

    fn open(
        env: &mut JNIEnv,
        resolver: &JObject,
        address: &str,
        signal: &JObject,
    ) -> Result<GlobalRef> {
        let text = env.new_string(address)?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[(&text).into()],
            )?
            .l()?;
        let mode = env.new_string("r")?;
        let parcel = env
            .call_method(
                resolver,
                "openFileDescriptor",
                "(Landroid/net/Uri;Ljava/lang/String;Landroid/os/CancellationSignal;)Landroid/os/ParcelFileDescriptor;",
                &[(&uri).into(), (&mode).into(), signal.into()],
            )?
            .l()?;
        if parcel.is_null() {
            return Err(Error::NullPtr("document"));
        }
        match env.new_global_ref(&parcel) {
            Ok(global) if !global.is_null() => Ok(global),
            _ => {
                close(env, &parcel);
                Err(Error::NullPtr("document"))
            }
        }
    }

    fn warm(env: &mut JNIEnv, parcel: &JObject, position: i32, retries: u8) -> Result<()> {
        let size = env.call_method(parcel, "getStatSize", "()J", &[])?.j()?;
        if let Some(len) = crate::browse::document_read_ahead(size, position, retries) {
            let fd = env.call_method(parcel, "getFd", "()I", &[])?.i()?;
            // Borrowed from the still-open ParcelFileDescriptor. Never read or
            // seek this descriptor here, even if the kernel declines the hint.
            unsafe {
                libc::posix_fadvise(fd, 0, len.into(), libc::POSIX_FADV_WILLNEED);
            }
        }
        Ok(())
    }

    pub(crate) fn raw_number(&self, env: &mut JNIEnv) -> Result<i32> {
        env.call_method(&self.parcel, "getFd", "()I", &[])?.i()
    }
    pub(super) fn file<'a>(&self, env: &mut JNIEnv<'a>) -> Result<JObject<'a>> {
        env.call_method(
            &self.parcel,
            "getFileDescriptor",
            "()Ljava/io/FileDescriptor;",
            &[],
        )?
        .l()
    }
}

// A Java exception can still be pending if Player construction failed.
// JNI forbids calling close() until that exception has been cleared.
fn close(env: &mut JNIEnv, parcel: &JObject) {
    let pending = env.exception_occurred().ok().filter(|e| !e.is_null());
    if pending.is_some() {
        let _ = env.exception_clear();
    }
    release(env, parcel, "close");
    if let Some(exception) = pending {
        let _ = env.throw(exception);
    }
}

// Back, suspend and a failed VLC launch can all win the race with open().
// The last owner closes the grant even when the receiver has gone away.
impl Drop for Document {
    fn drop(&mut self) {
        // Failure before Player takes ownership can still leave an exception
        // on the UI looper. Leave it untouched and close on an attached worker.
        if std::thread::current().id() == self.ui {
            let parcel = self.parcel.clone();
            if off_thread(self.vm.clone(), move |env| close(env, &parcel)).is_ok() {
                return;
            }
        }
        if let Ok(mut env) = self.vm.attach_current_thread() {
            close(&mut env, &self.parcel);
        }
    }
}
