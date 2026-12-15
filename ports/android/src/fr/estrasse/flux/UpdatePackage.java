package fr.estrasse.flux;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.MalformedURLException;
import java.net.URL;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The package of an update: where it is, what proves it, and the copy that
 * checks the proof. No Android class here: the JVM tests of
 * ports/android/tests run it as it is.
 *
 * "quand on fait update, ça peut pas update direct sans m'envoyer sur le site
 * pour dl ? direct update et restart autonome" (David, 2/12). The page names
 * a release, never an address: the package of a release has one place, on
 * one host, next to the SHA-256 that the publication writes for it, and
 * nothing is handed to the installer of Android unless every byte is the one
 * that the SHA-256 names.
 */
final class UpdatePackage {
    /** The one host a package may come from. Change it here to host the packages elsewhere. */
    static final String HOST = "flux.estrasse.fr";
    static final String NAME = "FLUX-Android.apk";
    /** Twice the size of the application with its decoder: a package that is larger is refused. */
    static final long LARGEST = 160L * 1024 * 1024;
    /** A proof is one line: a SHA-256, two spaces and the name of the package. */
    static final int LONGEST_PROOF = 512;

    final String version;
    final int build;

    private UpdatePackage(String version, int build) {
        this.version = version;
        this.build = build;
    }

    /** The package of a release, or null when the release is not named as the manifest names one. */
    static UpdatePackage announced(String version, long build) {
        if (version == null || !version.matches("\\d{1,9}(\\.\\d{1,9}){0,2}")) return null;
        if (build <= 0 || build > Integer.MAX_VALUE) return null;
        return new UpdatePackage(version, (int) build);
    }

    URL address() throws MalformedURLException {
        return new URL("https", HOST, "/telechargements/" + version + "/" + NAME);
    }

    boolean matches(String archiveVersion, long archiveBuild, long installedBuild) {
        return version.equals(archiveVersion) && archiveBuild == build && archiveBuild > installedBuild;
    }

    /** The file that the publication writes next to the package: `sha256sum` wrote it. */
    URL proof() throws MalformedURLException {
        return new URL("https", HOST, "/telechargements/" + version + "/" + NAME + ".sha256");
    }

    /** The SHA-256 that a proof gives for the package, or null when it is not the proof of this package. */
    static String digest(String proof) {
        if (proof == null || proof.length() > LONGEST_PROOF) return null;
        String[] lines = proof.trim().split("\\r?\\n");
        if (lines.length != 1) return null;
        String[] parts = lines[0].split(" [ *]", 2);
        if (parts.length != 2 || !NAME.equals(parts[1])) return null;
        String digest = parts[0].toLowerCase(Locale.ROOT);
        return digest.matches("[0-9a-f]{64}") ? digest : null;
    }

    /** Reports how far the copy is; a listener may be null. */
    interface Progress { void received(long bytes); }

    // A resumed response must start exactly where the file stopped.
    private static final Pattern RANGE = Pattern.compile("bytes (\\d+)-(\\d+)/(\\d+)", Pattern.CASE_INSENSITIVE);
    static long resumedSize(String range, long held, long length) {
        if (range == null) return -1;
        Matcher match = RANGE.matcher(range.trim());
        if (!match.matches()) return -1;
        try {
            long first = Long.parseLong(match.group(1)), end = Long.parseLong(match.group(2));
            long total = Long.parseLong(match.group(3));
            if (first != held || end < first || end >= total || total > LARGEST ||
                (length >= 0 && length != end - first + 1)) return -1;
            return total;
        } catch (NumberFormatException invalid) { return -1; }
    }

    /**
     * Copies the package from `source` to `target` and tells whether it is the
     * one that `sha256` names. A source that sends more than the largest
     * package is abandoned at once.
     */
    static boolean copy(InputStream source, OutputStream target, String sha256, Progress progress) throws IOException {
        return copy(new ByteArrayInputStream(new byte[0]), source, target, sha256, progress);
    }

    /**
     * The download picks up again where a former one stopped (audit of 0.9.61,
     * finding 1): `held` is what the file on the device already holds — its
     * bytes are hashed with what follows, never written again, `target` being
     * the same file opened to append. The proof covers the whole, so a partial
     * file that is not the beginning of the package fails here, and the caller
     * starts over.
     */
    static boolean copy(InputStream held, InputStream source, OutputStream target, String sha256, Progress progress) throws IOException {
        return copy(held, source, target, sha256, progress, 0);
    }

    static boolean copy(InputStream held, InputStream source, OutputStream target, String sha256, Progress progress, long expected) throws IOException {
        MessageDigest digest;
        try { digest = MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException impossible) { throw new IOException(impossible); }
        byte[] buffer = new byte[64 * 1024];
        long total = 0;
        for (int read; (read = held.read(buffer)) != -1;) {
            total += read;
            if (total > LARGEST) return false;
            digest.update(buffer, 0, read);
        }
        if (progress != null && total > 0) progress.received(total);
        for (int read; (read = source.read(buffer)) != -1;) {
            total += read;
            if (total > LARGEST || (expected > 0 && total > expected)) return false;
            digest.update(buffer, 0, read);
            target.write(buffer, 0, read);
            if (progress != null) progress.received(total);
        }
        target.flush();
        if (total < expected) throw new java.io.EOFException("Incomplete package");
        if (total == 0) return false;
        StringBuilder hex = new StringBuilder(64);
        for (byte value : digest.digest()) hex.append(String.format(Locale.ROOT, "%02x", value));
        return hex.toString().equals(sha256);
    }
}
