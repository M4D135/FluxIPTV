package fr.estrasse.flux;

import android.app.Activity;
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

/**
 * Only the local main document can dispatch these commands; the caller checks both document URLs.
 * The provider it names is the one its user typed or chose: an HTTP address is reached as typed,
 * as in any IPTV player, with no question asked ("cette erreur avec les adresses http fait chier,
 * ça marche les autres app", David, 2/12).
 */
final class HttpSourceAccess {
    static final String COMMAND = "flux-android-http-v1";
    private final SharedPreferences grants;
    private volatile HttpSource active, candidate;

    HttpSourceAccess(Activity activity) {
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
        return matches(candidate, origin) || matches(active, origin);
    }

    // Commit publishes active before clearing candidate. Read the volatile slots in reverse
    // order so that a request crossing that handoff always sees the promoted source.
    private HttpSource sourceFor(URI requested) {
        HttpSource staged = candidate;
        if (staged != null && staged.accepts(requested)) return staged;
        HttpSource current = active;
        return current != null && current.accepts(requested) ? current : null;
    }

    URI mediaURL(URI requested) {
        HttpSource source = sourceFor(requested);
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
            switch (action) {
                case "authorize":
                    // A second account can use the same host and port. Its requests
                    // must be revocable independently until the page commits it.
                    reply(result, true, stage(origin, UUID.randomUUID().toString().replace("-", "")));
                    return;
                case "restore":
                    String saved = remembered(origin);
                    if (saved == null) { reply(result, false, null); return; }
                    if (active == null) active = new HttpSource(origin, saved);
                    if (matches(active, origin)) reply(result, true, active);
                    else if (matches(candidate, origin) && saved.equals(candidate.token)) reply(result, true, candidate);
                    else reply(result, true, stage(origin, saved));
                    return;
                case "commit":
                    HttpSource known = candidate;
                    if (!matches(known, origin)) { reply(result, false, null); return; }
                    SharedPreferences.Editor edit = grants.edit();
                    if (command.optBoolean("remember")) edit.putString("last", hash(origin) + "/" + known.token);
                    else edit.remove("last");
                    if (!edit.commit()) { reply(result, false, null); return; }
                    if (active != null) active.close();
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

    WebResourceResponse intercept(WebResourceRequest request) {
        Uri address = request.getUrl();
        HttpSource.Response response = null;
        try {
            URI url = URI.create(address.toString());
            HttpSource source = sourceFor(url);
            if (source != null && !request.isForMainFrame())
                response = source.fetch(url, request.getMethod(), request.getRequestHeaders());
        } catch (IllegalArgumentException ignored) {}
        if (response == null) response = new HttpSource.Response(403, "text/plain");
        return new WebResourceResponse(response.type, null, response.code, "Provider response", response.headers, response.webViewBody());
    }

    void close() {
        if (candidate != null) candidate.close();
        if (active != null) active.close();
        active = candidate = null;
    }
}
