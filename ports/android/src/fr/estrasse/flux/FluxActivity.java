package fr.estrasse.flux;

import android.app.Activity;
import android.content.Intent;
import android.content.ActivityNotFoundException;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.webkit.*;
import android.widget.FrameLayout;
import java.io.*;
import java.util.*;

public final class FluxActivity extends Activity {
    private static final String HOST = "appassets.androidplatform.net";
    private static final String START = "https://" + HOST + "/index.html";
    /** When Android last took the page back, in the time since the device started. */
    private static long pageLost = -60000;
    private WebView web;
    private FrameLayout frame;
    private View fullscreen;
    private WebChromeClient.CustomViewCallback exitFullscreen;
    private final FilePicker files = new FilePicker();
    private boolean shown;
    private long inputGeneration;
    private boolean backPending;
    private HttpSourceAccess httpSources;
    private MediaAccess media;
    private UpdateAccess updates;
    private NativePlayer nativePlayer;
    private SourceVaultAccess sourceVault;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        frame = new FrameLayout(this);
        frame.setBackgroundColor(Color.BLACK);
        frame.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                         insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
        setContentView(frame);
        web = new WebView(this);
        httpSources = new HttpSourceAccess(this);
        media = new MediaAccess(this, httpSources);
        updates = new UpdateAccess(this);
        sourceVault = new SourceVaultAccess(this);
        // The player of the device draws under the page, which is clear where its picture is.
        FrameLayout stage = new FrameLayout(this);
        stage.setVisibility(View.GONE);
        frame.addView(stage);
        nativePlayer = new NativePlayer(this, stage, web, httpSources);
        web.setBackgroundColor(Color.TRANSPARENT);
        frame.addView(web);
        // Android TV only since the 0.9.73: « on garde macosx, appletv, androidtv, windows, linux […]
        // android, vire ça » (David, 15/12/2026). Every device is taken for a television: a box that
        // does not say it is one, with an ordinary launcher, gets the remote and its focus as well.
        web.setFocusable(true);
        web.setFocusableInTouchMode(true);
        web.requestFocus();
        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setMediaPlaybackRequiresUserGesture(false);
        CookieManager.getInstance().setAcceptThirdPartyCookies(web, false);
        web.setWebViewClient(new WebViewClient() {
            @Override public void onPageStarted(WebView view, String url, Bitmap icon) {
                invalidateInput();
                sourceVault.detach();
                // A reload replaces the document, including its profile and all its JS owners.
                // A room change within the same document never reaches this callback.
                files.finish(null);
                leaveFullscreen();
                nativePlayer.close();
                media.close();
                httpSources.close();
            }
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) {
                if (!req.isForMainFrame()) return false;
                Uri url = req.getUrl();
                if (localIndex(url.toString())) return false;
                if (req.hasGesture() && ("https://flux.estrasse.fr/tv".equals(url.toString()) ||
                    "https://flux.estrasse.fr/applications.html".equals(url.toString()))) {
                    try { startActivity(new Intent(Intent.ACTION_VIEW, url)); }
                    catch (ActivityNotFoundException | SecurityException ignored) {}
                }
                return true;
            }
            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest req) {
                Uri url = req.getUrl();
                if (req.isForMainFrame() && !localIndex(url.toString())) return missing();
                if ("http".equalsIgnoreCase(url.getScheme())) return missing();
                if (url.getHost() != null && url.getHost().toLowerCase(Locale.ROOT).endsWith(MediaSource.SUFFIX))
                    return media.intercept(req);
                if (url.getHost() != null && url.getHost().toLowerCase(Locale.ROOT).endsWith(HttpSource.SUFFIX))
                    return httpSources.intercept(req);
                if (!HOST.equals(url.getHost())) return null;
                if (!"https".equals(url.getScheme()) || !HOST.equals(url.getEncodedAuthority()) || !"GET".equals(req.getMethod()))
                    return missing();
                String path = url.getPath();
                if (path == null || !path.startsWith("/") || path.contains("//") || path.contains("\\") ||
                    path.indexOf('\0') >= 0 || Arrays.asList(path.split("/")).contains("..")) return missing();
                String name = path.equals("/") ? "index.html" : path.substring(1);
                try {
                    InputStream input = getAssets().open(name);
                    String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(
                        MimeTypeMap.getFileExtensionFromUrl(name).toLowerCase(Locale.ROOT));
                    if (name.endsWith(".mjs") || name.endsWith(".js")) type = "text/javascript";
                    if (name.endsWith(".ts")) type = "video/mp2t";
                    if (name.endsWith(".m3u8")) type = "application/vnd.apple.mpegurl";
                    Map<String,String> headers = new HashMap<>();
                    headers.put("X-Content-Type-Options", "nosniff");
                    if (name.endsWith(".html")) headers.put("Content-Security-Policy",
                        "default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self' https:; img-src 'self' https: data:; media-src 'self' https: blob:; worker-src 'self' blob:; frame-src https://www.youtube-nocookie.com; frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'none'");
                    return new WebResourceResponse(type == null ? "application/octet-stream" : type, null, 200, "OK", headers, input);
                } catch (IOException ignored) { return missing(); }
            }
            // A television short of memory takes back the process that draws the page, and ends the
            // application with it unless it answers here: the page starts again, at once or when the
            // application comes back to the screen. Twice within a minute, Android does as it wants.
            @Override public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
                long now = SystemClock.elapsedRealtime();
                if (web == null || now - pageLost < 60000) return false;
                pageLost = now;
                invalidateInput();
                sourceVault.detach();
                nativePlayer.destroy();
                media.close();
                httpSources.close();
                files.abandon();
                fullscreen = null;
                exitFullscreen = null;
                frame.removeAllViews();
                web.destroy();
                web = null;
                if (shown) recreate();
                return true;
            }
        });
        web.setWebChromeClient(new WebChromeClient() {
            @Override public boolean onJsPrompt(WebView view, String url, String message, String value, JsPromptResult result) {
                boolean mediaCommand = MediaAccess.COMMAND.equals(message), updateCommand = UpdateAccess.COMMAND.equals(message);
                boolean playerCommand = NativePlayer.COMMAND.equals(message);
                boolean vaultCommand = SourceVaultAccess.COMMAND.equals(message);
                if (!mediaCommand && !updateCommand && !playerCommand && !vaultCommand && !HttpSourceAccess.COMMAND.equals(message))
                    return super.onJsPrompt(view, url, message, value, result);
                // Chromium supplies the origin/document that invoked prompt, including for a subframe.
                // Only the bundled index may call this, and its CSP permits only an external video frame.
                if (localIndex(url) && localIndex(view.getUrl())) {
                    if (mediaCommand) media.command(value, result);
                    else if (playerCommand) nativePlayer.command(value, result);
                    else if (updateCommand) updates.command(value, result);
                    else if (vaultCommand) sourceVault.command(value, result);
                    else httpSources.command(value, result);
                }
                else result.confirm("{\"ok\":false}");
                return true;
            }
            // Android draws a large play sign over a video that has no picture yet: the page has its own.
            @Override public Bitmap getDefaultVideoPoster() {
                return Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888);
            }
            @Override public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {
                // A second press must not give the first picker's result to a new request.
                if (view != web || !localIndex(view.getUrl())) {
                    callback.onReceiveValue(null);
                    return true;
                }
                int request = files.begin(callback);
                if (request < 0) return true;
                Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
                try { startActivityForResult(pick, request); }
                catch (ActivityNotFoundException | SecurityException e) { files.finish(null); }
                return true;
            }
            @Override public void onShowCustomView(View view, CustomViewCallback callback) {
                if (fullscreen != null || web == null) { callback.onCustomViewHidden(); return; }
                invalidateInput();
                fullscreen = view;
                exitFullscreen = callback;
                web.setVisibility(View.GONE);
                frame.addView(view, new FrameLayout.LayoutParams(-1, -1));
                view.requestFocus();
            }
            @Override public void onHideCustomView() { leaveFullscreen(); }
        });
        web.loadUrl(START + "?platform=androidtv");
    }
    private static boolean localIndex(String address) {
        if (address == null) return false;
        Uri url = Uri.parse(address);
        String path = url.getEncodedPath();
        return "https".equals(url.getScheme()) && HOST.equals(url.getEncodedAuthority()) &&
            (path == null || path.isEmpty() || "/".equals(path) || "/index.html".equals(path));
    }
    private static WebResourceResponse missing() {
        return new WebResourceResponse("text/plain", "UTF-8", 404, "Not Found", Collections.emptyMap(), null);
    }
    private void leaveFullscreen() {
        if (fullscreen == null) return;
        View old = fullscreen;
        WebChromeClient.CustomViewCallback callback = exitFullscreen;
        fullscreen = null;
        exitFullscreen = null;
        frame.removeView(old);
        web.setVisibility(View.VISIBLE);
        web.requestFocus();
        callback.onCustomViewHidden();
    }
    // A system picker may outlive its document or activity. Request codes use the low 16 bits.
    static final class FilePicker {
        private static int next = 42;
        private int request;
        private ValueCallback<Uri[]> callback;

        int begin(ValueCallback<Uri[]> result) {
            if (callback != null) { result.onReceiveValue(null); return -1; }
            callback = result;
            return request = next++ & 0xffff;
        }

        boolean pending(int code) { return callback != null && code == request; }
        void abandon() { callback = null; }
        void finish(Uri uri) {
            ValueCallback<Uri[]> result = callback;
            abandon();
            if (result != null) result.onReceiveValue(uri != null && "content".equals(uri.getScheme()) &&
                uri.getAuthority() != null && !uri.getAuthority().isEmpty() ? new Uri[]{uri} : null);
        }
    }
    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (files.pending(request)) {
            Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
            files.finish(uri);
        }
    }
    private void invalidateInput() {
        inputGeneration++;
        backPending = false;
    }
    @Override public void onBackPressed() {
        if (fullscreen != null) { leaveFullscreen(); return; }
        if (web == null) { finish(); return; }
        if (backPending || !shown || isFinishing()) return;
        backPending = true;
        final long sent = inputGeneration;
        final String address = web.getUrl();
        web.evaluateJavascript("(function(){if(!document.dispatchEvent(new Event('flux-remote-back',{cancelable:true})))return true;" +
            "var dialogs=document.querySelectorAll('dialog[open]'),d=dialogs[dialogs.length-1];" +
            "if(d){if(d.dispatchEvent(new Event('cancel',{cancelable:true})))d.close();return true}return false})()", closed -> {
            if (sent != inputGeneration) return;
            backPending = false;
            if ("true".equals(closed) || web == null || isFinishing() || !Objects.equals(address, web.getUrl())) return;
            if (web.canGoBack()) web.goBack();
            else finish();
        });
    }
    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        // Only extra keys delivered by Android are bridged. HOME, power, volume,
        // voice and other OS controls retain Android's normal handling.
        String remoteKey = extraRemoteKey(event.getKeyCode());
        if (remoteKey != null && fullscreen == null && web != null && localIndex(web.getUrl()) &&
            (event.getAction() == KeyEvent.ACTION_DOWN || event.getAction() == KeyEvent.ACTION_UP) &&
            !event.isCtrlPressed() && !event.isAltPressed() && !event.isMetaPressed() && !event.isShiftPressed()) {
            final KeyEvent original = new KeyEvent(event);
            final long sent = inputGeneration;
            String kind = event.getAction() == KeyEvent.ACTION_DOWN ? "keydown" : "keyup";
            String script = "(()=>{const t=document.activeElement||document.body;return !t.dispatchEvent(new KeyboardEvent('" + kind +
                "',{key:'" + remoteKey + "',bubbles:true,cancelable:true,repeat:" + (event.getRepeatCount() > 0) + "}))})()";
            web.evaluateJavascript(script, consumed -> {
                // An unassigned key keeps its original WebView/system behavior.
                if (sent == inputGeneration && web != null && shown && !isFinishing() && !"true".equals(consumed))
                    dispatchUnmappedRemoteKey(original);
            });
            return true;
        }
        // WebView consumes DPAD_CENTER on text fields before the page can open the TV keyboard.
        if (fullscreen == null && event.getKeyCode() == KeyEvent.KEYCODE_DPAD_CENTER)
            return super.dispatchKeyEvent(new KeyEvent(event.getDownTime(), event.getEventTime(), event.getAction(),
                KeyEvent.KEYCODE_ENTER, event.getRepeatCount(), event.getMetaState(), event.getDeviceId(),
                event.getScanCode(), event.getFlags(), event.getSource()));
        return super.dispatchKeyEvent(event);
    }
    private void dispatchUnmappedRemoteKey(KeyEvent event) { super.dispatchKeyEvent(event); }
    private static String extraRemoteKey(int key) {
        switch (key) {
            case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE: return "MediaPlayPause";
            case KeyEvent.KEYCODE_MEDIA_PLAY: return "MediaPlay";
            case KeyEvent.KEYCODE_MEDIA_PAUSE: return "MediaPause";
            case KeyEvent.KEYCODE_MEDIA_STOP: return "MediaStop";
            case KeyEvent.KEYCODE_MEDIA_NEXT: return "MediaTrackNext";
            case KeyEvent.KEYCODE_MEDIA_PREVIOUS: return "MediaTrackPrevious";
            case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD: return "MediaFastForward";
            case KeyEvent.KEYCODE_MEDIA_REWIND: return "MediaRewind";
            case KeyEvent.KEYCODE_PROG_RED: return "ColorF0Red";
            case KeyEvent.KEYCODE_PROG_GREEN: return "ColorF1Green";
            case KeyEvent.KEYCODE_PROG_YELLOW: return "ColorF2Yellow";
            case KeyEvent.KEYCODE_PROG_BLUE: return "ColorF3Blue";
            case KeyEvent.KEYCODE_INFO: return "Info";
            case KeyEvent.KEYCODE_GUIDE: return "Guide";
            case KeyEvent.KEYCODE_CHANNEL_UP: return "ChannelUp";
            case KeyEvent.KEYCODE_CHANNEL_DOWN: return "ChannelDown";
            default: return null;
        }
    }
    @Override protected void onPause() {
        super.onPause();
        shown = false;
        invalidateInput();
        nativePlayer.leave();
        if (web != null) web.onPause();
    }
    @Override protected void onResume() {
        super.onResume();
        shown = true;
        // Its page was taken back while another application was on the screen.
        if (web == null) { frame.post(this::recreate); return; }
        nativePlayer.resume();
        web.onResume();
        if (fullscreen == null && !web.hasFocus()) web.requestFocus();
        // A television leaves its applications open: coming back to Dock IPTV checks the kept
        // list of its source, as the page does for a return to the front (David, 7/12).
        if (localIndex(web.getUrl()))
            web.evaluateJavascript("document.dispatchEvent(new Event('visibilitychange'))", null);
    }
    @Override protected void onDestroy() {
        invalidateInput();
        sourceVault.detach();
        nativePlayer.destroy();
        media.close();
        httpSources.close();
        files.finish(null);
        leaveFullscreen();
        frame.removeAllViews();
        if (web != null) { web.destroy(); web = null; }
        super.onDestroy();
    }
}
