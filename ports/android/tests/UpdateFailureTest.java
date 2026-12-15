package fr.estrasse.flux;

import java.io.IOException;
import java.net.SocketTimeoutException;
import java.net.UnknownHostException;

/** Run 'java -ea' after compiling this class with UpdateFailure. Nothing is fetched or installed. */
public final class UpdateFailureTest {
    public static void main(String[] arguments) {
        // What Android answers, by its status (PackageInstaller.STATUS_FAILURE_*).
        assert UpdateFailure.ofInstaller(6, null).equals(UpdateFailure.STORAGE);
        assert UpdateFailure.ofInstaller(5, "INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package fr.estrasse.flux signatures do not match previously installed version; ignoring!").equals(UpdateFailure.CONFLICT);
        assert UpdateFailure.ofInstaller(7, "INSTALL_FAILED_NO_MATCHING_ABIS").equals(UpdateFailure.INCOMPATIBLE);
        assert UpdateFailure.ofInstaller(2, null).equals(UpdateFailure.BLOCKED);
        assert UpdateFailure.ofInstaller(3, "INSTALL_FAILED_ABORTED: User rejected permissions").equals(UpdateFailure.ABORTED);
        assert UpdateFailure.ofInstaller(4, "INSTALL_FAILED_INVALID_APK").equals(UpdateFailure.INVALID);
        // A status that says little: the message is read.
        assert UpdateFailure.ofInstaller(1, "INSTALL_FAILED_INSUFFICIENT_STORAGE").equals(UpdateFailure.STORAGE);
        assert UpdateFailure.ofInstaller(1, "Failed to allocate 77253523 because only 41234432 allocatable: not enough space").equals(UpdateFailure.STORAGE);
        assert UpdateFailure.ofInstaller(1, "INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match").equals(UpdateFailure.CONFLICT);
        assert UpdateFailure.ofInstaller(1, "INSTALL_FAILED_VERSION_DOWNGRADE").equals(UpdateFailure.CONFLICT);
        assert UpdateFailure.ofInstaller(1, "INSTALL_FAILED_NO_MATCHING_ABIS: Failed to extract native libraries, res=-113").equals(UpdateFailure.INCOMPATIBLE);
        assert UpdateFailure.ofInstaller(1, "INSTALL_FAILED_USER_RESTRICTED").equals(UpdateFailure.BLOCKED);
        assert UpdateFailure.ofInstaller(1, "INSTALL_PARSE_FAILED_NOT_APK").equals(UpdateFailure.INVALID);
        assert UpdateFailure.ofInstaller(1, null).equals(UpdateFailure.UNKNOWN);
        assert UpdateFailure.ofInstaller(1, "something new").equals(UpdateFailure.UNKNOWN);
        assert UpdateFailure.ofInstaller(8, "timeout").equals(UpdateFailure.UNKNOWN);

        // What stops the application itself. Until the package is whole, a silent failure is the connection.
        assert UpdateFailure.of(new UpdateFailure(UpdateFailure.PROOF, "not the published package"), false).equals(UpdateFailure.PROOF);
        assert UpdateFailure.of(new UnknownHostException("flux.estrasse.fr"), false).equals(UpdateFailure.NETWORK);
        assert UpdateFailure.of(new SocketTimeoutException("timeout"), false).equals(UpdateFailure.NETWORK);
        assert UpdateFailure.of(new IOException("unexpected end of stream"), false).equals(UpdateFailure.NETWORK);
        assert UpdateFailure.of(new IOException("write failed: ENOSPC (No space left on device)"), false).equals(UpdateFailure.STORAGE);
        assert UpdateFailure.of(new IOException("write failed: ENOSPC (No space left on device)"), true).equals(UpdateFailure.STORAGE);
        assert UpdateFailure.of(new IOException("session closed"), true).equals(UpdateFailure.UNKNOWN);
        assert UpdateFailure.of(new SecurityException("not allowed"), false).equals(UpdateFailure.UNKNOWN);
        assert UpdateFailure.of(new IOException((String) null), false).equals(UpdateFailure.NETWORK);

        // The room: the package and the copy of the installer, with a margin; nothing asked of an unknown size.
        long package77 = 77L * 1024 * 1024;
        assert UpdateFailure.room(package77) == 2 * package77 + 32L * 1024 * 1024;
        assert UpdateFailure.room(0) == 0 && UpdateFailure.room(-1) == 0;
        assert UpdateFailure.room(package77, 12345) == UpdateFailure.room(package77) - 12345;
        assert UpdateFailure.room(0, 12345) == 0;
        assert UpdateFailure.noRoom("INSTALL_FAILED_INSUFFICIENT_STORAGE") && UpdateFailure.noRoom("No space left on device");
        assert !UpdateFailure.noRoom(null) && !UpdateFailure.noRoom("INSTALL_FAILED_INVALID_APK");

        // The detail is one short line of plain characters.
        assert UpdateFailure.detail(null).equals("");
        assert UpdateFailure.detail("  INSTALL_FAILED\n\tUPDATE   INCOMPATIBLE \u0000 ").equals("INSTALL_FAILED UPDATE INCOMPATIBLE");
        StringBuilder longMessage = new StringBuilder();
        for (int index = 0; index < 60; index++) longMessage.append("mot ");
        String shortened = UpdateFailure.detail(longMessage.toString());
        assert shortened.length() <= UpdateFailure.LONGEST_DETAIL && shortened.startsWith("mot mot");
        assert UpdateFailure.detail("HTTP 404").equals("HTTP 404");
        System.out.println("UpdateFailureTest: ok");
    }
}
