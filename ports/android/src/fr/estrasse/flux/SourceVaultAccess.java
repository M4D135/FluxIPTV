package fr.estrasse.flux;

import android.app.Activity;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.webkit.JsPromptResult;
import java.io.File;
import java.io.IOException;
import java.security.KeyStore;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import org.json.JSONObject;

/**
 * The vault of the application: the memorized source, in a private file under a key of the
 * secure storage of the device. Only the local main document can dispatch these commands; the
 * caller checks both document URLs, as for the other commands of the page. The source carries
 * the identifiers of the account: it is answered to the page and to it only, and never written
 * down by the application.
 */
final class SourceVaultAccess {
    static final String COMMAND = "flux-android-vault-v1";
    private static final String KEY_ALIAS = "flux-source-vault", KEYSTORE = "AndroidKeyStore";
    private static final int PAYLOAD_CAP = SourceVault.CAP + 4096;
    private final SourceVault vault;

    SourceVaultAccess(Activity activity) {
        vault = new SourceVault(new File(activity.getDir("vault", Activity.MODE_PRIVATE), "source.json"), key());
    }

    private static SecretKey key() {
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
                reply(result, null);
                return;
            }
            result.confirm("{\"ok\":false}");
        } catch (IOException | org.json.JSONException | IllegalArgumentException e) {
            // Nothing of the payload is told back: it carries the identifiers of the account.
            result.confirm("{\"ok\":false}");
        }
    }
}
