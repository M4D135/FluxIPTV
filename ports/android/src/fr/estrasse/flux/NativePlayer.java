package fr.estrasse.flux;

import android.app.Activity;
import android.graphics.Color;
import android.media.MediaPlayer;
import android.net.Uri;
import android.os.SystemClock;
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
import java.util.Map;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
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
    private boolean usingVlc, vlcOpened, foreground;
    private URI address;
    private VideoView view;
    private MediaPlayer player;
    private String state = "idle";
    private boolean wanted, muted, buffering, rendered, seekable, seeking, refused, hasPicture;
    private int startAt, what, extra, width, height, duration;
    private long seekAt;
    private int seekSent;
    /** The buffer the page asks of VLC for this stream, in milliseconds: it grows after repeated cuts. */
    private int caching = 1500;
    private float rate = 1;
    private volatile long serial;
    // DNS may outlive a channel change. Keep only the newest waiting lookup.
    private final ThreadPoolExecutor hosts = new ThreadPoolExecutor(2, 2, 30, TimeUnit.SECONDS,
        new ArrayBlockingQueue<>(1), task -> new Thread(task, "flux-player-host"),
        new ThreadPoolExecutor.DiscardOldestPolicy());

    NativePlayer(Activity activity, FrameLayout stage, View page, HttpSourceAccess providers) {
        this.activity = activity; this.stage = stage; this.page = page; this.providers = providers;
        hosts.allowCoreThreadTimeOut(true);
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
                case "play": if (foreground) { if (vlcOpened) vlc.play(); else play(); } break;
                case "pause": if (vlcOpened) vlc.pause(); else pause(); break;
                case "seek":
                    if (vlcOpened) vlc.seek(milliseconds(request.getDouble("position")));
                    else seek(request.getDouble("position"));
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
        } catch (JSONException | RuntimeException failed) {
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
        MediaSource.mediaOrigin(url);
        this.address = url;
        muted = silent;
        startAt = milliseconds(position);
        state = "paused";
        stage.setVisibility(View.VISIBLE);
        if (autoplay && foreground) play();
    }

    private void begin(final URI url) {
        // A list may not point the player of the device at the local network: only the provider
        // its user typed lives there. Elsewhere the page keeps its own player, which asks.
        final boolean own = "http".equalsIgnoreCase(url.getScheme()) && providers.authorized(HttpSource.originOf(url));
        final long opened = serial;
        state = "preparing";
        if (own) { resolved(url, opened, true); return; }
        hosts.execute(() -> {
            if (opened != serial) return;
            boolean local = false;
            try { for (InetAddress ip : InetAddress.getAllByName(url.getHost())) local |= MediaSource.privateAddress(ip); }
            catch (IOException | SecurityException unknown) { local = true; }
            final boolean allowed = !local;
            if (opened == serial) activity.runOnUiThread(() -> resolved(url, opened, allowed));
        });
    }

    private void resolved(URI url, long opened, boolean allowed) {
        if (opened != serial) return;
        if (!allowed) { refused = true; state = "failed"; return; }
        vlc.afterStop(() -> startResolved(url, opened));
    }

    private void startResolved(URI url, long opened) {
        if (opened != serial) return;
        try {
            if (usingVlc) {
                vlcOpened = true;
                vlc.open(url, startAt, wanted, muted, caching);
                if (rate != 1) vlc.rate(rate);
            } else show(url, opened);
        } catch (RuntimeException unavailable) {
            close();
            state = "failed";
        }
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
            if (opened != serial || state.equals("failed")) return;
            try {
                player = prepared;
                inspectVideo(prepared);
                // Ask once: Android logs each request for a channel's unknown duration.
                duration = Math.max(0, video.getDuration());
                prepared.setOnSeekCompleteListener(p -> {
                    if (opened == serial && p == player && seeking) finishSeek();
                });
                volume();
                seekable = video.canSeekBackward() || video.canSeekForward();
                if (startAt > 0 && seekable) seekTo(startAt);
                else startAt = 0;
                if (wanted) { video.start(); state = "playing"; speed(); } else state = "paused";
            } catch (RuntimeException unavailable) {
                // VideoView still uses the player after this callback returns.
                serial++;
                state = "failed";
                seeking = false;
                player = null;
                stage.post(() -> { if (view == video) removeVideo(); });
            }
        });
        video.setOnInfoListener((p, event, detail) -> {
            if (opened != serial) return false;
            if (event == MediaPlayer.MEDIA_INFO_BUFFERING_START) buffering = true;
            else if (event == MediaPlayer.MEDIA_INFO_BUFFERING_END) buffering = false;
            else if (event == MediaPlayer.MEDIA_INFO_METADATA_UPDATE) inspectVideo(p);
            else if (event == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) {
                rendered = hasPicture = true;
                buffering = false;
                inspectVideo(p);
            } else if (event == MediaPlayer.MEDIA_INFO_VIDEO_NOT_PLAYING) {
                state = "failed";
                seeking = false;
                extra = MediaPlayer.MEDIA_ERROR_UNSUPPORTED;
            }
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

    // Keep VideoView's own size listener: it resizes the surface on a change of rendition.
    // Once a video track is known, the audio clock alone must never count as a picture.
    private void inspectVideo(MediaPlayer media) {
        try {
            width = media.getVideoWidth();
            height = media.getVideoHeight();
            if (width > 0 && height > 0) hasPicture = true;
            if (!hasPicture) for (MediaPlayer.TrackInfo track : media.getTrackInfo())
                if (track.getTrackType() == MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_VIDEO) { hasPicture = true; break; }
        } catch (RuntimeException unavailable) { /* Metadata may arrive later. */ }
    }

    private void play() {
        wanted = true;
        if (address != null && view == null && (state.equals("paused") || state.equals("ended"))) { begin(address); return; }
        if (view != null && player != null && !state.equals("failed")) { view.start(); state = "playing"; speed(); }
    }

    private void pause() {
        wanted = false;
        if (state.equals("preparing") || (state.equals("playing") && !view.canPause())) { suspend(); return; }
        if (view != null && player != null && state.equals("playing")) { view.pause(); state = "paused"; }
    }

    private void seek(double position) {
        if (address == null || state.equals("failed")) return;
        if (player == null) {
            startAt = milliseconds(position);
            if (state.equals("ended")) state = "paused";
        } else if (seekable) {
            seekTo(milliseconds(position));
            if (state.equals("ended")) {
                // Seeking a completed VideoView does not restart playback.
                state = "paused";
                if (wanted) play();
            }
        }
    }

    private void seekTo(int target) {
        startAt = target;
        // Android does not say which seek completed. Keep only the latest pending target.
        if (seeking) return;
        seekSent = target;
        seekAt = SystemClock.elapsedRealtime();
        seeking = true;
        view.seekTo(target);
    }

    private void finishSeek() {
        seeking = false;
        if (startAt == seekSent) { startAt = 0; return; }
        try { seekTo(startAt); }
        catch (RuntimeException unavailable) { seeking = false; state = "failed"; }
    }

    private void volume() {
        if (player == null) return;
        try { player.setVolume(muted ? 0 : 1, muted ? 0 : 1); }
        catch (IllegalStateException | UnsupportedOperationException ignored) {}
    }

    /** Android starts a player whose speed is set: the speed is given to a player that plays. */
    private void speed() {
        if (player == null || !state.equals("playing")) return;
        try {
            android.media.PlaybackParams params = player.getPlaybackParams();
            if (params.getSpeed() != rate) player.setPlaybackParams(params.setSpeed(rate));
        } catch (RuntimeException unsupported) { /* The stream keeps its own pace. */ }
    }

    private void select(int track) {
        if (player == null) return;
        MediaPlayer.TrackInfo[] tracks = player.getTrackInfo();
        if (track < 0 || track >= tracks.length || tracks[track].getTrackType() != MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO) return;
        player.selectTrack(track);
    }

    /** The activity ends. */
    void destroy() { close(); hosts.shutdownNow(); vlc.destroy(); }

    void close() {
        serial++;
        hosts.getQueue().clear();
        vlc.close();
        usingVlc = vlcOpened = false;
        address = null;
        removeVideo();
        stage.setVisibility(View.GONE);
        state = "idle";
        wanted = buffering = rendered = seekable = seeking = refused = hasPicture = false;
        startAt = what = extra = width = height = duration = 0;
        rate = 1;
    }

    private void removeVideo() {
        if (view != null) {
            try { view.stopPlayback(); } catch (IllegalStateException ignored) {}
            stage.removeView(view);
        }
        view = null; player = null;
    }

    void resume() { foreground = true; }

    /**
     * The application leaves the screen, and Android takes the picture back with it: a film waits
     * where it was, a channel is asked for again by whoever comes back to it.
     */
    void leave() {
        foreground = false;
        if (vlcOpened) vlc.leave();
        else suspend();
    }

    private void suspend() {
        if (address == null) return;
        // Invalidate both a pending host lookup and callbacks from the old surface.
        serial++;
        hosts.getQueue().clear();
        if (state.equals("failed") || state.equals("ended")) { removeVideo(); return; }
        try {
            if (player != null && duration > 0 && !seeking) startAt = Math.max(0, view.getCurrentPosition());
        } catch (IllegalStateException ignored) {}
        removeVideo();
        state = "paused";
        wanted = buffering = rendered = seeking = false;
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
        // A missing seek callback must not pin the page to the requested position.
        if (seeking && SystemClock.elapsedRealtime() - seekAt >= 4000) finishSeek();
        JSONObject report = new JSONObject().put("ok", true).put("serial", serial).put("engines", engines)
            .put("guarded", hasVlc && vlc.distrusted()).put("state", state)
            .put("buffering", buffering).put("rendered", rendered).put("seekable", seekable).put("seeking", seeking)
            .put("width", width).put("height", height).put("muted", muted).put("picture", hasPicture);
        if (state.equals("failed")) report.put("what", what).put("extra", extra).put("refused", refused);
        if (view == null && (state.equals("paused") || state.equals("ended"))) {
            report.put("position", startAt / 1000.0);
            if (duration > 0) report.put("duration", duration / 1000.0);
        }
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
