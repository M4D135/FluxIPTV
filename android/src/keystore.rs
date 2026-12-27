//! Android's KeyStore holds the non-exportable wrapping key. The provider
//! chooses a fresh IV on encrypt. Only one small operation is needed per import.
use super::cache::{invalid, Key, Vault, WRAPPED};
use jni::{
    errors::Result,
    objects::{JByteArray, JObject},
    JNIEnv, JavaVM,
};
use std::{fs, io, path::Path};
use zeroize::Zeroizing;

const BUILDER: &str = "android/security/keystore/KeyGenParameterSpec$Builder";
const ALIAS: &str = "fr.estrasse.flux.rust.private-catalogue.v2";
const TMDB_ALIAS: &str = "fr.estrasse.flux.rust.tmdb.v1";
static CREATION: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn key<'a>(env: &mut JNIEnv<'a>, create: bool, alias: &str) -> Result<JObject<'a>> {
    let _guard = CREATION.lock().unwrap_or_else(|e| e.into_inner());
    let provider = env.new_string("AndroidKeyStore")?;
    let store = env
        .call_static_method(
            "java/security/KeyStore",
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/KeyStore;",
            &[(&provider).into()],
        )?
        .l()?;
    let null = JObject::null();
    env.call_method(
        &store,
        "load",
        "(Ljava/io/InputStream;[C)V",
        &[(&null).into(), (&null).into()],
    )?;
    let alias = env.new_string(alias)?;
    if env
        .call_method(
            &store,
            "containsAlias",
            "(Ljava/lang/String;)Z",
            &[(&alias).into()],
        )?
        .z()?
    {
        return env
            .call_method(
                &store,
                "getKey",
                "(Ljava/lang/String;[C)Ljava/security/Key;",
                &[(&alias).into(), (&null).into()],
            )?
            .l();
    }
    if !create {
        return Err(jni::errors::Error::NullPtr("AndroidKeyStore"));
    }
    let builder = env.new_object(
        BUILDER,
        "(Ljava/lang/String;I)V",
        &[(&alias).into(), 3.into()],
    )?;
    for (name, value) in [
        ("setBlockModes", "GCM"),
        ("setEncryptionPaddings", "NoPadding"),
    ] {
        let text = env.new_string(value)?;
        let array = env.new_object_array(1, "java/lang/String", &text)?;
        env.call_method(
            &builder,
            name,
            "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            &[(&array).into()],
        )?;
    }
    env.call_method(
        &builder,
        "setKeySize",
        "(I)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
        &[256.into()],
    )?;
    let spec = env
        .call_method(
            builder,
            "build",
            "()Landroid/security/keystore/KeyGenParameterSpec;",
            &[],
        )?
        .l()?;
    let algorithm = env.new_string("AES")?;
    let generator = env
        .call_static_method(
            "javax/crypto/KeyGenerator",
            "getInstance",
            "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyGenerator;",
            &[(&algorithm).into(), (&provider).into()],
        )?
        .l()?;
    env.call_method(
        &generator,
        "init",
        "(Ljava/security/spec/AlgorithmParameterSpec;)V",
        &[(&spec).into()],
    )?;
    env.call_method(generator, "generateKey", "()Ljavax/crypto/SecretKey;", &[])?
        .l()
}

fn run(
    env: &mut JNIEnv,
    data: &[u8],
    iv: Option<&[u8]>,
    alias: &str,
) -> Result<Zeroizing<Vec<u8>>> {
    let key = key(env, iv.is_none(), alias)?;
    let transform = env.new_string("AES/GCM/NoPadding")?;
    let cipher = env
        .call_static_method(
            "javax/crypto/Cipher",
            "getInstance",
            "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
            &[(&transform).into()],
        )?
        .l()?;
    let mut result = Zeroizing::new(Vec::new());
    if let Some(iv) = iv {
        let nonce = env.byte_array_from_slice(iv)?;
        let gcm = env.new_object(
            "javax/crypto/spec/GCMParameterSpec",
            "(I[B)V",
            &[128.into(), (&nonce).into()],
        )?;
        env.call_method(
            &cipher,
            "init",
            "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V",
            &[2.into(), (&key).into(), (&gcm).into()],
        )?;
    } else {
        env.call_method(
            &cipher,
            "init",
            "(ILjava/security/Key;)V",
            &[1.into(), (&key).into()],
        )?;
        let nonce = JByteArray::from(env.call_method(&cipher, "getIV", "()[B", &[])?.l()?);
        result.extend(env.convert_byte_array(nonce)?);
    }
    let input = env.byte_array_from_slice(data)?;
    let output = JByteArray::from(
        env.call_method(cipher, "doFinal", "([B)[B", &[(&input).into()])?
            .l()?,
    );
    result.extend_from_slice(&Zeroizing::new(env.convert_byte_array(&output)?));
    if iv.is_some() {
        env.set_byte_array_region(&output, 0, &[0; 32])?;
    } else {
        env.set_byte_array_region(&input, 0, &[0; 32])?;
    }
    Ok(result)
}
fn transform(
    vm: &JavaVM,
    data: &[u8],
    iv: Option<&[u8]>,
    alias: &str,
) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut env = vm.attach_current_thread().map_err(|_| invalid())?;
    env.with_local_frame(48, |env| run(env, data, iv, alias))
        .map_err(|_| {
            let _ = env.exception_clear();
            invalid()
        })
}
impl Vault for JavaVM {
    fn wrap(&mut self, data: &Key) -> io::Result<[u8; WRAPPED]> {
        let bytes = transform(self, data.as_ref(), None, ALIAS)?;
        bytes.as_slice().try_into().map_err(|_| invalid())
    }
    fn unwrap_key(&mut self, envelope: &[u8; WRAPPED]) -> io::Result<Key> {
        let bytes = transform(self, &envelope[12..], Some(&envelope[..12]), ALIAS)?;
        Ok(Zeroizing::new(
            bytes.as_slice().try_into().map_err(|_| invalid())?,
        ))
    }
}

/// Separate non-exportable alias. Neither catalogue backups nor settings
/// contain the optional service credential.
pub const TMDB_FILE: &str = "tmdb.dat";
pub fn save_tmdb(vm: &JavaVM, dir: &Path, key: &str) -> io::Result<()> {
    if !dock_core::online::valid_tmdb(key) {
        return Err(invalid());
    }
    let bytes = transform(vm, key.as_bytes(), None, TMDB_ALIAS)?;
    if bytes.len() != WRAPPED {
        return Err(invalid());
    }
    let stage = dir.join("tmdb.dat.new");
    let result =
        fs::write(&stage, &bytes[..]).and_then(|_| fs::rename(&stage, dir.join(TMDB_FILE)));
    if result.is_err() {
        let _ = fs::remove_file(&stage);
    }
    result
}
pub fn read_tmdb(vm: &JavaVM, dir: &Path) -> io::Result<Zeroizing<String>> {
    let envelope: [u8; WRAPPED] = fs::read(dir.join(TMDB_FILE))?
        .try_into()
        .map_err(|_| invalid())?;
    let bytes = transform(vm, &envelope[12..], Some(&envelope[..12]), TMDB_ALIAS)?;
    let value = std::str::from_utf8(&bytes).map_err(|_| invalid())?;
    if !dock_core::online::valid_tmdb(value) {
        return Err(invalid());
    }
    Ok(Zeroizing::new(value.to_owned()))
}
