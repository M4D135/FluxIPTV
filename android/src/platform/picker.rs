//! Storage Access Framework. There is no storage permission or saved URI.
//! A one-shot grant is used to read the selected document in a worker.
use super::*;
use jni::{objects::JByteArray, NativeMethod};
const REQUEST: i32 = 4103;
const VIDEO: i32 = 4104;
pub(super) fn bind(env: &mut JNIEnv, ctx: &JObject, activity: *mut ANativeActivity) -> Result<()> {
    let class = env.get_object_class(ctx)?;
    env.register_native_methods(
        class,
        &[NativeMethod {
            name: "onActivityResult".into(),
            sig: "(IILandroid/content/Intent;)V".into(),
            fn_ptr: result as *mut _,
        }],
    )?;
    env.set_field(ctx, "dockHandle", "J", (activity as i64).into())
}
impl App {
    pub(super) fn choose_file(&mut self, env: &mut JNIEnv, video: bool) -> Result<()> {
        if !self.picker || self.house.current.child {
            self.note = "Sélecteur indisponible. Collez le texte de la liste.".into();
            return Ok(());
        }
        let action = env.new_string("android.intent.action.OPEN_DOCUMENT")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[(&action).into()],
        )?;
        for (method, value) in [
            ("addCategory", "android.intent.category.OPENABLE"),
            ("setType", if video { "video/*" } else { "*/*" }),
        ] {
            let s = env.new_string(value)?;
            env.call_method(
                &intent,
                method,
                "(Ljava/lang/String;)Landroid/content/Intent;",
                &[(&s).into()],
            )?;
        }
        if env
            .call_method(
                &self.view.activity,
                "startActivityForResult",
                "(Landroid/content/Intent;I)V",
                &[
                    (&intent).into(),
                    (if video { VIDEO } else { REQUEST }).into(),
                ],
            )
            .is_err()
        {
            env.exception_clear()?;
            self.note = "Sélecteur absent de ce téléviseur. Collez la liste M3U.".into();
        }
        Ok(())
    }
}
fn resolver<'a>(env: &mut JNIEnv<'a>, ctx: &JObject) -> Result<JObject<'a>> {
    env.call_method(
        ctx,
        "getContentResolver",
        "()Landroid/content/ContentResolver;",
        &[],
    )?
    .l()
}

fn read(env: &mut JNIEnv, resolver: &JObject, uri: &JObject) -> Result<Zeroizing<Vec<u8>>> {
    let stream = env
        .call_method(
            resolver,
            "openInputStream",
            "(Landroid/net/Uri;)Ljava/io/InputStream;",
            &[uri.into()],
        )?
        .l()?;
    if stream.is_null() {
        return Err(jni::errors::Error::NullPtr("document"));
    }
    let mut bytes = Zeroizing::new(Vec::new());
    let buf: JByteArray = env.new_byte_array(32768)?;
    let mut chunk = Zeroizing::new(vec![0i8; 32768]);
    let mut read = || -> Result<()> {
        loop {
            let n = env
                .call_method(&stream, "read", "([B)I", &[(&buf).into()])?
                .i()?;
            if n < 0 {
                break;
            }
            if n == 0 || n > 32768 || bytes.len() + n as usize > 16 * 1024 * 1024 {
                return Err(jni::errors::Error::NullPtr("M3U"));
            }
            env.get_byte_array_region(&buf, 0, &mut chunk[..n as usize])?;
            bytes.extend(chunk[..n as usize].iter().map(|b| *b as u8));
        }
        Ok(())
    };
    let result = read();
    if result.is_err() {
        env.exception_clear()?;
    }
    env.call_method(&stream, "close", "()V", &[])?;
    result?;
    Ok(bytes)
}
// Called by Android on the main looper. Destroy clears the per-instance
// handle. No worker holds a raw pointer or a reference to the activity.
unsafe extern "system" fn result(
    mut env: JNIEnv,
    ctx: JObject,
    request: i32,
    status: i32,
    intent: JObject,
) {
    if !matches!(request, REQUEST | VIDEO) || status != -1 || intent.is_null() {
        return;
    }
    let Ok(handle) = env.get_field(&ctx, "dockHandle", "J").and_then(|v| v.j()) else {
        let _ = env.exception_clear();
        return;
    };
    if handle == 0 {
        return;
    }
    let activity = handle as *mut ANativeActivity;
    if (*activity).instance.is_null() {
        return;
    }
    let app = &mut *(*activity).instance.cast::<App>();
    if app.house.current.child
        || app.waiting.is_some()
        || !env
            .is_same_object(&app.view.activity, &ctx)
            .unwrap_or(false)
    {
        return;
    }
    let operation = env.with_local_frame(32, |env| -> Result<()> {
        let uri = env
            .call_method(&intent, "getData", "()Landroid/net/Uri;", &[])?
            .l()?;
        if uri.is_null() {
            return Ok(());
        }
        let scheme = JString::from(
            env.call_method(&uri, "getScheme", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        if env.get_string(&scheme)?.to_str().ok() != Some("content") {
            return Ok(());
        }
        let address = JString::from(
            env.call_method(&uri, "toString", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let address: String = env.get_string(&address)?.into();
        let video = picked_video(&address, request == VIDEO, || -> Result<String> {
            let resolver = resolver(env, &ctx)?;
            let kind = env
                .call_method(
                    &resolver,
                    "getType",
                    "(Landroid/net/Uri;)Ljava/lang/String;",
                    &[(&uri).into()],
                )?
                .l()?;
            if kind.is_null() {
                Ok(String::new())
            } else {
                Ok(env.get_string(&JString::from(kind))?.into())
            }
        })?;
        if video {
            // The one-shot SAF grant stays with this activity, never in the
            // provider catalogue. Stream the document instead of buffering it.
            let video = dock_core::media::video_item(address.clone(), "Vidéo locale");
            app.document_uri = Some(address);
            if let Err(e) = app.start(env, video, false) {
                app.document_uri = None;
                return Err(e);
            }
            return Ok(());
        }
        if request == VIDEO {
            return Ok(());
        }
        let resolver = resolver(env, &ctx)?;
        let resolver = env.new_global_ref(resolver)?;
        let uri = env.new_global_ref(uri)?;
        let mut vm = env.get_java_vm()?;
        let member = app.house.current.clone();
        let volatile = app.options.volatile;
        let Some(slot) = (0..8u8).find(|s| volatile || !cache::slot_file(&app.dir, *s).exists())
        else {
            app.note = "Retirez une source avant d’en ajouter une autre.".into();
            return Ok(());
        };
        let dir = app.dir.clone();
        app.loading = "Lecture du fichier M3U…";
        app.waiting = worker(move || {
            let data = {
                let mut e = vm
                    .attach_current_thread()
                    .map_err(|_| "Sélecteur indisponible.")?;
                let result = read(&mut e, &resolver, &uri);
                if result.is_err() {
                    let _ = e.exception_clear();
                }
                result.map_err(|_| "Document inaccessible ou supérieur à 16 Mio.")?
            };
            let raw = document(&data)?;
            drop(data);
            let header = Header {
                source: Source::Playlist(raw),
                mpeg: false,
                volatile,
                guide: None,
                stale_guide: Some(false),
                saved: epoch(),
            };
            Catalogue::fetch(header, slot, &dir, &mut vm, &member).map(Loaded::Catalog)
        });
        app.timer_mode();
        app.draw(env)
    });
    if operation.is_err() {
        let _ = env.exception_clear();
        app.note = "Fichier indisponible.".into();
    }
}
