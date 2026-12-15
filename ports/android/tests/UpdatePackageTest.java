package fr.estrasse.flux;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;

/** Run 'java -ea' after compiling this class with UpdatePackage. Nothing is fetched: the packages stay in memory. */
public final class UpdatePackageTest {
    private static String sha256(byte[] bytes) throws Exception {
        StringBuilder hex = new StringBuilder();
        for (byte value : MessageDigest.getInstance("SHA-256").digest(bytes)) hex.append(String.format("%02x", value));
        return hex.toString();
    }

    /** A source that never ends, for the package that is too large. */
    private static final class Endless extends InputStream {
        @Override public int read() { return 0; }
        @Override public int read(byte[] buffer, int offset, int length) { return length; }
    }

    public static void main(String[] arguments) throws Exception {
        // A release is named as the manifest names it, and its package has one place.
        UpdatePackage update = UpdatePackage.announced("0.9.42", 84);
        assert update != null && update.build == 84;
        assert update.matches("0.9.42", 84, 83);
        assert !update.matches("0.9.41", 84, 83);
        assert !update.matches(null, 84, 83);
        assert !update.matches("0.9.42", (1L << 32) + 84, 83);
        assert !update.matches("0.9.42", 84, (1L << 32) + 83);
        assert !update.matches("0.9.42", 84, 84);
        assert update.address().toString().equals("https://flux.estrasse.fr/telechargements/0.9.42/FLUX-Android.apk");
        assert update.proof().toString().equals("https://flux.estrasse.fr/telechargements/0.9.42/FLUX-Android.apk.sha256");
        assert UpdatePackage.announced("1", 1) != null && UpdatePackage.announced("12.3", 7) != null;
        for (String version : new String[] {null, "", "0.9.42/..", "../0.9.42", "0.9.42?x", "0.9.42#x", "0.9.42@evil.invalid", "0.9.42/",
                                            "0..9", "0.9.42.1", "v0.9.42", "0.9.x", " 0.9.42", "0.9.42 ", "0.9.42\n", "1234567890", "%2e%2e"})
            assert UpdatePackage.announced(version, 84) == null : version;
        for (long build : new long[] {0, -1, 1L << 31, Long.MAX_VALUE})
            assert UpdatePackage.announced("0.9.42", build) == null : build;

        // The proof is the line that sha256sum writes for this package, and nothing else.
        byte[] apk = "the bytes of a package".getBytes(StandardCharsets.UTF_8);
        String digest = sha256(apk);
        assert digest.equals(UpdatePackage.digest(digest + "  FLUX-Android.apk\n"));
        assert digest.equals(UpdatePackage.digest(digest.toUpperCase() + " *FLUX-Android.apk\r\n"));
        for (String proof : new String[] {null, "", digest, digest + "  FLUX-macOS.zip\n", digest + " FLUX-Android.apk\n", digest.substring(1) + "  FLUX-Android.apk\n",
                                          digest + "  FLUX-Android.apk\n" + digest + "  FLUX-Android.apk\n", "<html>404</html>", "zz" + digest.substring(2) + "  FLUX-Android.apk"})
            assert UpdatePackage.digest(proof) == null : proof;
        StringBuilder page = new StringBuilder(digest + "  FLUX-Android.apk\n");
        while (page.length() <= UpdatePackage.LONGEST_PROOF) page.append(' ');
        assert UpdatePackage.digest(page.toString()) == null;

        // The copy keeps every byte and tells whether they are the published ones.
        ByteArrayOutputStream copy = new ByteArrayOutputStream();
        long[] seen = {0};
        assert UpdatePackage.copy(new ByteArrayInputStream(apk), copy, digest, bytes -> seen[0] = bytes);
        assert java.util.Arrays.equals(apk, copy.toByteArray()) && seen[0] == apk.length;
        byte[] altered = apk.clone();
        altered[3] ^= 1;
        assert !UpdatePackage.copy(new ByteArrayInputStream(altered), new ByteArrayOutputStream(), digest, null);
        assert !UpdatePackage.copy(new ByteArrayInputStream(new byte[0]), new ByteArrayOutputStream(), sha256(new byte[0]), null);
        // A package larger than the largest one is abandoned, not read to its end.
        long[] reached = {0};
        assert !UpdatePackage.copy(new Endless(), new java.io.OutputStream() {
            @Override public void write(int value) { }
            @Override public void write(byte[] buffer, int offset, int length) { }
        }, digest, bytes -> reached[0] = bytes);
        assert reached[0] <= UpdatePackage.LARGEST : reached[0];
        try {
            UpdatePackage.copy(new InputStream() { @Override public int read() throws IOException { throw new IOException("cut"); } },
                               new ByteArrayOutputStream(), digest, null);
            assert false : "a cut download is an error";
        } catch (IOException expected) { }

        // A download picks up again where a former one stopped (audit of 0.9.61, finding 1):
        // the bytes already on the device are hashed with what follows, never written again.
        byte[] first = java.util.Arrays.copyOf(apk, 9);
        assert UpdatePackage.resumedSize("bytes 9-21/22", 9, 13) == 22;
        assert UpdatePackage.resumedSize("bytes 9-18/22", 9, -1) == 22;
        for (String invalid : new String[]{null, "", "bytes 8-20/22", "bytes 9-22/22", "bytes 9-19/22",
                "bytes 9-21/999999999999999999999999", "bytes 9-21/999999999", "bytes */22"})
            assert UpdatePackage.resumedSize(invalid, 9, 13) == -1;
        ByteArrayOutputStream partial = new ByteArrayOutputStream();
        try {
            UpdatePackage.copy(new ByteArrayInputStream(first), new ByteArrayInputStream(apk, 9, 2),
                partial, digest, null, apk.length);
            assert false : "A short answer is a network failure, not a bad proof";
        } catch (java.io.EOFException expected) { assert partial.size() == 2; }
        byte[] rest = java.util.Arrays.copyOfRange(apk, 9, apk.length);
        ByteArrayOutputStream resumed = new ByteArrayOutputStream();
        long[] counted = {0};
        assert UpdatePackage.copy(new ByteArrayInputStream(first), new ByteArrayInputStream(rest), resumed, digest, bytes -> counted[0] = bytes);
        assert java.util.Arrays.equals(rest, resumed.toByteArray()) : "only what is missing is written";
        assert counted[0] == apk.length;
        // While the saved prefix is being hashed the download must not appear to go backwards.
        byte[] prefix = new byte[128 * 1024];
        long[] last = {prefix.length};
        assert UpdatePackage.copy(new ByteArrayInputStream(prefix), new ByteArrayInputStream(new byte[0]),
            new ByteArrayOutputStream(), sha256(prefix), bytes -> {
                assert bytes >= last[0] : "resume progress went backwards";
                last[0] = bytes;
            });
        // A partial file that is not the beginning of the package fails: the caller starts over.
        byte[] wrong = first.clone();
        wrong[2] ^= 1;
        assert !UpdatePackage.copy(new ByteArrayInputStream(wrong), new ByteArrayInputStream(rest), new ByteArrayOutputStream(), digest, null);
        // A file already whole is the package too, and nothing held is the copy of today.
        assert UpdatePackage.copy(new ByteArrayInputStream(apk), new ByteArrayInputStream(new byte[0]), new ByteArrayOutputStream(), digest, null);
        assert UpdatePackage.copy(new ByteArrayInputStream(new byte[0]), new ByteArrayInputStream(apk), new ByteArrayOutputStream(), digest, null);
        // What is held alone is bounded like what comes.
        long[] bounded = {0};
        assert !UpdatePackage.copy(new Endless(), new ByteArrayInputStream(apk), new ByteArrayOutputStream(), digest, bytes -> bounded[0] = bytes);
        assert bounded[0] <= UpdatePackage.LARGEST : bounded[0];
        System.out.println("PASS: the package of a release has one address and one proof, a release named otherwise has none, the proof is the line of this package alone, the copy accepts only the published bytes within the largest size, and a download picks up again where a former one stopped with the proof over the whole");
    }
}
