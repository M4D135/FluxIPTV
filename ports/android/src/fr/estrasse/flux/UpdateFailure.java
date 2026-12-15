package fr.estrasse.flux;

import java.io.IOException;
import java.util.Locale;

/**
 * Why an update did not install: one word that the page turns into a
 * sentence, and what the site or Android said. "maj sur android probleme"
 * (David, 9/12): Android answered « Application non installée », and nothing
 * on the screen told why. No Android class here: the JVM tests of
 * ports/android/tests run it as it is.
 */
final class UpdateFailure extends IOException {
    /** The site did not give the package, or the connection broke. */
    static final String NETWORK = "network";
    /** The bytes received are not the published ones. */
    static final String PROOF = "proof";
    /** The package is not the announced build of this application. */
    static final String PACKAGE = "package";
    /** No room on the device. */
    static final String STORAGE = "storage";
    /** Android will not replace the installed application with this package: another signature, an older build. */
    static final String CONFLICT = "conflict";
    /** The package does not suit the device. */
    static final String INCOMPATIBLE = "incompatible";
    /** The device forbids the installation. */
    static final String BLOCKED = "blocked";
    /** The installation was given up, by the owner or by Android. */
    static final String ABORTED = "aborted";
    static final String INVALID = "invalid";
    static final String UNKNOWN = "unknown";

    /** The longest detail handed to the page. */
    static final int LONGEST_DETAIL = 160;

    final String reason;

    UpdateFailure(String reason, String detail) {
        super(detail);
        this.reason = reason;
    }

    /**
     * The room an update needs while it installs: the package that was
     * fetched and the copy that the installer of Android keeps of it, with a
     * margin. Android wants more for itself; its own refusal says so then.
     */
    static long room(long packageBytes) {
        return packageBytes <= 0 ? 0 : 2 * packageBytes + 32L * 1024 * 1024;
    }

    static long room(long packageBytes, long saved) {
        return packageBytes <= 0 ? 0 : room(packageBytes) - Math.min(packageBytes, Math.max(0, saved));
    }

    /** Whether a message says that the device is full. */
    static boolean noRoom(String message) {
        if (message == null) return false;
        String said = message.toUpperCase(Locale.ROOT);
        return said.contains("ENOSPC") || said.contains("NO SPACE LEFT") || said.contains("INSUFFICIENT_STORAGE")
            || said.contains("NOT ENOUGH SPACE");
    }

    /**
     * The reason of what stopped the application before Android was asked.
     * `fetched` tells that the whole package had arrived: until then, what
     * breaks without saying why is the connection.
     */
    static String of(Throwable failed, boolean fetched) {
        if (failed instanceof UpdateFailure) return ((UpdateFailure) failed).reason;
        if (noRoom(failed.getMessage())) return STORAGE;
        return !fetched && failed instanceof IOException ? NETWORK : UNKNOWN;
    }

    /**
     * The reason of a refusal of the installer of Android, from its status
     * (the values of PackageInstaller.STATUS_FAILURE_*, repeated here for the
     * JVM tests) and, when the status says little, from its message.
     */
    static String ofInstaller(int status, String message) {
        switch (status) {
            case 2: return BLOCKED;
            case 3: return ABORTED;
            case 4: return INVALID;
            case 5: return CONFLICT;
            case 6: return STORAGE;
            case 7: return INCOMPATIBLE;
            default: break;
        }
        if (noRoom(message)) return STORAGE;
        String said = message == null ? "" : message.toUpperCase(Locale.ROOT);
        if (said.contains("UPDATE_INCOMPATIBLE") || said.contains("SIGNATURES DO NOT MATCH")
            || said.contains("VERSION_DOWNGRADE") || said.contains("SHARED_USER_INCOMPATIBLE")) return CONFLICT;
        if (said.contains("NO_MATCHING_ABIS") || said.contains("OLDER_SDK") || said.contains("MISSING_FEATURE")) return INCOMPATIBLE;
        if (said.contains("USER_RESTRICTED") || said.contains("VERIFICATION_FAILURE")) return BLOCKED;
        if (said.contains("ABORTED") || said.contains("USER REJECTED")) return ABORTED;
        if (said.contains("INVALID_APK") || said.contains("PARSE_FAILED")) return INVALID;
        return UNKNOWN;
    }

    /** What was said, on one short line of plain characters: it is shown as it is. */
    static String detail(String message) {
        if (message == null) return "";
        StringBuilder line = new StringBuilder();
        boolean space = false;
        for (int index = 0; index < message.length() && line.length() < LONGEST_DETAIL; index++) {
            char letter = message.charAt(index);
            if (letter <= ' ' || letter == 0x7f || Character.isISOControl(letter)) { space = line.length() > 0; continue; }
            if (space) { line.append(' '); space = false; }
            if (line.length() < LONGEST_DETAIL) line.append(letter);
        }
        return line.toString();
    }
}
