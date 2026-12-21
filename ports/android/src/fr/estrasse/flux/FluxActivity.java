package fr.estrasse.flux;

import android.app.Activity;
import android.content.Intent;
import android.content.ActivityNotFoundException;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Log;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.webkit.*;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.*;
import java.util.*;

public final class FluxActivity extends Activity {
    private static final String HOST = "appassets.androidplatform.net";
    private static final String START = "https://" + HOST + "/index.html";
    private static final int PICK_LIST = 42;
    private static final String MANUAL_RENDERER_RETRY = "manual-renderer-retry";
    private static final RendererRecovery rendererRecovery = new RendererRecovery();
    private boolean manualRendererRetry, restartPosted;
    private WebView web;
    private FrameLayout frame;
    private View fullscreen;
    private WebChromeClient.CustomViewCallback exitFullscreen;
    private ValueCallback<Uri[]> files;
    private boolean shown;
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
        manualRendererRetry = state != null && state.getBoolean(MANUAL_RENDERER_RETRY);
        if (manualRendererRetry) {
            showRendererRecovery();
            return;
        }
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
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) {
                if (!req.isForMainFrame()) return false;
                Uri url = req.getUrl();
                if ("https".equals(url.getScheme()) && HOST.equals(url.getEncodedAuthority())) return false;
                if (req.hasGesture() && "https".equals(url.getScheme()) && "flux.estrasse.fr".equals(url.getEncodedAuthority())) {
                    try { startActivity(new Intent(Intent.ACTION_VIEW, url)); } catch (ActivityNotFoundException ignored) {}
                }
                return true;
            }
            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest req) {
                Uri url = req.getUrl();
                if ("http".equalsIgnoreCase(url.getScheme())) return missing();
                if (url.getHost() != null && url.getHost().toLowerCase(Locale.ROOT).endsWith(MediaSource.SUFFIX))
                    return media.intercept(req);
                if (url.getHost() != null && url.getHost().toLowerCase(Locale.ROOT).endsWith(HttpSource.SUFFIX))
                    return httpSources.intercept(req);
                if (!HOST.equals(url.getHost())) return null;
                if (!"https".equals(url.getScheme()) || !HOST.equals(url.getEncodedAuthority()) || !"GET".equals(req.getMethod()))
                    return missing();
                String path = url.getPath();
                if (path == null || !path.startsWith("/") || path.contains("\\") || Arrays.asList(path.split("/")).contains("..")) return missing();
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
            // Android may kill the renderer under memory pressure. Returning false on the second
            // loss also kills this app, allowing a TV launcher to reopen it and reload the source
            // again. Always handle the loss; cap automatic recovery independently of cleanup.
            @Override public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
                if (view != web) return true; // Already detached by this activity.
                manualRendererRetry = !rendererRecovery.allowAutomatic(SystemClock.elapsedRealtime());
                Log.w("DockIPTV", "WebView renderer lost: " + (detail.didCrash() ? "crash" : "system")
                    + (manualRendererRetry ? "; manual retry" : "; one automatic recovery"));
                nativePlayer.destroy();
                nativePlayer = null;
                fullscreen = null;
                exitFullscreen = null;
                files = null;
                web = null;
                frame.removeAllViews();
                view.destroy();
                if (manualRendererRetry) showRendererRecovery();
                else if (shown) restartRenderer();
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
                if (files != null) files.onReceiveValue(null);
                files = callback;
                Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
                try { startActivityForResult(pick, PICK_LIST); }
                catch (ActivityNotFoundException e) { files.onReceiveValue(null); files = null; }
                return true;
            }
            @Override public void onShowCustomView(View view, CustomViewCallback callback) {
                if (fullscreen != null) { callback.onCustomViewHidden(); return; }
                fullscreen = view;
                exitFullscreen = callback;
                web.setVisibility(View.GONE);
                frame.addView(view, new FrameLayout.LayoutParams(-1, -1));
            }
            @Override public void onHideCustomView() { leaveFullscreen(); }
        });
        web.loadUrl(START + "?platform=androidtv");
    }
    private void restartRenderer() {
        if (restartPosted || isFinishing() || isDestroyed()) return;
        restartPosted = true;
        frame.post(() -> {
            restartPosted = false;
            if (shown && web == null && !manualRendererRetry && !isFinishing() && !isDestroyed()) recreate();
        });
    }
    private void showRendererRecovery() {
        String language = getResources().getConfiguration().getLocales().get(0).getLanguage();
        String explanation, retryText;
        switch (language) {
            case "fr":
                explanation = "L’affichage s’est arrêté deux fois. Le chargement automatique est suspendu. Les données enregistrées ne sont pas effacées.";
                retryText = "Réessayer";
                break;
            case "es":
                explanation = "La pantalla se ha detenido dos veces. Se ha pausado la carga automática. No se borran los datos guardados.";
                retryText = "Reintentar";
                break;
            default:
                explanation = "The display stopped twice. Automatic loading is paused. Saved data is not deleted.";
                retryText = "Try again";
        }
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setGravity(Gravity.CENTER);
        int padding = Math.round(32 * getResources().getDisplayMetrics().density);
        panel.setPadding(padding, padding, padding, padding);
        TextView message = new TextView(this);
        message.setTextColor(Color.WHITE);
        message.setTextSize(20);
        message.setGravity(Gravity.CENTER);
        message.setText(explanation);
        panel.addView(message);
        Button retry = new Button(this);
        retry.setText(retryText);
        retry.setOnClickListener(v -> {
            retry.setEnabled(false);
            manualRendererRetry = false;
            restartRenderer();
        });
        panel.addView(retry);
        frame.addView(panel, new FrameLayout.LayoutParams(-1, -1));
        retry.requestFocus();
    }
    @Override protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putBoolean(MANUAL_RENDERER_RETRY, manualRendererRetry);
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
        frame.removeView(fullscreen);
        fullscreen = null;
        web.setVisibility(View.VISIBLE);
        exitFullscreen.onCustomViewHidden();
        exitFullscreen = null;
    }
    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == PICK_LIST && files != null) {
            Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
            files.onReceiveValue(uri != null && "content".equals(uri.getScheme()) ? new Uri[]{uri} : null);
            files = null;
        }
    }
    @Override public void onBackPressed() {
        if (fullscreen != null) { leaveFullscreen(); return; }
        if (web == null) { finish(); return; }
        web.evaluateJavascript("(()=>{if(!document.dispatchEvent(new Event('flux-remote-back',{cancelable:true})))return true;const d=[...document.querySelectorAll('dialog[open]')].pop();if(d){d.close();return true}return false})()", closed -> {
            if ("true".equals(closed)) return;
            if (web != null && web.canGoBack()) web.goBack();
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
            String kind = event.getAction() == KeyEvent.ACTION_DOWN ? "keydown" : "keyup";
            String script = "(()=>{const t=document.activeElement||document.body;return !t.dispatchEvent(new KeyboardEvent('" + kind +
                "',{key:'" + remoteKey + "',bubbles:true,cancelable:true,repeat:" + (event.getRepeatCount() > 0) + "}))})()";
            web.evaluateJavascript(script, consumed -> {
                // An unassigned key keeps its original WebView/system behavior.
                if (!"true".equals(consumed)) dispatchUnmappedRemoteKey(original);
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
        if (nativePlayer != null) nativePlayer.leave();
        if (web != null) web.onPause();
    }
    @Override protected void onResume() {
        super.onResume();
        shown = true;
        // Its page was taken back while another application was on the screen.
        if (web == null) {
            if (!manualRendererRetry) restartRenderer();
            return;
        }
        web.onResume();
        // A television leaves its applications open: coming back to Dock IPTV checks the kept
        // list of its source, as the page does for a return to the front (David, 7/12).
        if (localIndex(web.getUrl()))
            web.evaluateJavascript("document.dispatchEvent(new Event('visibilitychange'))", null);
    }
    @Override protected void onDestroy() {
        if (nativePlayer != null) nativePlayer.destroy();
        if (media != null) media.close();
        if (httpSources != null) httpSources.close();
        if (files != null) files.onReceiveValue(null);
        frame.removeAllViews();
        if (web != null) web.destroy();
        super.onDestroy();
    }
}
