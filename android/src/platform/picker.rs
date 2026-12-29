//! Android SAF. Each result must match an explicit pending user action.
//! Only a confirmed document tree may retain a read grant.
use super::*;
use jni::{objects::JByteArray, NativeMethod};
mod tree;
const REQUEST: i32 = 4103;
const WRITE: i32 = 4105;
const READ: i32 = 4106;
const TREE: i32 = 4107;
pub(in crate::platform) enum Request {
    File(bool),
    Write(Zeroizing<String>),
    Restore,
    Tree(Origin),
}
impl Request {
    fn code(&self) -> i32 {
        match self {
            Self::File(true) => VIDEO,
            Self::File(false) => REQUEST,
            Self::Write(_) => WRITE,
            Self::Restore => READ,
            Self::Tree(_) => TREE,
        }
    }
}
const MISSING: &str =
    "Sélecteur Android indisponible. Pour une sauvegarde, utilisez le presse-papiers.";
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
        self.choose(env, Request::File(video))
    }
    pub(super) fn choose(&mut self, env: &mut JNIEnv, request: Request) -> Result<()> {
        if !self.picker || self.house.current.child {
            self.note = MISSING.into();
            return Ok(());
        }
        let code = request.code();
        let action = env.new_string(match code {
            WRITE => "android.intent.action.CREATE_DOCUMENT",
            TREE => "android.intent.action.OPEN_DOCUMENT_TREE",
            _ => "android.intent.action.OPEN_DOCUMENT",
        })?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[(&action).into()],
        )?;
        if code != TREE {
            for (method, value) in [
                ("addCategory", "android.intent.category.OPENABLE"),
                (
                    "setType",
                    match code {
                        VIDEO => "video/*",
                        WRITE => "application/json",
                        _ => "*/*",
                    },
                ),
            ] {
                let s = env.new_string(value)?;
                env.call_method(
                    &intent,
                    method,
                    "(Ljava/lang/String;)Landroid/content/Intent;",
                    &[(&s).into()],
                )?;
            }
        }
        if code == WRITE {
            let key = env.new_string("android.intent.extra.TITLE")?;
            let title = env.new_string(format!("Dock-Player-{}.json", epoch()))?;
            env.call_method(
                &intent,
                "putExtra",
                "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                &[(&key).into(), (&title).into()],
            )?;
        }
        if env
            .call_method(
                &self.view.activity,
                "startActivityForResult",
                "(Landroid/content/Intent;I)V",
                &[(&intent).into(), code.into()],
            )
            .is_err()
        {
            env.exception_clear()?;
            self.note = MISSING.into();
        } else {
            self.picking = Some(request);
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

fn read(
    env: &mut JNIEnv,
    resolver: &JObject,
    uri: &JObject,
    limit: usize,
) -> Result<Zeroizing<Vec<u8>>> {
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
            if n == 0 || n > 32768 || bytes.len() + n as usize > limit {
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
    if !matches!(request, REQUEST | VIDEO | READ | WRITE | TREE) {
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
    if app.picking.as_ref().map(Request::code) != Some(request) {
        return;
    }
    let Some(pick) = app.picking.take() else {
        return;
    };
    if status != -1 || intent.is_null() {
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
        if let Request::Tree(origin) = pick {
            return app.scan_tree(
                env,
                Location {
                    tree: address,
                    title: origin.label().into(),
                    origin,
                    class: Class::Movies,
                    recursive: true,
                },
                true,
            );
        }
        if matches!(request, READ | WRITE) {
            let r = resolver(env, &ctx)?;
            let r = env.new_global_ref(r)?;
            let u = env.new_global_ref(&uri)?;
            let vm = env.get_java_vm()?;
            app.loading = if request == WRITE {
                "Écriture de la sauvegarde…"
            } else {
                "Lecture de la sauvegarde…"
            };
            app.waiting = worker(move || {
                let mut e = vm.attach_current_thread().map_err(|_| MISSING)?;
                if let Request::Write(data) = pick {
                    if write(&mut e, &r, &u, data.as_bytes()).is_err() {
                        let _ = e.exception_clear();
                        return Err(
                            "Écriture refusée. Vérifiez le fournisseur et l’espace disponible."
                                .into(),
                        );
                    }
                    Ok(Loaded::Written)
                } else {
                    let data = read(&mut e, &r, &u, dock_core::portable::LIMIT).map_err(|_| {
                        let _ = e.exception_clear();
                        "Sauvegarde inaccessible ou supérieure à 2 Mio."
                    })?;
                    backup::Preview::parse(&data).map(Loaded::Backup)
                }
            });
            app.timer_mode();
            return app.draw(env);
        }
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
                let result = read(&mut e, &resolver, &uri, 16 * 1024 * 1024);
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

fn write(env: &mut JNIEnv, resolver: &JObject, uri: &JObject, data: &[u8]) -> Result<()> {
    let bytes = env.byte_array_from_slice(data)?;
    let stream = env
        .call_method(
            resolver,
            "openOutputStream",
            "(Landroid/net/Uri;)Ljava/io/OutputStream;",
            &[uri.into()],
        )?
        .l()?;
    if stream.is_null() {
        return Err(jni::errors::Error::NullPtr("document"));
    }
    let wrote = env
        .call_method(&stream, "write", "([B)V", &[(&bytes).into()])
        .map(|_| ());
    if wrote.is_err() {
        env.exception_clear()?;
    }
    env.call_method(&stream, "close", "()V", &[])?;
    wrote
}
