#include <CoreFoundation/CoreFoundation.h>
#include <Security/Security.h>
#include <jni.h>
#include <stdio.h>

static CFMutableDictionaryRef identityQuery(void) {
    CFMutableDictionaryRef query = CFDictionaryCreateMutable(NULL, 0,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CFDictionarySetValue(query, kSecClass, kSecClassGenericPassword);
    CFDictionarySetValue(query, kSecAttrService, CFSTR("fr.estrasse.flux.android.release"));
    CFDictionarySetValue(query, kSecAttrAccount, CFSTR("FLUX Android APK"));
    return query;
}

static void keychainError(JNIEnv *env, OSStatus status) {
    char message[100];
    snprintf(message, sizeof(message), "Keychain access failed (OSStatus %d)", (int)status);
    (*env)->ThrowNew(env, (*env)->FindClass(env, "java/security/KeyStoreException"), message);
}

JNIEXPORT jbyteArray JNICALL Java_FluxSigner_readIdentity(JNIEnv *env, jclass cls) {
    CFMutableDictionaryRef query = identityQuery();
    CFDictionarySetValue(query, kSecReturnData, kCFBooleanTrue);
    CFDataRef data = NULL;
    OSStatus status = SecItemCopyMatching(query, (CFTypeRef *)&data);
    CFRelease(query);
    if (status == errSecItemNotFound) return NULL;
    if (status != errSecSuccess) {
        keychainError(env, status);
        return NULL;
    }
    jsize length = (jsize)CFDataGetLength(data);
    jbyteArray result = (*env)->NewByteArray(env, length);
    if (result) (*env)->SetByteArrayRegion(env, result, 0, length, (const jbyte *)CFDataGetBytePtr(data));
    CFRelease(data);
    return result;
}

JNIEXPORT void JNICALL Java_FluxSigner_addIdentity(JNIEnv *env, jclass cls, jbyteArray bytes) {
    CFMutableDictionaryRef query = identityQuery();
    jbyte *raw = (*env)->GetByteArrayElements(env, bytes, NULL);
    if (!raw) {
        CFRelease(query);
        return;
    }
    CFDataRef data = CFDataCreateWithBytesNoCopy(NULL, (UInt8 *)raw,
        (*env)->GetArrayLength(env, bytes), kCFAllocatorNull);
    CFDictionarySetValue(query, kSecValueData, data);
    CFDictionarySetValue(query, kSecAttrLabel, CFSTR("FLUX IPTV – Signature Android"));
    OSStatus status = SecItemAdd(query, NULL);
    CFRelease(query);
    CFRelease(data);
    (*env)->ReleaseByteArrayElements(env, bytes, raw, JNI_ABORT);
    if (status != errSecSuccess) keychainError(env, status);
}
