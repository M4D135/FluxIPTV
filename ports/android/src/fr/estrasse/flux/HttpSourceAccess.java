package fr.estrasse.flux;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.SharedPreferences;
import android.net.Uri;
import android.webkit.JsPromptResult;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.util.UUID;
import org.json.*;

/** Only the local main document can dispatch these commands; the caller checks both document URLs. */
final class HttpSourceAccess {
    static final String COMMAND = "flux-android-http-v1";
    private final Activity activity;
    private final SharedPreferences grants;
    private volatile HttpSource active, candidate;
    private AlertDialog confirmation;

    HttpSourceAccess(Activity activity) {
        this.activity = activity;
        grants = activity.getSharedPreferences("http-source-grant", Activity.MODE_PRIVATE);
    }

    private static String hash(URI origin) {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-256").digest(origin.toASCIIString().getBytes(StandardCharsets.UTF_8));
            StringBuilder value = new StringBuilder(64);
            for (byte b : digest) value.append(Character.forDigit((b & 255) >>> 4, 16)).append(Character.forDigit(b & 15, 16));
            return value.toString();
        } catch (NoSuchAlgorithmException e) { throw new AssertionError(e); }
    }

    private String remembered(URI origin) {
        String record = grants.getString("last", "");
        String prefix = hash(origin) + "/";
        if (record.startsWith(prefix) && record.substring(prefix.length()).matches("[a-f0-9]{32}"))
            return record.substring(prefix.length());
        return null;
    }

    private static boolean matches(HttpSource source, URI origin) {
        return source != null && (origin == null || origin.equals(source.origin));
    }

    boolean authorized(URI origin) {
        return matches(active, origin) || matches(candidate, origin);
    }

    URI mediaURL(URI requested) {
        HttpSource first = active, second = candidate;
        HttpSource source = first != null && first.accepts(requested) ? first : second != null && second.accepts(requested) ? second : null;
        return source == null ? requested : URI.create(source.origin + HttpSource.pathAndQuery(requested));
    }

    private static void reply(JsPromptResult result, boolean ok, HttpSource source) {
        // A proxy URL contains only the generated hexadecimal capability.
        result.confirm(ok ? source == null ? "{\"ok\":true}" :
            "{\"ok\":true,\"proxyOrigin\":\"" + source.proxy + "\"}" : "{\"ok\":false}");
    }

    void command(String payload, JsPromptResult result) {
        try {
            if (payload == null || payload.length() > 4096) { reply(result, false, null); return; }
            JSONObject command = new JSONObject(payload);
            String action = command.getString("action");
            URI origin = null;
            if (command.has("origin") && !command.isNull("origin")) {
                URI supplied = URI.create(command.getString("origin"));
                origin = HttpSource.originOf(supplied);
                if (supplied.getRawQuery() != null || supplied.getRawFragment() != null ||
                    !(supplied.getRawPath().isEmpty() || supplied.getRawPath().equals("/"))) {
                    reply(result, false, null); return;
                }
            }
            if ("forget".equals(action)) {
                if ((origin == null || remembered(origin) != null) && !grants.edit().remove("last").commit()) {
                    reply(result, false, null); return;
                }
                if (matches(candidate, origin)) { candidate.close(); candidate = null; }
                if (matches(active, origin)) { active.close(); active = null; }
                reply(result, true, null);
                return;
            }
            if (origin == null) { reply(result, false, null); return; }
            HttpSource known = matches(active, origin) ? active : matches(candidate, origin) ? candidate : null;
            String saved = remembered(origin);
            switch (action) {
                case "authorize":
                    if (known != null) reply(result, true, known);
                    else if (saved != null) reply(result, true, stage(origin, saved));
                    else ask(origin, result);
                    return;
                case "restore":
                    if (saved == null) { reply(result, false, null); return; }
                    if (known == null) {
                        if (active == null) known = active = new HttpSource(origin, saved);
                        else known = stage(origin, saved);
                    }
                    reply(result, true, known);
                    return;
                case "commit":
                    if (known == null) { reply(result, false, null); return; }
                    SharedPreferences.Editor edit = grants.edit();
                    if (command.optBoolean("remember")) edit.putString("last", hash(origin) + "/" + known.token);
                    else edit.remove("last");
                    if (!edit.commit()) { reply(result, false, null); return; }
                    if (active != null && active != known) active.close();
                    if (candidate != null && candidate != known) candidate.close();
                    active = known;
                    candidate = null;
                    reply(result, true, known);
                    return;
                case "discard":
                    if (matches(candidate, origin)) { candidate.close(); candidate = null; }
                    reply(result, true, null);
                    return;
                default: reply(result, false, null);
            }
        } catch (JSONException | IllegalArgumentException e) { reply(result, false, null); }
    }

    private HttpSource stage(URI origin, String token) {
        if (candidate != null) candidate.close();
        return candidate = new HttpSource(origin, token);
    }

    private void ask(URI origin, JsPromptResult result) {
        if (confirmation != null || activity.isFinishing() || activity.isDestroyed()) {
            reply(result, false, null); return;
        }
        confirmation = new AlertDialog.Builder(activity)
            .setTitle("Autoriser cette source HTTP ?")
            .setMessage(origin + "\n\nLa connexion au fournisseur, y compris les identifiants IPTV, utilisera HTTP sans chiffrement.")
            .setNegativeButton(android.R.string.cancel, (dialog, button) -> reply(result, false, null))
            .setPositiveButton(android.R.string.ok, (dialog, button) ->
                reply(result, true, stage(origin, UUID.randomUUID().toString().replace("-", ""))))
            .setOnCancelListener(dialog -> reply(result, false, null))
            .setOnDismissListener(dialog -> confirmation = null)
            .show();
    }

    WebResourceResponse intercept(WebResourceRequest request) {
        Uri address = request.getUrl();
        HttpSource first = active, second = candidate;
        HttpSource.Response response = new HttpSource.Response(403, "text/plain");
        try {
            URI url = URI.create(address.toString());
            HttpSource source = first != null && first.accepts(url) ? first : second != null && second.accepts(url) ? second : null;
            if (source != null && !request.isForMainFrame())
                response = source.fetch(url, request.getMethod(), request.getRequestHeaders());
        } catch (IllegalArgumentException ignored) {}
        return new WebResourceResponse(response.type, null, response.code, "Provider response", response.headers, response.webViewBody());
    }

    void close() {
        if (confirmation != null) confirmation.cancel();
        if (candidate != null) candidate.close();
        if (active != null) active.close();
        active = candidate = null;
    }
}
