package fr.estrasse.flux;

import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import javax.crypto.Cipher;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The memorized source of the application, in a private file of its own, under a key that does
 * not leave the device: when the data of the page is evicted at once, the source comes back from
 * there (« android il m'a oublié la liste !!!!! », David, 5/12). The file holds ciphertext only,
 * and nothing of an identifier is ever written down. The whole class is plain Java so that the
 * tests of the repository run it on a JVM, with a key of its own.
 */
final class SourceVault {
    /** A source is a few lines of JSON: the file stays small, whatever the list of the account. */
    static final int CAP = 16 * 1024;
    private static final int VERSION = 1, IV_LENGTH = 12, TAG_LENGTH = 128;
    private final File file;
    private final SecretKey key;

    SourceVault(File file, SecretKey key) {
        this.file = file;
        this.key = key;
    }

    void save(String source) throws IOException {
        byte[] data = source.getBytes(StandardCharsets.UTF_8);
        if (data.length > CAP) throw new IOException("The source of the vault is too large.");
        byte[] iv;
        byte[] ciphertext;
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            // AndroidKeyStore normally requires the provider to generate the nonce.
            cipher.init(Cipher.ENCRYPT_MODE, key);
            iv = cipher.getIV();
            if (iv == null || iv.length != IV_LENGTH) throw new IOException("Invalid vault nonce.");
            ciphertext = cipher.doFinal(data);
        } catch (java.security.GeneralSecurityException e) {
            throw new IOException("The vault of the application cannot be written.");
        }
        // The file is written whole beside the kept one, then moved over it: an interrupted write
        // leaves the source of the last save, never a half-written file.
        File temp = new File(file.getParentFile(), file.getName() + ".new");
        try {
            OutputStream out = new BufferedOutputStream(new FileOutputStream(temp));
            try {
                out.write(VERSION);
                out.write(iv);
                out.write(ciphertext);
            } finally { out.close(); }
            move(temp, file);
        } catch (IOException e) {
            temp.delete();
            throw e;
        }
    }

    /** The source kept by the application, or null when there is none or the file cannot be read. */
    String read() {
        InputStream input = null;
        try {
            input = new FileInputStream(file);
            ByteArrayOutputStream whole = new ByteArrayOutputStream();
            byte[] block = new byte[4096];
            int read;
            while ((read = input.read(block)) > 0) {
                if (whole.size() + read > 1 + IV_LENGTH + CAP + TAG_LENGTH / 8) return null;
                whole.write(block, 0, read);
            }
            byte[] stored = whole.toByteArray();
            if (stored.length < 1 + IV_LENGTH + TAG_LENGTH / 8) return null;
            if (stored[0] != VERSION) return null;
            byte[] iv = new byte[IV_LENGTH];
            System.arraycopy(stored, 1, iv, 0, IV_LENGTH);
            byte[] ciphertext = new byte[stored.length - 1 - IV_LENGTH];
            System.arraycopy(stored, 1 + IV_LENGTH, ciphertext, 0, ciphertext.length);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_LENGTH, iv));
            return new String(cipher.doFinal(ciphertext), StandardCharsets.UTF_8);
        } catch (IOException | java.security.GeneralSecurityException e) {
            // A tampered file or a key that no longer opens it leaves the vault empty, never an
            // error told to the page with what it carries.
            return null;
        } finally {
            if (input != null) try { input.close(); } catch (IOException ignored) {}
        }
    }

    /** Empties the vault: « Déconnecter la source » empties both the page and the application. */
    boolean clear() {
        return clear(file);
    }

    static boolean clear(File file) {
        File temp = new File(file.getParentFile(), file.getName() + ".new");
        boolean cleared = file.delete() || !file.exists();
        return (temp.delete() || !temp.exists()) && cleared;
    }

    private static void move(File from, File to) throws IOException {
        if (from.renameTo(to)) return;
        throw new IOException("The vault of the application cannot be written.");
    }
}
