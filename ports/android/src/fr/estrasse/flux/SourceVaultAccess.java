package fr.estrasse.flux;

import android.app.Activity;
import android.os.Handler;
import android.os.Looper;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Log;
import android.webkit.JsPromptResult;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.GeneralSecurityException;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.SecureRandom;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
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
    private static final String OK = "{\"ok\":true}", FAILED = "{\"ok\":false}";
    // Keep writes ordered across activity recreation, without keeping an idle thread.
    private static final ThreadPoolExecutor IO = new ThreadPoolExecutor(0, 1, 15, TimeUnit.SECONDS,
        new LinkedBlockingQueue<>(), task -> new Thread(task, "flux-vault"));
    private final Handler main = new Handler(Looper.getMainLooper());
    private long document;
    private final File file, seal;
    private SourceVault reader, writer;

    SourceVaultAccess(Activity activity) {
        File directory = activity.getDir("vault", Activity.MODE_PRIVATE);
        file = new File(directory, "source.json");
        seal = new File(directory, "wrap.bin");
    }

    // Reading must never create a key or replace a seal, even while the keystore is unavailable.
    private SourceVault resolve(boolean writing) throws IOException, GeneralSecurityException {
        if (seal.exists()) {
            try {
                if (seal.length() != VaultWrap.SEAL_BYTES) throw new IOException("Invalid vault seal size.");
                return new SourceVault(file, VaultWrap.open(Files.readAllBytes(seal.toPath()), wrapKey(false).getPrivate()));
            } catch (IOException unreadable) {
                if (!writing) throw unreadable;
            }
        } else {
            if (!writing) return new SourceVault(file, storedKey(false));
            SecretKey direct = directKey();
            if (direct != null) return new SourceVault(file, direct);
        }
        KeyGenerator generator = KeyGenerator.getInstance("AES");
        generator.init(256, new SecureRandom());
        SecretKey own = generator.generateKey();
        byte[] wrapped = VaultWrap.seal(own, wrapKey(true).getPublic());
        File temp = new File(seal.getParentFile(), "wrap.bin.new");
        try {
            Files.write(temp.toPath(), wrapped);
            Files.move(temp.toPath(), seal.toPath(), StandardCopyOption.ATOMIC_MOVE);
        } finally { temp.delete(); }
        return new SourceVault(file, own);
    }

    /** The AES key of the secure storage, when the build allows its direct use; null otherwise. */
    private static SecretKey directKey() {
        try {
            SecretKey key = storedKey(true);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key);
            byte[] iv = cipher.getIV();
            if (iv == null || iv.length != 12) return null;
            byte[] probe = cipher.doFinal(new byte[] {1});
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, iv));
            cipher.doFinal(probe);
            return key;
        } catch (GeneralSecurityException | IOException | java.security.ProviderException e) {
            Log.w(TAG, "the secure storage refuses the direct vault key");
            return null;
        }
    }

    private static SecretKey storedKey(boolean create) throws IOException, GeneralSecurityException {
        KeyStore store = KeyStore.getInstance(KEYSTORE);
        store.load(null);
        KeyStore.Entry entry = store.getEntry(KEY_ALIAS, null);
        if (entry instanceof KeyStore.SecretKeyEntry) return ((KeyStore.SecretKeyEntry) entry).getSecretKey();
        if (!create) throw new IOException("Missing vault key.");
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE);
        generator.init(new KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build());
        return generator.generateKey();
    }

    private static KeyPair wrapKey(boolean create) throws IOException, GeneralSecurityException {
        KeyStore store = KeyStore.getInstance(KEYSTORE);
        store.load(null);
        PrivateKey open = (PrivateKey) store.getKey(WRAP_ALIAS, null);
        if (open != null) return new KeyPair(store.getCertificate(WRAP_ALIAS).getPublicKey(), open);
        if (!create) throw new IOException("Missing wrapping key.");
        KeyPairGenerator generator = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA, KEYSTORE);
        generator.initialize(new KeyGenParameterSpec.Builder(WRAP_ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_RSA_PKCS1)
            .setKeySize(2048)
            .build());
        return generator.generateKeyPair();
    }

    void detach() { document++; }

    void command(String payload, JsPromptResult result) {
        if (payload == null || payload.length() > PAYLOAD_CAP) { result.confirm(FAILED); return; }
        final long caller = document;
        IO.execute(() -> {
            String answer = execute(payload);
            main.post(() -> {
                if (caller == document) result.confirm(answer);
            });
        });
    }

    private String execute(String payload) {
        try {
            JSONObject command = new JSONObject(payload);
            String action = command.getString("action");
            if ("save".equals(action)) {
                if (!command.has("source") || command.isNull("source")) return FAILED;
                String config = command.getJSONObject("source").toString();
                if (config.getBytes(java.nio.charset.StandardCharsets.UTF_8).length > SourceVault.CAP)
                    throw new IOException("Oversized source.");
                if (writer == null) writer = resolve(true);
                writer.save(config);
                reader = writer;
                Log.i(TAG, "the vault keeps the memorized source");
                return OK;
            }
            if ("read".equals(action)) {
                if (!file.exists()) return OK;
                // Reuse the key, never the plaintext. Decryption alone does not prove
                // that the device still allows encryption with its direct key.
                String source = null;
                try {
                    if (reader == null) reader = resolve(false);
                    source = reader.read();
                } catch (IOException | GeneralSecurityException | java.security.ProviderException unavailable) {
                    // The new seal itself may be unreadable after an interrupted migration.
                    if (!seal.exists()) throw unavailable;
                }
                if (source == null) {
                    reader = writer = null;
                    // A migration can stop after writing the seal but before replacing
                    // the ciphertext. Try the original key without creating a new one.
                    if (seal.exists()) source = new SourceVault(file, storedKey(false)).read();
                }
                return source == null ? OK : "{\"ok\":true,\"source\":" + new JSONObject(source) + "}";
            }
            if ("clear".equals(action)) {
                reader = writer = null;
                if (!SourceVault.clear(file)) return FAILED;
                Log.i(TAG, "the vault forgets the memorized source");
                return OK;
            }
            return FAILED;
        } catch (IOException | GeneralSecurityException | org.json.JSONException | RuntimeException e) {
            // Nothing of the payload is told back: it carries the identifiers of the account.
            reader = writer = null;
            Log.w(TAG, "the vault command failed");
            return FAILED;
        }
    }
}
