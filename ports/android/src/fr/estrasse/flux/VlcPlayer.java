package fr.estrasse.flux;

import android.app.Activity;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.graphics.PixelFormat;
import android.media.AudioAttributes;
import android.media.AudioDeviceInfo;
import android.media.AudioFocusRequest;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.Gravity;
import android.view.SurfaceView;
import android.view.View;
import android.widget.FrameLayout;
import java.io.File;
import java.net.URI;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.videolan.libvlc.LibVLC;
import org.videolan.libvlc.Media;
import org.videolan.libvlc.MediaPlayer;
import org.videolan.libvlc.interfaces.IMedia;
import org.videolan.libvlc.interfaces.IVLCVout;

/**
 * VLC, under the page: the player Apple TV has ("Je veux comme tvos, il marche bien", David,
 * 3/12). Android's own player gathers a stream its own way and shows a television box nothing of
 * some of them; VLC reads them as it does on every device. libVLC is a library apart, under the
 * LGPL, rebuilt for FLUX without its GPL parts: scripts/build-android-decoder.sh.
 * Everything here runs on the main thread, except the end of a stream, which waits for its
 * provider on a thread of its own: the next stream opens once the one before has let go.
 * A library that ends the application cannot say so: what it was doing is written down before,
 * and VLC is left alone once it has ended the application twice in a row, as on the Mac.
 */
final class VlcPlayer implements IVLCVout.OnNewVideoLayoutListener, MediaPlayer.EventListener {
    private static final String TAG = "FluxVlc";
    private final Activity activity;
    private final FrameLayout stage;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final View.OnLayoutChangeListener resized = (v, l, t, r, b, ol, ot, or, ob) -> fit();
    private final SharedPreferences guard;
    private Handler worker;
    private LibVLC library;
    private boolean broken, distrusted;
    private MediaPlayer player;
    private SurfaceView picture, captions;
    private AudioFocusRequest focus;
    private String address, state = "idle";
    private boolean wanted, muted, buffering, rendered, seekable, seeking, suspended, hasOutput, hasPicture, received, steady;
    /** The buffer of the network for the stream being played, in milliseconds (the page grows it after cuts). */
    private int caching = 1500;
    private int videoWidth, videoHeight, visibleWidth, visibleHeight, sarNum, sarDen;
    private long duration, position, seekTarget, seekAt, resumeAt, serial, shownAt;
    private float rate = 1;

    VlcPlayer(Activity activity, FrameLayout stage) {
        this.activity = activity; this.stage = stage;
        guard = activity.getSharedPreferences("flux-vlc", Context.MODE_PRIVATE);
        int build = 0;
        try { build = activity.getPackageManager().getPackageInfo(activity.getPackageName(), 0).versionCode; }
        catch (PackageManager.NameNotFoundException impossible) { /* The application is installed. */ }
        // Another build of the application has another library: what the one before did is forgotten.
        if (guard.getInt("build", -1) != build) guard.edit().clear().putInt("build", build).commit();
        distrusted = guard.getInt("starting", 0) >= 2 || guard.getInt("playing", 0) >= 2;
    }

    /** Whether VLC ended the application twice in a row, as it started or as it played. */
    boolean distrusted() { return distrusted; }

    /** Its user asks for VLC again. */
    void trust() {
        guard.edit().putInt("starting", 0).putInt("playing", 0).commit();
        distrusted = false;
    }

    /** Written at once, before what may end the application; taken back when it has not. */
    private void risk(String doing) { guard.edit().putInt(doing, guard.getInt(doing, 0) + 1).commit(); }

    private void safe(String doing) { if (guard.getInt(doing, 0) != 0) guard.edit().putInt(doing, 0).commit(); }

    /** Whether this package carries the library for the processor of this device. */
    static boolean present(Context context) {
        String folder = context.getApplicationInfo().nativeLibraryDir;
        return folder != null && new File(folder, "libvlc.so").isFile() && new File(folder, "libvlcjni.so").isFile();
    }

    /**
     * Loads the library, away from the thread that draws: the page asks for this as it starts, so
     * that the first stream does not wait for it. Its fonts are read apart: the first time after
     * an installation libVLC reads every font of the device, which takes seconds that no stream
     * waits for, and during which its user may well leave the application. Fonts that ended the
     * application twice are left to the first subtitle.
     */
    void warm() { warm(false); }

    /**
     * `passthrough`: the sound goes as it is to an amplifier or a sound bar that decodes Dolby and DTS,
     * when its user asked for it and the HDMI output of the box says it takes such a stream (« dolby
     * atmos etc tout exploiter à fond », David, 10/12). Otherwise libVLC decodes every channel itself.
     */
    void warm(boolean passthrough) {
        if (worker != null || broken || distrusted) return;
        final boolean digital = passthrough && digitalOutput(activity);
        risk("starting");
        HandlerThread thread = new HandlerThread("flux-vlc");
        thread.start();
        worker = new Handler(thread.getLooper());
        final Context context = activity.getApplicationContext();
        worker.post(() -> {
            LibVLC made = null;
            try {
                // LibVLC leaves the application when it cannot load its libraries itself: they are loaded here first.
                System.loadLibrary("c++_shared");
                System.loadLibrary("vlc");
                System.loadLibrary("vlcjni");
                ArrayList<String> options = new ArrayList<>();
                // A provider that hangs up in the middle of a film is asked for what follows.
                options.add("--http-reconnect");
                options.add("--android-display-chroma");
                options.add("RV32");
                if (digital) options.add("--spdif");
                // It writes the address of a stream that fails, with the account in it.
                options.add(Log.isLoggable(TAG, Log.DEBUG) ? "-vv" : "--verbose=-1");
                made = new LibVLC(context, options);
                // The provider is told the same identity as for its list, the one Android gives an application.
                String agent = System.getProperty("http.agent");
                if (agent != null && !agent.isEmpty()) made.setUserAgent("Dock IPTV", agent);
            } catch (Throwable missing) {
                Log.w(TAG, "libVLC cannot start", missing);
            }
            final LibVLC result = made;
            main.post(() -> {
                library = result; broken = result == null;
                safe("starting");
                if (result != null) fonts(result);
            });
        });
    }

    private void fonts(final LibVLC made) {
        // The library stays until its fonts are read, even when the application is left meanwhile.
        if (guard.getInt("fonts", 0) >= 2 || !made.retain()) return;
        risk("fonts");
        Thread reading = new Thread(() -> {
            try { made.buildFontCache(); }
            catch (RuntimeException unread) { Log.w(TAG, "fonts", unread); }
            finally { made.release(); }
            main.post(() -> safe("fonts"));
        }, "flux-vlc-fonts");
        reading.setPriority(Thread.MIN_PRIORITY);
        reading.start();
    }

    /** Whether an HDMI output of the device takes Dolby Digital, Dolby Digital Plus, TrueHD or DTS as it is. */
    static boolean digitalOutput(Context context) {
        AudioManager audio = (AudioManager) context.getSystemService(Context.AUDIO_SERVICE);
        if (audio == null) return false;
        for (AudioDeviceInfo device : audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)) {
            int type = device.getType();
            if (type != AudioDeviceInfo.TYPE_HDMI && type != AudioDeviceInfo.TYPE_HDMI_ARC && type != 29 /* TYPE_HDMI_EARC */) continue;
            for (int encoding : device.getEncodings())
                if (encoding == AudioFormat.ENCODING_AC3 || encoding == AudioFormat.ENCODING_E_AC3 || encoding == AudioFormat.ENCODING_DTS
                    || encoding == AudioFormat.ENCODING_DTS_HD || encoding == 18 /* ENCODING_E_AC3_JOC */ || encoding == 19 /* ENCODING_DOLBY_TRUEHD */)
                    return true;
        }
        return false;
    }

    void open(URI url, int startAt, boolean autoplay, boolean silent) { open(url, startAt, autoplay, silent, 1500); }

    void open(URI url, int startAt, boolean autoplay, boolean silent, int buffer) {
        caching = buffer;
        close();
        address = url.toASCIIString();
        wanted = autoplay; muted = silent;
        state = "preparing";
        warm();
        if (broken || distrusted) { state = "failed"; return; }
        // A stream its user has not asked to play yet is not asked of its provider either.
        if (!autoplay) { suspended = true; resumeAt = position = startAt; state = "paused"; return; }
        begin(startAt);
    }

    /** Starts the stream once whatever played before has let go of its provider, which may count its connections. */
    private void begin(final int from) {
        final long opened = ++serial;
        worker.post(() -> main.post(() -> { if (opened == serial) start(from); }));
    }

    private void start(int from) {
        // What warm() made is known by now: its answer was sent to this thread before this call.
        if (library == null) { state = "failed"; return; }
        risk("playing");
        try {
            FrameLayout.LayoutParams whole = new FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT, Gravity.CENTER);
            picture = new SurfaceView(activity);
            // Subtitles are drawn on a surface of their own, over a picture the device decodes straight to the screen.
            captions = new SurfaceView(activity);
            captions.setZOrderMediaOverlay(true);
            captions.getHolder().setFormat(PixelFormat.TRANSLUCENT);
            stage.addView(picture, whole);
            stage.addView(captions, new FrameLayout.LayoutParams(whole));
            stage.addOnLayoutChangeListener(resized);
            player = new MediaPlayer(library);
            player.setEventListener(this);
            IVLCVout output = player.getVLCVout();
            output.setVideoView(picture);
            output.setSubtitlesView(captions);
            if (stage.getWidth() > 0 && stage.getHeight() > 0) output.setWindowSize(stage.getWidth(), stage.getHeight());
            output.attachViews(this);
            Media media = new Media(library, Uri.parse(address));
            media.setHWDecoderEnabled(true, false);
            media.addOption(":network-caching=" + caching);
            if (from > 0) media.addOption(String.format(Locale.ROOT, ":start-time=%.3f", from / 1000.0));
            player.setMedia(media);
            media.release();
            volume();
            position = from;
            listen();
            player.play();
        } catch (RuntimeException failed) {
            Log.w(TAG, "libVLC cannot open the stream", failed);
            state = "failed";
        }
    }

    private void listen() {
        if (focus != null) return;
        AudioManager audio = (AudioManager) activity.getSystemService(Context.AUDIO_SERVICE);
        if (audio == null) return;
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build()).build();
        audio.requestAudioFocus(focus);
    }

    @Override public void onEvent(MediaPlayer.Event event) {
        if (player == null) return;
        switch (event.type) {
            case MediaPlayer.Event.Buffering:
                buffering = event.getBuffering() < 100;
                break;
            case MediaPlayer.Event.Playing:
                state = "playing";
                seekable = player.isSeekable();
                if (player.getLength() > 0) duration = player.getLength();
                if (rate != 1) player.setRate(rate);
                // The sound has its output only now: what was asked of it before is said again.
                volume();
                break;
            case MediaPlayer.Event.Paused:
                state = "paused";
                if (player.getLength() > 0) duration = player.getLength();
                seekable = player.isSeekable();
                break;
            case MediaPlayer.Event.EndReached:
                state = "ended"; seeking = false;
                break;
            case MediaPlayer.Event.EncounteredError:
                state = "failed"; seeking = false;
                break;
            case MediaPlayer.Event.TimeChanged:
                // A place said just before a move is not the place of that move.
                if (seeking && Math.abs(event.getTimeChanged() - seekTarget) > 15000 && SystemClock.elapsedRealtime() - seekAt < 4000) break;
                seeking = false;
                position = event.getTimeChanged();
                break;
            case MediaPlayer.Event.LengthChanged:
                duration = Math.max(0, event.getLengthChanged());
                break;
            case MediaPlayer.Event.SeekableChanged:
                seekable = event.getSeekable();
                break;
            case MediaPlayer.Event.Vout:
                // A place to draw is not yet a picture: report() waits for the first one that is shown.
                if (event.getVoutCount() > 0) hasOutput = true;
                break;
            default:
                break;
        }
        stage.setKeepScreenOn(state.equals("playing"));
    }

    @Override public void onNewVideoLayout(IVLCVout output, int width, int height, int visibleWidth, int visibleHeight, int sarNum, int sarDen) {
        videoWidth = width; videoHeight = height;
        this.visibleWidth = visibleWidth; this.visibleHeight = visibleHeight;
        this.sarNum = sarNum; this.sarDen = sarDen;
        fit();
    }

    /** The whole picture, as large as the screen takes it, in its own proportions. */
    private void fit() {
        if (player == null || picture == null) return;
        int width = stage.getWidth(), height = stage.getHeight();
        if (width <= 0 || height <= 0) return;
        player.getVLCVout().setWindowSize(width, height);
        FrameLayout.LayoutParams place;
        if (videoWidth <= 0 || videoHeight <= 0 || visibleWidth <= 0 || visibleHeight <= 0) {
            // VLC places the picture itself in a surface that is the size of the screen.
            place = new FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT, Gravity.CENTER);
            player.setAspectRatio(null);
            player.setScale(0);
        } else {
            double shape = (double) visibleWidth / visibleHeight * (sarNum > 0 && sarDen > 0 ? (double) sarNum / sarDen : 1);
            double shownWidth = width, shownHeight = height;
            if (shownWidth / shownHeight < shape) shownHeight = shownWidth / shape; else shownWidth = shownHeight * shape;
            // The surface holds what the decoder gives, the part it does not show included.
            picture.getHolder().setFixedSize(videoWidth, videoHeight);
            place = new FrameLayout.LayoutParams((int) Math.ceil(shownWidth * videoWidth / visibleWidth),
                (int) Math.ceil(shownHeight * videoHeight / visibleHeight), Gravity.CENTER);
        }
        picture.setLayoutParams(place);
        if (captions != null) captions.setLayoutParams(new FrameLayout.LayoutParams(place));
    }

    void play() {
        wanted = true;
        if (address == null || state.equals("failed")) return;
        // A stream that was left, or that has ended, is asked for again: VLC keeps nothing of it.
        if (suspended || state.equals("ended")) { reopen(state.equals("ended") ? 0 : (int) resumeAt); return; }
        if (player != null && !state.equals("preparing")) player.play();
    }

    void pause() {
        wanted = false;
        if (player != null && state.equals("playing")) player.pause();
    }

    void seek(int milliseconds) {
        if (address == null || state.equals("failed")) return;
        if (suspended) { resumeAt = position = milliseconds; return; }
        if (state.equals("ended")) { reopen(milliseconds); return; }
        if (player == null || state.equals("preparing") || !seekable) return;
        seeking = true; seekTarget = milliseconds; seekAt = SystemClock.elapsedRealtime();
        position = milliseconds;
        player.setTime(milliseconds);
    }

    private void reopen(int from) {
        boolean again = wanted, silent = muted;
        float speed = rate;
        long length = duration;
        String url = address;
        close();
        address = url; wanted = again; muted = silent; rate = speed;
        // The page keeps reading a film where it will start again, and as long as it was.
        duration = length; position = from;
        state = "preparing";
        begin(from);
    }

    void mute(boolean silent) { muted = silent; volume(); }

    private void volume() { if (player != null) player.setVolume(muted ? 0 : 100); }

    void rate(float speed) {
        rate = speed;
        if (player != null && state.equals("playing")) player.setRate(speed);
    }

    void select(String kind, int track) {
        if (player == null) return;
        if ("subtitles".equals(kind)) player.setSpuTrack(track);
        else player.setAudioTrack(track);
    }

    /**
     * The application leaves the screen, and Android takes the picture back with it: the stream
     * is given up, and its provider with it. A film is asked for again where it was, a channel
     * where it is, by whoever comes back.
     */
    void leave() {
        if (player == null || state.equals("failed") || state.equals("ended")) return;
        long at = duration > 0 ? Math.max(position, player.getTime()) : 0, length = duration;
        boolean silent = muted;
        float speed = rate;
        String url = address;
        close();
        address = url; muted = silent; rate = speed;
        duration = length; position = resumeAt = at;
        suspended = true;
        state = "paused";
    }

    /**
     * The activity ends while Android keeps its process: the library and its thread go with it,
     * after the last stream. Each return to the application left another one behind.
     */
    void destroy() {
        close();
        final Handler last = worker;
        if (last == null) return;
        broken = true;
        // What warm() makes is known once this thread has had its turn.
        last.post(() -> main.post(() -> {
            final LibVLC made = library;
            library = null;
            if (made != null) last.post(made::release);
            last.getLooper().quitSafely();
        }));
    }

    void close() {
        serial++;
        final MediaPlayer old = player;
        player = null;
        if (old != null) {
            old.setEventListener(null);
            try { old.getVLCVout().detachViews(); } catch (RuntimeException ignored) {}
            // The end of a stream waits for its network: not on the thread that draws.
            worker.post(() -> {
                try { old.stop(); old.release(); } catch (RuntimeException ignored) {}
                // The stream ended without ending the application.
                main.post(() -> { if (player == null) safe("playing"); });
            });
        }
        stage.removeOnLayoutChangeListener(resized);
        if (picture != null) stage.removeView(picture);
        if (captions != null) stage.removeView(captions);
        picture = captions = null;
        stage.setKeepScreenOn(false);
        if (focus != null) {
            AudioManager audio = (AudioManager) activity.getSystemService(Context.AUDIO_SERVICE);
            if (audio != null) audio.abandonAudioFocusRequest(focus);
            focus = null;
        }
        address = null;
        state = "idle";
        wanted = muted = buffering = rendered = seekable = seeking = suspended = hasOutput = hasPicture = received = steady = false;
        videoWidth = videoHeight = visibleWidth = visibleHeight = sarNum = sarDen = 0;
        duration = position = seekTarget = seekAt = resumeAt = shownAt = 0;
        rate = 1;
    }

    /**
     * Whether the stream has a picture, and whether one was shown: "son mais pas image" (David,
     * 2/12) is a stream that has one and shows none, which the page gives to the next player.
     * Whether its server sent anything, too: one that sends nothing is not waited for as long.
     */
    private void look() {
        if (player == null) return;
        if (rendered) {
            // A picture that has held for a while: what ends the application later is something else.
            if (!steady && state.equals("playing") && SystemClock.elapsedRealtime() - shownAt > 15000) { steady = true; safe("playing"); }
            return;
        }
        try {
            if (!hasPicture) hasPicture = player.getVideoTracksCount() > 0;
            IMedia media = player.getMedia();
            if (media == null) return;
            IMedia.Stats shown = media.getStats();
            if (shown != null && (shown.readBytes > 0 || shown.demuxReadBytes > 0)) received = true;
            if (hasOutput && (shown == null || shown.displayedPictures > 0)) { rendered = true; shownAt = SystemClock.elapsedRealtime(); }
            media.release();
        } catch (RuntimeException unknown) { /* The player may be between two states: the next report says. */ }
    }

    void report(JSONObject report, boolean tracks) throws JSONException {
        look();
        int shownWidth = sarNum > 0 && sarDen > 0 ? (int) Math.round((double) visibleWidth * sarNum / sarDen) : visibleWidth;
        report.put("state", state).put("buffering", buffering).put("rendered", rendered).put("seekable", seekable)
            .put("seeking", seeking).put("width", shownWidth).put("height", visibleHeight).put("muted", muted)
            .put("picture", hasPicture).put("received", received);
        if (state.equals("failed")) { report.put("what", 0).put("extra", 0).put("refused", false); return; }
        if (address == null) return;
        long at = position;
        if (player != null && !seeking && state.equals("playing")) {
            long now = player.getTime();
            if (now >= 0) at = position = now;
        }
        report.put("position", at / 1000.0);
        if (duration > 0) report.put("duration", duration / 1000.0);
        if (!tracks || player == null) return;
        try {
            Map<Integer,String> languages = new HashMap<>();
            IMedia media = player.getMedia();
            if (media != null) {
                for (int index = 0; index < media.getTrackCount(); index++) {
                    IMedia.Track track = media.getTrack(index);
                    if (track != null && track.language != null) languages.put(track.id, track.language);
                }
                media.release();
            }
            report.put("audio", list(player.getAudioTracks(), player.getAudioTrack(), languages));
            report.put("subtitles", list(player.getSpuTracks(), player.getSpuTrack(), languages));
        } catch (RuntimeException unknown) {
            // The player may be between two states: the next report says.
            if (Log.isLoggable(TAG, Log.DEBUG)) Log.d(TAG, "tracks", unknown);
        }
    }

    private static JSONArray list(MediaPlayer.TrackDescription[] tracks, int selected, Map<Integer,String> languages) throws JSONException {
        JSONArray list = new JSONArray();
        if (tracks == null) return list;
        for (MediaPlayer.TrackDescription track : tracks) {
            // VLC lists "no track" among the tracks: the page has its own word for it.
            if (track.id < 0) continue;
            String language = languages.get(track.id);
            list.put(new JSONObject().put("id", track.id).put("selected", track.id == selected)
                .put("language", language == null || language.equals("und") ? "" : language)
                .put("name", track.name == null ? "" : track.name));
        }
        return list;
    }
}
