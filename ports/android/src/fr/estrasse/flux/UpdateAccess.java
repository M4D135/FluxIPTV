package fr.estrasse.flux;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.webkit.JsPromptResult;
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

    private final Activity activity;
    private Thread worker;

    UpdateAccess(Activity activity) { this.activity = activity; }

    static void report(String now) { state = now; }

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
                result.confirm(new JSONObject().put("ok", true).put("state", state)
                    .put("received", received).put("size", expected).toString());
                return;
            }
            if ("start".equals(action)) {
                UpdatePackage update = UpdatePackage.announced(command.getString("version"), command.getLong("build"));
                if (update == null || update.build <= installedBuild()) { result.confirm("{\"ok\":false}"); return; }
                start(update);
                result.confirm("{\"ok\":true}");
                return;
            }
            result.confirm("{\"ok\":false}");
        } catch (Exception invalid) { result.confirm("{\"ok\":false}"); }
    }

    @SuppressWarnings("deprecation")
    private int installedBuild() throws Exception {
        return activity.getPackageManager().getPackageInfo(activity.getPackageName(), 0).versionCode;
    }

    private synchronized void start(UpdatePackage update) {
        if (worker != null && worker.isAlive()) return;
        received = 0;
        expected = 0;
        state = "downloading";
        worker = new Thread(() -> {
            File folder = new File(activity.getCacheDir(), "update");
            File file = new File(folder, UpdatePackage.NAME);
            try {
                if (!folder.isDirectory() && !folder.mkdirs()) throw new IOException("no room for the package");
                String sha256 = UpdatePackage.digest(new String(read(update.proof()), StandardCharsets.US_ASCII));
                if (sha256 == null) throw new IOException("no proof of the package");
                fetch(update, sha256, file);
                check(update, file);
                state = "installing";
                install(file);
            } catch (Exception failed) {
                state = "failed";
            } finally {
                // The installer holds its own copy: the cache keeps nothing.
                if (!file.delete()) file.deleteOnExit();
            }
        }, "flux-update");
        worker.setDaemon(true);
        worker.start();
    }

    /** The address itself, as it is: a redirection could name another host, and the bytes must be the published ones. */
    private static HttpsURLConnection open(URL address) throws IOException {
        HttpsURLConnection connection = (HttpsURLConnection) address.openConnection();
        connection.setInstanceFollowRedirects(false);
        connection.setConnectTimeout(15_000);
        connection.setReadTimeout(30_000);
        connection.setUseCaches(false);
        connection.setRequestProperty("Accept-Encoding", "identity");
        if (connection.getResponseCode() != HttpsURLConnection.HTTP_OK) {
            connection.disconnect();
            throw new IOException("not served");
        }
        return connection;
    }

    private static byte[] read(URL proof) throws IOException {
        HttpsURLConnection connection = open(proof);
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

    private static void fetch(UpdatePackage update, String sha256, File file) throws IOException {
        HttpsURLConnection connection = open(update.address());
        try {
            long length = connection.getContentLengthLong();
            if (length > UpdatePackage.LARGEST) throw new IOException("too large a package");
            expected = Math.max(0, length);
            try (InputStream source = connection.getInputStream(); OutputStream target = new FileOutputStream(file)) {
                if (!UpdatePackage.copy(source, target, sha256, bytes -> received = bytes)) throw new IOException("not the published package");
            }
        } finally { connection.disconnect(); }
    }

    /** The package must be the announced build of this application; Android checks its signature when it installs it. */
    @SuppressWarnings("deprecation")
    private void check(UpdatePackage update, File file) throws Exception {
        PackageInfo archive = activity.getPackageManager().getPackageArchiveInfo(file.getPath(), 0);
        if (archive == null || !activity.getPackageName().equals(archive.packageName)
            || archive.versionCode != update.build || archive.versionCode <= installedBuild())
            throw new IOException("not the announced build of this application");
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
