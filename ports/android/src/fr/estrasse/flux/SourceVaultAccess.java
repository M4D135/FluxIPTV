package fr.estrasse.flux;

import android.app.Activity;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Log;
import android.webkit.JsPromptResult;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.security.GeneralSecurityException;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.SecureRandom;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONObject;

/**
 * The vault of the application: the memorized source, in a private file under a key of the
 * secure storage of the device. Only the local main document can dispatch these commands; the
 * caller checks both document URLs, as for the other commands of the page. The source carries
 * the identifiers of the account: it is answered to the page and to it only, and never written
 * down by the application.
 *
 * The AES key of the vault is the one of the secure storage while the build allows its direct
 * use: some builds of Android 15 refuse the nonce of its GCM operation (the emulator of David,
 * 5/12, « CALLER_NONCE_PROHIBITED »). There the vault keeps an AES key of its own, sealed under
 * the RSA key of the secure storage, which opens under the device only. The choice follows the
 * seal the private directory holds, so a vault once sealed stays sealed. What a command does is
 * told to the log, never what it carries.
 */
final class SourceVaultAccess {
    static final String COMMAND = "flux-android-vault-v1";
    private static final String KEY_ALIAS = "flux-source-vault", WRAP_ALIAS = "flux-source-vault-wrap";
    private static final String KEYSTORE = "AndroidKeyStore";
    private static final String TAG = "FluxVault";
    private static final int PAYLOAD_CAP = SourceVault.CAP + 4096;
    private final SourceVault vault;

    SourceVaultAccess(Activity activity) {
        File directory = activity.getDir("vault", Activity.MODE_PRIVATE);
        vault = resolve(directory);
    }

    /** The vault of the application, with the key the device allows it. */
    private static SourceVault resolve(File directory) {
        File file = new File(directory, "source.json");
        File seal = new File(directory, "wrap.bin");
        if (seal.isFile()) {
            try {
                return new SourceVault(file, VaultWrap.open(Files.readAllBytes(seal.toPath()), wrapKey().getPrivate()));
            } catch (IOException e) {
                Log.w(TAG, "the sealed vault key cannot be opened", e);
            }
        }
        SecretKey direct = directKey();
        if (direct != null) return new SourceVault(file, direct);
        try {
            KeyGenerator generator = KeyGenerator.getInstance("AES");
            generator.init(256, new SecureRandom());
            SecretKey own = generator.generateKey();
            Files.write(seal.toPath(), VaultWrap.seal(own, wrapKey().getPublic()));
            Log.i(TAG, "the vault keeps its key sealed under the secure storage");
            return new SourceVault(file, own);
        } catch (IOException | GeneralSecurityException e) {
            Log.w(TAG, "the vault key cannot be sealed", e);
            throw new AssertionError(e);
        }
    }

    /** The AES key of the secure storage, when the build allows its direct use; null otherwise. */
    private static SecretKey directKey() {
        try {
            SecretKey key = storedKey();
            byte[] iv = new byte[12];
            new SecureRandom().nextBytes(iv);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key, new GCMParameterSpec(128, iv));
            byte[] probe = cipher.doFinal(new byte[] {1});
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, iv));
            cipher.doFinal(probe);
            return key;
        } catch (GeneralSecurityException e) {
            Log.w(TAG, "the secure storage refuses the direct vault key", e);
            return null;
        }
    }

    private static SecretKey storedKey() {
        try {
            KeyStore store = KeyStore.getInstance(KEYSTORE);
            store.load(null);
            KeyStore.Entry entry = store.getEntry(KEY_ALIAS, null);
            if (entry instanceof KeyStore.SecretKeyEntry) return ((KeyStore.SecretKeyEntry) entry).getSecretKey();
            KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE);
            generator.init(new KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
            return generator.generateKey();
        } catch (Exception e) {
            throw new AssertionError(e);
        }
    }

    private static KeyPair wrapKey() {
        try {
            KeyStore store = KeyStore.getInstance(KEYSTORE);
            store.load(null);
            PrivateKey open = (PrivateKey) store.getKey(WRAP_ALIAS, null);
            if (open != null) return new KeyPair(store.getCertificate(WRAP_ALIAS).getPublicKey(), open);
            KeyPairGenerator generator = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA, KEYSTORE);
            generator.initialize(new KeyGenParameterSpec.Builder(WRAP_ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_RSA_PKCS1)
                .setKeySize(2048)
                .build());
            return generator.generateKeyPair();
        } catch (Exception e) {
            throw new AssertionError(e);
        }
    }

    private static void reply(JsPromptResult result, JSONObject source) {
        // The source, when there is one, is answered to the page that asked: it is its own.
        result.confirm(source == null ? "{\"ok\":true}" : "{\"ok\":true,\"source\":" + source + "}");
    }

    void command(String payload, JsPromptResult result) {
        try {
            if (payload == null || payload.length() > PAYLOAD_CAP) { result.confirm("{\"ok\":false}"); return; }
            JSONObject command = new JSONObject(payload);
            String action = command.getString("action");
            if ("save".equals(action)) {
                if (!command.has("source") || command.isNull("source")) { result.confirm("{\"ok\":false}"); return; }
                vault.save(command.getJSONObject("source").toString());
                Log.i(TAG, "the vault keeps the memorized source");
                reply(result, null);
                return;
            }
            if ("read".equals(action)) {
                String source = vault.read();
                reply(result, source == null ? null : new JSONObject(source));
                return;
            }
            if ("clear".equals(action)) {
                vault.clear();
                Log.i(TAG, "the vault forgets the memorized source");
                reply(result, null);
                return;
            }
            result.confirm("{\"ok\":false}");
        } catch (IOException | org.json.JSONException | IllegalArgumentException e) {
            // Nothing of the payload is told back: it carries the identifiers of the account.
            Log.w(TAG, "the vault command failed", e);
            result.confirm("{\"ok\":false}");
        }
    }
}