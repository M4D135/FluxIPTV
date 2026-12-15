package fr.estrasse.flux;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.webkit.JsPromptResult;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;

/**
 * The update of the application by itself, for the beta that is handed out
 * without a store: "quand on fait update, ça peut pas update direct sans
 * m'envoyer sur le site pour dl ? direct update et restart autonome"
 * (David, 2/12).
 *
 * The page asks for it with the release that the manifest of the site
 * announces. The package of that release is fetched from the one host of
 * `UpdatePackage`, proved byte for byte, checked to be that very build of
 * this very application, and handed to the installer of Android, which
 * itself refuses a package that was not signed with the key of the installed
 * one. Android asks its owner once to let the application install packages;
 * from Android 12, the updates that follow need no confirmation.
 */
final class UpdateAccess {
    static final String COMMAND = "flux-android-update-v1";
    static final String STATUS = "fr.estrasse.flux.UPDATE_STATUS";
    /**
     * False in an edition that a store distributes: a store updates what it
     * sells and forbids an application to replace itself. The page then keeps
     * its link, and the two permissions leave the manifest (build.sh,
     * FLUX_ANDROID_STORE=1).
     */
    static final boolean DIRECT = true;
    /** Where the application notes that it is replacing itself, so that it comes back afterwards. */
    private static final String NOTES = "flux-update";
    private static final String STARTED = "started";

    /** idle, downloading, installing, confirming or failed: read by the page while it waits. */
    private static volatile String state = "idle";
    private static volatile long received;
    private static volatile long expected;
    /** Why the last update failed (`UpdateFailure`), what was said, and the room of the device when it was the reason. */
    private static volatile String reason = "";
    private static volatile String detail = "";
    private static volatile long free = -1;
    private static volatile long needed = -1;

    private final Activity activity;
    // One download at a time for the whole application: an activity made again (little memory,
    // « Ne pas conserver les activités ») finds the one already running (audit of 0.9.61, finding 2).
    private static Thread worker;
    private static long workingBuild;

    UpdateAccess(Activity activity) { this.activity = activity; }

    static void report(String now) { state = now; }

    /** The update stopped: the page reads why, and says it ("maj sur android probleme", David, 9/12). */
    static void fail(String why, String said) {
        reason = why == null ? UpdateFailure.UNKNOWN : why;
        detail = UpdateFailure.detail(said);
        state = "failed";
    }

    /** The room left on the device, when Android itself says that it is full. */
    static void room(long left) { free = left; }

    /** Whether the application was replacing itself a moment ago; asked once, by the build that replaced it. */
    static boolean wasReplacingItself(Context context) {
        android.content.SharedPreferences notes = context.getSharedPreferences(NOTES, Context.MODE_PRIVATE);
        long started = notes.getLong(STARTED, 0);
        notes.edit().remove(STARTED).apply();
        long age = System.currentTimeMillis() - started;
        return started > 0 && age >= 0 && age < 15 * 60 * 1000L;
    }

    void command(String payload, JsPromptResult result) {
        try {
            if (!DIRECT || payload == null || payload.length() > 512) { result.confirm("{\"ok\":false}"); return; }
            JSONObject command = new JSONObject(payload);
            String action = command.getString("action");
            if ("status".equals(action)) {
                JSONObject status = new JSONObject().put("ok", true).put("state", state)
                    .put("received", received).put("size", expected);
                if ("failed".equals(state)) {
                    status.put("reason", reason).put("detail", detail);
                    if (free >= 0) status.put("free", free);
                    if (needed > 0) status.put("needed", needed);
                }
                result.confirm(status.toString());
                return;
            }
            if ("start".equals(action)) {
                UpdatePackage update = UpdatePackage.announced(command.getString("version"), command.getLong("build"));
                if (update == null || update.build <= installedBuild()) { result.confirm("{\"ok\":false}"); return; }
                // The same version asked again goes on; another one waits for the first to end, and says so.
                result.confirm(start(update) ? "{\"ok\":true}" : "{\"ok\":false,\"busy\":true}");
                return;
            }
            result.confirm("{\"ok\":false}");
        } catch (Exception invalid) { result.confirm("{\"ok\":false}"); }
    }

    @SuppressWarnings("deprecation")
    private int installedBuild() throws Exception {
        return activity.getPackageManager().getPackageInfo(activity.getPackageName(), 0).versionCode;
    }

    private boolean start(UpdatePackage update) {
        synchronized (UpdateAccess.class) {
            if (worker != null && worker.isAlive()) return update.build == workingBuild;
            workingBuild = update.build;
            launch(update);
            return true;
        }
    }

    private void launch(UpdatePackage update) {
        received = 0;
        expected = 0;
        reason = "";
        detail = "";
        free = -1;
        needed = -1;
        state = "downloading";
        worker = new Thread(() -> {
            // Not the cache: Android empties it under storage pressure or from « Vider le cache »,
            // and a download stopped there was lost with a « réseau » reason that was not true
            // (audit of 0.9.61, finding 1). One file per build, so a download picked up again can
            // never mix two packages.
            File folder = new File(activity.getFilesDir(), "update");
            File file = new File(folder, UpdatePackage.NAME + "-" + update.build);
            boolean fetched = false;
            try {
                if (!folder.isDirectory() && !folder.mkdirs()) throw new UpdateFailure(UpdateFailure.STORAGE, "no folder for the package");
                File[] old = folder.listFiles();
                if (old != null) for (File stale : old) if (!stale.getName().equals(file.getName())) stale.delete();
                String sha256 = UpdatePackage.digest(new String(read(update.proof()), StandardCharsets.US_ASCII));
                if (sha256 == null) throw new UpdateFailure(UpdateFailure.PROOF, "no proof of the package");
                fetch(update, sha256, file, folder);
                fetched = true;
                check(update, file);
                state = "installing";
                install(file);
            } catch (Exception failed) {
                String why = UpdateFailure.of(failed, fetched);
                if (UpdateFailure.STORAGE.equals(why) && free < 0) free = folder.getUsableSpace();
                String said = failed.getMessage() == null ? "" : failed.getMessage();
                fail(why, failed instanceof UpdateFailure ? said : failed.getClass().getSimpleName() + " " + said);
            } finally {
                // The installer holds its own copy: nothing is kept of a package that arrived.
                // A download that stopped short stays where it stopped (audit of 0.9.61, finding
                // 1) and the next press picks it up with a Range — unless its bytes proved not to
                // be the published ones, which are then removed.
                if (fetched || UpdateFailure.PROOF.equals(reason)) { if (!file.delete()) file.deleteOnExit(); }
            }
        }, "flux-update");
        worker.setDaemon(true);
        worker.start();
    }

    /**
     * The address itself, as it is: a redirection could name another host, and the bytes must be
     * the published ones. A download that picks up again (audit of 0.9.61, finding 1) asks for
     * what is missing with a Range, and the server may answer the whole package instead.
     */
    private static HttpsURLConnection open(URL address, long from) throws IOException {
        HttpsURLConnection connection = (HttpsURLConnection) address.openConnection();
        connection.setInstanceFollowRedirects(false);
        connection.setConnectTimeout(15_000);
        connection.setReadTimeout(30_000);
        connection.setUseCaches(false);
        connection.setRequestProperty("Accept-Encoding", "identity");
        if (from > 0) connection.setRequestProperty("Range", "bytes=" + from + "-");
        int answer = connection.getResponseCode();
        if (answer != HttpsURLConnection.HTTP_OK && !(from > 0 && answer == HttpsURLConnection.HTTP_PARTIAL)) {
            connection.disconnect();
            throw new UpdateFailure(UpdateFailure.NETWORK, "HTTP " + answer);
        }
        return connection;
    }

    private static byte[] read(URL proof) throws IOException {
        HttpsURLConnection connection = open(proof, 0);
        try (InputStream source = connection.getInputStream()) {
            ByteArrayOutputStream text = new ByteArrayOutputStream();
            byte[] buffer = new byte[256];
            for (int read; (read = source.read(buffer)) != -1;) {
                text.write(buffer, 0, read);
                if (text.size() > UpdatePackage.LONGEST_PROOF) throw new IOException("not a proof");
            }
            return text.toByteArray();
        } finally { connection.disconnect(); }
    }

    private static void fetch(UpdatePackage update, String sha256, File file, File folder) throws IOException {
        long held = Math.max(0, file.length());
        HttpsURLConnection connection;
        try {
            connection = open(update.address(), held);
        } catch (UpdateFailure refused) {
            // A file already whole says its Range has nothing left to give: it is removed and the
            // download starts over from zero (a process killed at the end of a download leaves it).
            if (held == 0 || !"HTTP 416".equals(refused.getMessage())) throw refused;
            file.delete();
            held = 0;
            connection = open(update.address(), 0);
        }
        try {
            long length = connection.getContentLengthLong();
            if (length > UpdatePackage.LARGEST) throw new UpdateFailure(UpdateFailure.PACKAGE, "too large a package");
            // The server answering the whole package to a Range: the file is truncated and nothing is resumed.
            if (connection.getResponseCode() != HttpsURLConnection.HTTP_PARTIAL) held = 0;
            received = held;
            expected = length > 0 ? held + length : 0;
            // A device that is nearly full is told so before a long download, with what it lacks:
            // Android only answers « Application non installée » at the end of it (David, 9/12).
            long size = held + Math.max(0, length);
            long left = folder.getUsableSpace(), room = UpdateFailure.room(size);
            if (left > 0 && room > 0 && left < room) {
                free = left;
                needed = room;
                throw new UpdateFailure(UpdateFailure.STORAGE, "");
            }
            try (InputStream kept = held > 0 ? new FileInputStream(file) : new ByteArrayInputStream(new byte[0]);
                 InputStream source = connection.getInputStream();
                 OutputStream target = new FileOutputStream(file, held > 0)) {
                if (!UpdatePackage.copy(kept, source, target, sha256, bytes -> received = bytes))
                    throw new UpdateFailure(UpdateFailure.PROOF, "not the published package");
            }
        } finally { connection.disconnect(); }
    }

    /** The package must be the announced build of this application; Android checks its signature when it installs it. */
    @SuppressWarnings("deprecation")
    private void check(UpdatePackage update, File file) throws Exception {
        PackageInfo archive = activity.getPackageManager().getPackageArchiveInfo(file.getPath(), 0);
        if (archive == null || !activity.getPackageName().equals(archive.packageName)
            || archive.versionCode != update.build || archive.versionCode <= installedBuild())
            throw new UpdateFailure(UpdateFailure.PACKAGE, "not the announced build of this application");
    }

    private void install(File file) throws IOException {
        PackageInstaller installer = activity.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(activity.getPackageName());
        params.setSize(file.length());
        // From Android 12, an application that its owner lets install packages
        // updates itself without a confirmation.
        if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        int id = installer.createSession(params);
        try (PackageInstaller.Session session = installer.openSession(id)) {
            try (InputStream source = new FileInputStream(file); OutputStream target = session.openWrite("flux", 0, file.length())) {
                byte[] buffer = new byte[64 * 1024];
                for (int read; (read = source.read(buffer)) != -1;) target.write(buffer, 0, read);
                session.fsync(target);
            }
            Intent status = new Intent(activity, UpdateReceiver.class).setAction(STATUS);
            // The system adds what it has to say to this intent: it must stay mutable from Android 12.
            int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
            // Written before the installer closes the application, read by the build that replaces it.
            activity.getSharedPreferences(NOTES, Context.MODE_PRIVATE).edit().putLong(STARTED, System.currentTimeMillis()).commit();
            session.commit(PendingIntent.getBroadcast(activity, id, status, flags).getIntentSender());
        } catch (IOException | RuntimeException failed) {
            activity.getSharedPreferences(NOTES, Context.MODE_PRIVATE).edit().remove(STARTED).apply();
            try { installer.abandonSession(id); } catch (RuntimeException gone) { /* already closed */ }
            throw failed;
        }
    }
}
