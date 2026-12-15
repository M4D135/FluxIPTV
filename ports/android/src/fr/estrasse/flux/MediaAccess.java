package fr.estrasse.flux;

import android.app.Activity;
import android.app.AlertDialog;
import android.webkit.*;
import java.net.URI;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

/** Issues and revokes media capabilities on the main thread. The WebView network thread requests cleartext consent. */
final class MediaAccess {
    static final String COMMAND = "flux-android-media-v1";
    private final Activity activity;
    private final HttpSourceAccess providers;
    private final Map<String,MediaSource> sessions = new LinkedHashMap<>();
    private final Map<String,Boolean> choices = new HashMap<>();
    private final Map<String,Decision> waiting = new LinkedHashMap<>();

    private static final class Decision {
        final CountDownLatch finished = new CountDownLatch(1);
        int waiters;
        boolean allowed;
        AlertDialog dialog;
        Runnable show;
    }
    MediaAccess(Activity activity, HttpSourceAccess providers) {
        this.activity = activity; this.providers = providers;
    }

    void command(String message, JsPromptResult result) {
        try {
            if (message == null || message.length() > 35000) throw new IllegalArgumentException();
            JSONObject request = new JSONObject(message);
            String action = request.getString("action");
            if ("open".equals(action)) {
                URI input = providers.mediaURL(URI.create(request.getString("url")));
                MediaSource source = new MediaSource(input, request.optBoolean("interactive"), this::allow, MediaSource.SYSTEM);
                synchronized (this) {
                    if (sessions.size() >= 8) remove(sessions.keySet().iterator().next());
                    sessions.put(source.token, source);
                }
                result.confirm(new JSONObject().put("ok", true).put("session", source.token).put("url", source.entryURL).toString());
            } else if ("close".equals(action)) {
                synchronized (this) { remove(request.getString("session")); }
                result.confirm("{\"ok\":true}");
            } else result.confirm("{\"ok\":false}");
        } catch (JSONException | IllegalArgumentException ignored) { result.confirm("{\"ok\":false}"); }
    }

    private boolean allow(MediaSource source, URI origin, boolean local, boolean downgrade) {
        // A public host is played without a question, in clear too: the list is its user's choice,
        // and its provider sends a player wherever its streams are. Only the local network, where
        // a list could point a player, still asks.
        if (!local) return true;
        if (!downgrade && providers.authorized(origin)) return true;
        String permission = (downgrade ? "downgrade:" : "media:") + origin;
        String key = source.token + "/" + permission;
        Decision pending;
        synchronized (this) {
            if (!sessions.containsKey(source.token)) return false;
            if (choices.containsKey(key)) return choices.get(key);
            if (!source.interactive) return false;
            pending = waiting.get(key);
            if (pending == null) {
                if (waiting.size() >= 8) return false;
                pending = new Decision();
                waiting.put(key, pending);
                Decision decision = pending;
                decision.show = () -> ask(key, decision, origin, downgrade);
                activity.runOnUiThread(this::showNext);
            }
            pending.waiters++;
        }
        try {
            if (!pending.finished.await(45, TimeUnit.SECONDS)) {
                Decision expired = pending;
                activity.runOnUiThread(() -> finish(key, expired, false));
                return false;
            }
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return false;
        } finally {
            synchronized (this) {
                if (--pending.waiters == 0 && waiting.get(key) == pending) {
                    Decision abandoned = pending;
                    activity.runOnUiThread(() -> dismissUnused(key, abandoned));
                }
            }
        }
        return pending.allowed;
    }

    private synchronized void dismissUnused(String key, Decision pending) {
        if (pending.waiters == 0 && waiting.remove(key, pending)) {
            if (pending.dialog != null) pending.dialog.dismiss();
            showNext();
        }
    }

    private synchronized void showNext() {
        for (Decision decision : waiting.values()) if (decision.dialog != null) return;
        if (!waiting.isEmpty()) waiting.values().iterator().next().show.run();
    }

    private synchronized void ask(String key, Decision pending, URI origin, boolean downgrade) {
        if (waiting.get(key) != pending || activity.isFinishing() || activity.isDestroyed()) {
            finish(key, pending, false); return;
        }
        String reason = downgrade ? "Le média HTTPS demande de continuer en HTTP sur le réseau local." :
            "Ce média demande une connexion au réseau local.";
        try {
            pending.dialog = new AlertDialog.Builder(activity).setTitle("Autoriser la lecture sur cet hôte ?")
                .setMessage(origin + "\n\n" + reason)
                .setPositiveButton(android.R.string.ok, (d, b) -> finish(key, pending, true))
                .setNegativeButton(android.R.string.cancel, (d, b) -> finish(key, pending, false))
                .setOnCancelListener(d -> finish(key, pending, false)).show();
        } catch (android.view.WindowManager.BadTokenException gone) {
            finish(key, pending, false);
        }
    }

    private synchronized void finish(String key, Decision pending, boolean allowed) {
        if (waiting.remove(key, pending)) {
            choices.put(key, allowed);
            if (allowed && key.contains("/downgrade:")) choices.put(key.replace("/downgrade:", "/media:"), true);
            pending.allowed = allowed;
            pending.finished.countDown();
            if (pending.dialog != null) pending.dialog.dismiss();
            activity.getWindow().getDecorView().post(this::showNext);
        }
    }

    private void remove(String token) {
        MediaSource source = sessions.remove(token);
        if (source == null) return;
        for (String id : new ArrayList<>(waiting.keySet()))
            if (id.startsWith(token + "/")) finish(id, waiting.get(id), false);
        choices.keySet().removeIf(key -> key.startsWith(token + "/"));
        source.close();
    }

    WebResourceResponse intercept(WebResourceRequest request) {
        HttpSource.Response response = null;
        try {
            URI url = URI.create(request.getUrl().toString());
            String host = url.getHost();
            if (host != null && host.endsWith(MediaSource.SUFFIX) && !request.isForMainFrame()) {
                MediaSource source;
                synchronized (this) { source = sessions.get(host.substring(0, host.length() - MediaSource.SUFFIX.length())); }
                if (source != null) response = source.fetch(url, request.getMethod(), request.getRequestHeaders());
            }
        } catch (IllegalArgumentException ignored) {}
        if (response == null) response = new HttpSource.Response(403, "text/plain");
        return new WebResourceResponse(response.type, null, response.code, "Media response", response.headers, response.webViewBody());
    }

    synchronized void close() {
        for (String token : new ArrayList<>(sessions.keySet())) remove(token);
        choices.clear();
    }
}
