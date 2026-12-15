package fr.estrasse.flux;

import java.io.IOException;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.SecureRandom;
import java.util.Arrays;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;

/** Run 'java -ea' after compiling this class with VaultWrap. The seal opens under its key only. */
public final class VaultWrapTest {
    public static void main(String[] args) throws Exception {
        KeyPairGenerator pairs = KeyPairGenerator.getInstance("RSA");
        pairs.initialize(2048, new SecureRandom());
        KeyPair pair = pairs.generateKeyPair();
        KeyGenerator generator = KeyGenerator.getInstance("AES");
        generator.init(256, new SecureRandom());
        SecretKey key = generator.generateKey();
        byte[] sealed = VaultWrap.seal(key, pair.getPublic());
        SecretKey opened = VaultWrap.open(sealed, pair.getPrivate());
        assert Arrays.equals(key.getEncoded(), opened.getEncoded());
        // A seal opened under another key, or touched, is refused: nothing of the key comes back.
        KeyPair other = pairs.generateKeyPair();
        assert refuses(sealed, other.getPrivate());
        byte[] touched = sealed.clone();
        touched[touched.length / 2] ^= 1;
        assert refuses(touched, pair.getPrivate());
        assert refuses(Arrays.copyOfRange(sealed, 1, sealed.length), pair.getPrivate());
        // A valid RSA envelope may still carry an unusable vault key.
        byte[] malformed = VaultWrap.seal(new javax.crypto.spec.SecretKeySpec(new byte[17], "AES"), pair.getPublic());
        assert refuses(malformed, pair.getPrivate());
        System.out.println("VaultWrapTest: OK");
    }

    private static boolean refuses(byte[] sealed, java.security.PrivateKey open) {
        try {
            VaultWrap.open(sealed, open);
            return false;
        } catch (IOException expected) {
            return true;
        }
    }
}
