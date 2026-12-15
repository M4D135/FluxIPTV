package fr.estrasse.flux;

import android.app.Activity;
import android.graphics.Color;
import android.media.MediaPlayer;
import android.net.Uri;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.JsPromptResult;
import android.widget.FrameLayout;
import android.widget.VideoView;
import java.io.IOException;
import java.net.InetAddress;
import java.net.URI;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The player of the device, under the page. The page played channels and films itself, with the
 * decoders a browser allows: on a television box that gave sound without a picture ("son mais pas
 * image, image pop et repart, bref canage sur android", David, 2/12), where every other IPTV
 * application, which hands the stream to Android, was fine. The stream is handed to Android here
 * too: its picture is drawn under the WebView, which the page leaves clear where the picture is.
 * The page says which player it asks: Android's own, or VLC, which Apple TV has (VlcPlayer).
 * Only the local main document can dispatch these commands; the caller checks both document URLs.
 */
final class NativePlayer {
    static final String COMMAND = "flux-android-player-v1";
    private final Activity activity;
    private final FrameLayout stage;
    private final View page;
    private final HttpSourceAccess providers;
    private final VlcPlayer vlc;
    private final boolean hasVlc;
    private boolean usingVlc, vlcOpened;
    private VideoView view;
    private MediaPlayer player;
    private String state = "idle";
    private boolean wanted, muted, buffering, rendered, seekable, seeking, refused;
    private int startAt, what, extra, width, height, duration;
    /** The buffer the page asks of VLC for this stream, in milliseconds: it grows after repeated cuts. */
    private int caching = 1500;
    private float rate = 1;
    private long serial;

    NativePlayer(Activity activity, FrameLayout stage, View page, HttpSourceAccess providers) {
        this.activity = activity; this.stage = stage; this.page = page; this.providers = providers;
        vlc = new VlcPlayer(activity, stage);
        hasVlc = VlcPlayer.present(activity);
        // The bars around a picture that is not the shape of the screen.
        stage.setBackgroundColor(Color.BLACK);
        // The remote is the page's: nothing under it takes the focus.
        stage.setDescendantFocusability(ViewGroup.FOCUS_BLOCK_DESCENDANTS);
    }

    void command(String payload, JsPromptResult result) {
        try {
            if (payload == null || payload.length() > 35000) { result.confirm("{\"ok\":false}"); return; }
            JSONObject request = new JSONObject(payload);
            String action = request.getString("action");
            switch (action) {
                case "open":
                    caching = Math.max(500, Math.min(15000, request.optInt("caching", 1500)));
                    open(request.getString("url"), request.optDouble("position", 0), request.optBoolean("autoplay", true),
                         request.optBoolean("muted"), "vlc".equals(request.optString("engine")));
                    break;
                case "play": if (vlcOpened) vlc.play(); else if (!usingVlc) play(); else wanted = true; break;
                case "pause": if (vlcOpened) vlc.pause(); else if (!usingVlc) pause(); else wanted = false; break;
                case "seek":
                    if (vlcOpened) vlc.seek(milliseconds(request.getDouble("position")));
                    else if (!usingVlc) seek(request.getDouble("position"));
                    else startAt = milliseconds(request.getDouble("position"));
                    break;
                case "mute":
                    muted = request.getBoolean("muted");
                    if (vlcOpened) vlc.mute(muted); else if (!usingVlc) volume();
                    break;
                case "rate":
                    rate = (float) Math.max(0.25, Math.min(4, request.getDouble("rate")));
                    if (vlcOpened) vlc.rate(rate); else if (!usingVlc) speed();
                    break;
                case "select":
                    if (vlcOpened) vlc.select(request.optString("kind", "audio"), request.getInt("track"));
                    else if (!usingVlc && !"subtitles".equals(request.optString("kind"))) select(request.getInt("track"));
                    break;
                case "close": close(); break;
                // The page will ask VLC for its streams: the library gets ready before the first one.
                case "warm": if (hasVlc) vlc.warm(request.optBoolean("passthrough")); break;
                // Its user asks again for a VLC that had ended the application.
                case "trust": vlc.trust(); break;
                case "state": break;
                default: result.confirm("{\"ok\":false}"); return;
            }
            result.confirm(report(request.optBoolean("tracks")).toString());
        } catch (JSONException | IllegalArgumentException | IllegalStateException failed) {
            result.confirm("{\"ok\":false}");
        }
    }

    private static int milliseconds(double seconds) {
        return (int) Math.max(0, Math.min(Integer.MAX_VALUE, Math.round(seconds * 1000)));
    }

    private void open(String address, double position, boolean autoplay, boolean silent, boolean withVlc) {
        close();
        usingVlc = withVlc && hasVlc && !vlc.distrusted();
        final URI url = providers.mediaURL(URI.create(address));
        String scheme = url.getScheme() == null ? "" : url.getScheme().toLowerCase(Locale.ROOT);
        if (!(scheme.equals("http") || scheme.equals("https")) || url.getHost() == null || url.getRawUserInfo() != null)
            throw new IllegalArgumentException("Invalid media URL");
        // A list may not point the player of the device at the local network: only the provider
        // its user typed lives there. Elsewhere the page keeps its own player, which asks.
        final boolean own = scheme.equals("http") && providers.authorized(HttpSource.originOf(url));
        final long opened = serial;
        wanted = autoplay; muted = silent;
        startAt = milliseconds(position);
        state = "preparing";
        stage.setVisibility(View.VISIBLE);
        new Thread(() -> {
            boolean local = false;
            if (!own) {
                try { for (InetAddress ip : InetAddress.getAllByName(url.getHost())) local |= MediaSource.privateAddress(ip); }
                catch (IOException | SecurityException unknown) { /* No address: the player says so itself. */ }
            }
            final boolean allowed = !local;
            activity.runOnUiThread(() -> {
                if (opened != serial) return;
                if (!allowed) { refused = true; state = "failed"; }
                else if (usingVlc) {
                    vlcOpened = true;
                    vlc.open(url, startAt, wanted, muted, caching);
                    if (rate != 1) vlc.rate(rate);
                }
                else show(url, opened);
            });
        }, "flux-player-host").start();
    }

    private void show(URI url, final long opened) {
        final VideoView video = new VideoView(activity);
        // A VideoView asks for the focus as it is made, and a view that was never laid out keeps
        // that mark when it stops being focusable: added as it is, it took the focus from the
        // page, and the remote no longer reached the commands of the player.
        video.clearFocus();
        video.setFocusable(false);
        video.setFocusableInTouchMode(false);
        video.setOnPreparedListener(prepared -> {
            if (opened != serial) return;
            player = prepared;
            width = prepared.getVideoWidth(); height = prepared.getVideoHeight();
            // Asked once: a channel has no length, and Android writes a line of its journal each time it says so.
            duration = Math.max(0, video.getDuration());
            prepared.setOnVideoSizeChangedListener((p, w, h) -> { if (opened == serial) { width = w; height = h; } });
            prepared.setOnSeekCompleteListener(p -> { if (opened == serial) seeking = false; });
            volume();
            seekable = video.canSeekBackward() || video.canSeekForward();
            if (startAt > 0 && seekable) { seeking = true; video.seekTo(startAt); }
            startAt = 0;
            if (wanted) { video.start(); state = "playing"; speed(); } else state = "paused";
        });
        video.setOnInfoListener((p, event, detail) -> {
            if (opened != serial) return false;
            if (event == MediaPlayer.MEDIA_INFO_BUFFERING_START) buffering = true;
            else if (event == MediaPlayer.MEDIA_INFO_BUFFERING_END) buffering = false;
            else if (event == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) { rendered = true; buffering = false; }
            return false;
        });
        video.setOnErrorListener((p, code, detail) -> {
            if (opened != serial) return true;
            what = code; extra = detail; state = "failed"; player = null; seeking = false;
            return true;
        });
        video.setOnCompletionListener(p -> { if (opened == serial && !state.equals("failed")) { state = "ended"; seeking = false; } });
        // The provider is told the same identity as for its list, the one Android gives an application.
        Map<String,String> headers = new HashMap<>();
        String agent = System.getProperty("http.agent");
        if (agent != null && !agent.isEmpty()) headers.put("User-Agent", agent);
        stage.addView(video, new FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT, Gravity.CENTER));
        view = video;
        video.setVideoURI(Uri.parse(url.toASCIIString()), headers);
        if (!page.isFocused()) page.requestFocus();
    }

    private void play() {
        wanted = true;
        if (view != null && player != null && !state.equals("failed")) { view.start(); state = "playing"; speed(); }
    }

    private void pause() {
        wanted = false;
        if (view != null && player != null && state.equals("playing")) { if (view.canPause()) view.pause(); state = "paused"; }
    }

    private void seek(double position) {
        if (view == null && !state.equals("preparing")) return;
        if (player == null) startAt = milliseconds(position);
        else if (seekable) {
            seeking = true;
            view.seekTo(milliseconds(position));
            if (state.equals("ended")) state = wanted ? "playing" : "paused";
        }
    }

    private void volume() {
        if (player == null) return;
        try { player.setVolume(muted ? 0 : 1, muted ? 0 : 1); } catch (IllegalStateException ignored) {}
    }

    /** Android starts a player whose speed is set: the speed is given to a player that plays. */
    private void speed() {
        if (player == null || !state.equals("playing")) return;
        try {
            if (player.getPlaybackParams().getSpeed() != rate) player.setPlaybackParams(player.getPlaybackParams().setSpeed(rate));
        } catch (IllegalStateException | IllegalArgumentException unsupported) { /* The stream keeps its own pace. */ }
    }

    private void select(int track) {
        if (player == null) return;
        MediaPlayer.TrackInfo[] tracks = player.getTrackInfo();
        if (track < 0 || track >= tracks.length || tracks[track].getTrackType() != MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO) return;
        player.selectTrack(track);
    }

    /** The activity ends. */
    void destroy() { close(); vlc.destroy(); }

    void close() {
        serial++;
        vlc.close();
        usingVlc = vlcOpened = false;
        if (view != null) {
            try { view.stopPlayback(); } catch (IllegalStateException ignored) {}
            stage.removeView(view);
        }
        stage.setVisibility(View.GONE);
        view = null; player = null;
        state = "idle";
        wanted = buffering = rendered = seekable = seeking = refused = false;
        startAt = what = extra = width = height = duration = 0;
        rate = 1;
    }

    /**
     * The application leaves the screen, and Android takes the picture back with it: a film waits
     * where it was, a channel is asked for again by whoever comes back to it.
     */
    void leave() {
        if (vlcOpened) { vlc.leave(); return; }
        if (view == null || player == null || state.equals("failed")) return;
        try {
            if (duration > 0) startAt = view.getCurrentPosition();
            if (state.equals("playing") && view.canPause()) view.pause();
        } catch (IllegalStateException ignored) {}
        if (state.equals("playing")) state = "paused";
        wanted = false;
    }

    private JSONObject report(boolean tracks) throws JSONException {
        // The players this package has for this device, in the order the page tries them.
        JSONArray engines = new JSONArray();
        if (hasVlc && !vlc.distrusted()) engines.put("vlc");
        engines.put("device");
        if (vlcOpened) {
            JSONObject report = new JSONObject().put("ok", true).put("serial", serial).put("engines", engines);
            vlc.report(report, tracks);
            return report;
        }
        JSONObject report = new JSONObject().put("ok", true).put("serial", serial).put("engines", engines)
            .put("guarded", hasVlc && vlc.distrusted()).put("state", state)
            .put("buffering", buffering).put("rendered", rendered).put("seekable", seekable).put("seeking", seeking)
            .put("width", width).put("height", height).put("muted", muted);
        if (state.equals("failed")) report.put("what", what).put("extra", extra).put("refused", refused);
        if (view != null && player != null && !state.equals("failed")) {
            try {
                report.put("position", view.getCurrentPosition() / 1000.0);
                if (duration > 0) report.put("duration", duration / 1000.0);
                if (tracks) {
                    JSONArray audio = new JSONArray();
                    MediaPlayer.TrackInfo[] all = player.getTrackInfo();
                    int selected = player.getSelectedTrack(MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO);
                    for (int index = 0; index < all.length; index++) {
                        if (all[index].getTrackType() != MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO) continue;
                        String language = all[index].getLanguage();
                        audio.put(new JSONObject().put("id", index).put("selected", index == selected)
                            .put("language", language == null || language.equals("und") ? "" : language));
                    }
                    report.put("audio", audio);
                }
            } catch (RuntimeException unknown) { /* The player may be between two states: the next report says. */ }
        }
        return report;
    }
}
