//! Only query IDs returned by DocumentsContract in the chosen tree. No broad
//! storage permissions, filesystem path inference or direct network access.
use super::*;
use crate::storage::{video, Video};
use std::collections::{HashSet, VecDeque};
const DOCUMENTS: &str = "android/provider/DocumentsContract";
const MAX_ROWS: usize = 12000;
const MAX_DEPTH: usize = 24;

fn parse<'a>(env: &mut JNIEnv<'a>, address: &str) -> Result<JObject<'a>> {
    let s = env.new_string(address)?;
    env.call_static_method(
        "android/net/Uri",
        "parse",
        "(Ljava/lang/String;)Landroid/net/Uri;",
        &[(&s).into()],
    )?
    .l()
}
fn string(env: &mut JNIEnv, raw: JObject) -> Result<String> {
    if raw.is_null() {
        return Ok(String::new());
    }
    let s = JString::from(raw);
    let value: String = env.get_string(&s)?.into();
    Ok(value)
}
fn cell(env: &mut JNIEnv, cursor: &JObject, n: i32) -> Result<String> {
    let obj = env
        .call_method(cursor, "getString", "(I)Ljava/lang/String;", &[n.into()])?
        .l()?;
    string(env, obj)
}
fn bound() -> jni::errors::Error {
    jni::errors::Error::NullPtr("tree")
}
fn document<'a>(
    env: &mut JNIEnv<'a>,
    tree: &JObject,
    id: &str,
    children: bool,
) -> Result<JObject<'a>> {
    let id = env.new_string(id)?;
    let method = if children {
        "buildChildDocumentsUriUsingTree"
    } else {
        "buildDocumentUriUsingTree"
    };
    env.call_static_method(
        DOCUMENTS,
        method,
        "(Landroid/net/Uri;Ljava/lang/String;)Landroid/net/Uri;",
        &[tree.into(), (&id).into()],
    )?
    .l()
}

// Projection order is stable. Close the cursor even when a provider throws.
fn query(
    env: &mut JNIEnv,
    resolver: &JObject,
    uri: &JObject,
    projection: &JObject,
    mut visit: impl FnMut(&mut JNIEnv, &JObject) -> Result<()>,
) -> Result<()> {
    let none = JObject::null();
    let cursor=env.call_method(
        resolver,"query",
        "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
        &[uri.into(),projection.into(),(&none).into(),(&none).into(),(&none).into()],
    )?.l()?;
    if cursor.is_null() {
        return Err(bound());
    }
    let reading = (|| -> Result<()> {
        while env.call_method(&cursor, "moveToNext", "()Z", &[])?.z()? {
            env.with_local_frame(12, |e| visit(e, &cursor))?;
        }
        Ok(())
    })();
    if reading.is_err() {
        env.exception_clear()?
    }
    env.call_method(&cursor, "close", "()V", &[])?;
    reading
}

fn scan(env: &mut JNIEnv, resolver: &JObject, mut root: Location, preview: bool) -> Result<Scan> {
    let tree = parse(env, &root.tree)?;
    let raw = env
        .call_static_method(
            DOCUMENTS,
            "getTreeDocumentId",
            "(Landroid/net/Uri;)Ljava/lang/String;",
            &[(&tree).into()],
        )?
        .l()?;
    let id = string(env, raw)?;
    if id.is_empty() || id.len() > 4096 {
        return Err(bound());
    }
    let projection = env.new_object_array(3, "java/lang/String", JObject::null())?;
    for (i, column) in ["document_id", "_display_name", "mime_type"]
        .iter()
        .enumerate()
    {
        let s = env.new_string(*column)?;
        env.set_object_array_element(&projection, i as i32, s)?;
    }
    let top = document(env, &tree, &id, false)?;
    query(env, resolver, &top, &projection, |e, c| {
        if let Some(name) = checked_text(&cell(e, c, 1)?, 120) {
            root.title = name
        }
        Ok(())
    })?;
    let mut seen = HashSet::from([id.clone()]);
    let mut todo = VecDeque::from([(id, String::new(), 0usize)]);
    let mut videos = vec![];
    let mut rows = 0;
    while let Some((id, prefix, depth)) = todo.pop_front() {
        env.with_local_frame(8, |e| {
            let children = document(e, &tree, &id, true)?;
            query(e, resolver, &children, &projection, |env, cursor| {
                rows += 1;
                if rows > MAX_ROWS {
                    return Err(bound());
                }
                let child = cell(env, cursor, 0)?;
                if child.is_empty() || child.len() > 4096 || !seen.insert(child.clone()) {
                    return Ok(());
                }
                let Some(name) = checked_text(&cell(env, cursor, 1)?, 255) else {
                    return Ok(());
                };
                let mime = cell(env, cursor, 2)?;
                let title = format!("{prefix}{name}");
                if mime == "vnd.android.document/directory" {
                    if preview || root.recursive {
                        if depth >= MAX_DEPTH || title.len() > 1024 {
                            return Err(bound());
                        }
                        todo.push_back((child, format!("{title} / "), depth + 1));
                    }
                } else if video(&mime, &name) {
                    let uri = document(env, &tree, &child, false)?;
                    let addr = env
                        .call_method(&uri, "toString", "()Ljava/lang/String;", &[])?
                        .l()?;
                    let uri = string(env, addr)?;
                    if uri.starts_with("content://") && uri.len() <= 8192 {
                        videos.push(Video {
                            title,
                            uri,
                            nested: depth > 0,
                        });
                    }
                }
                Ok(())
            })
        })?;
    }
    videos.sort_unstable_by(|a, b| a.title.cmp(&b.title));
    Ok(Scan { root, videos })
}

impl App {
    pub(in crate::platform) fn scan_tree(
        &mut self,
        env: &mut JNIEnv,
        root: Location,
        preview: bool,
    ) -> Result<()> {
        if self.house.current.child || !root.tree.starts_with("content://") {
            return Ok(());
        }
        let r = resolver(env, &self.view.activity)?;
        let r = env.new_global_ref(r)?;
        let vm = env.get_java_vm()?;
        self.loading = "Lecture du dossier…";
        self.waiting = worker(move || {
            let mut env = vm.attach_current_thread().map_err(|_| MISSING)?;
            scan(&mut env,&r,root,preview).map(|scan|Loaded::Folder(scan,preview)).map_err(|_|{
                let _=env.exception_clear();
                "Dossier inaccessible ou trop grand. Vérifiez le disque, le partage et l’autorisation, ou choisissez un sous-dossier.".into()
            })
        });
        self.timer_mode();
        self.draw(env)
    }
    pub(in crate::platform) fn folder_permission(
        &self,
        env: &mut JNIEnv,
        tree: &str,
        take: bool,
    ) -> bool {
        if self.house.current.child {
            return false;
        }
        let result = env.with_local_frame(8, |e| -> Result<()> {
            let r = resolver(e, &self.view.activity)?;
            let u = parse(e, tree)?;
            e.call_method(
                &r,
                if take {
                    "takePersistableUriPermission"
                } else {
                    "releasePersistableUriPermission"
                },
                "(Landroid/net/Uri;I)V",
                &[(&u).into(), 1i32.into()],
            )?;
            Ok(())
        });
        if result.is_err() {
            let _ = env.exception_clear();
        }
        result.is_ok()
    }
}
