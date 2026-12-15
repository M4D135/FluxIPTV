package fr.estrasse.flux;

import java.io.IOException;
import java.security.GeneralSecurityException;
import java.security.PrivateKey;
import java.security.PublicKey;
import javax.crypto.Cipher;
import javax.crypto.SecretKey;
import javax.crypto.spec.SecretKeySpec;

/**
 * The AES key of the vault, sealed under the RSA key of the secure storage of the device. Some
 * builds of Android 15 refuse the direct use of an AES key of the secure storage: the nonce of
 * its GCM operation is prohibited (the emulator of David, 5/12, « CALLER_NONCE_PROHIBITED »).
 * The vault then keeps an AES key of its own, sealed here, and the seal opens under the device
 * only. Plain Java so that the tests of the repository run it on a JVM.
 */
final class VaultWrap {
    static final int SEAL_BYTES = 2048 / 8;
    static final String TRANSFORMATION = "RSA/ECB/PKCS1Padding";

    private VaultWrap() {}

    /** The AES key sealed under the public key of the device. */
    static byte[] seal(SecretKey key, PublicKey seal) throws IOException {
        try {
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            cipher.init(Cipher.ENCRYPT_MODE, seal);
            return cipher.doFinal(key.getEncoded());
        } catch (GeneralSecurityException e) {
            throw new IOException("The vault key cannot be sealed.", e);
        }
    }

    /** The AES key given back by the secure storage, from what it sealed. */
    static SecretKey open(byte[] sealed, PrivateKey open) throws IOException {
        if (sealed.length != SEAL_BYTES) throw new IOException("Invalid vault seal size.");
        try {
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            cipher.init(Cipher.DECRYPT_MODE, open);
            byte[] key = cipher.doFinal(sealed);
            if (key.length != 32) throw new IOException("Invalid vault key size.");
            return new SecretKeySpec(key, "AES");
        } catch (GeneralSecurityException e) {
            throw new IOException("The vault key cannot be opened.", e);
        }
    }
}
