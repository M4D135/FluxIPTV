package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/** Run 'java -ea' after compiling this class with HttpSource. All provider responses stay in memory. */
public final class HttpSourceTest {
    private static final String PROVIDER = "http://provider.invalid:8123";
    private static int opened;
    private static String accepted;
    /** The list of a provider: titles and the addresses of their streams, on other hosts too, heavier than any manifest. */
    private static final byte[] TITLES;
    static {
        StringBuilder list = new StringBuilder("#EXTM3U\n");
        for (int n = 0; list.length() <= 3 * 1024 * 1024; n++)
            list.append("#EXTINF:-1 tvg-id=\"\" group-title=\"FR| ESSAI\",Chaîne ").append(n)
                .append("\nhttp://streams.invalid:8080/live/essai/essai/").append(n).append(".ts\n");
        TITLES = list.toString().getBytes(StandardCharsets.UTF_8);
    }

    private static final class Connection extends HttpURLConnection {
        final Map<String,String> headers = new HashMap<>();
        final byte[] body;
        Connection(URL url) {
            super(url);
            if (!"provider.invalid".equals(url.getHost()) || url.getPort() != 8123)
                throw new AssertionError("Reached an unapproved provider");
            opened++;
            String path = url.getPath();
            String data = "";
            responseCode = 200;
            if (path.equals("/entry")) { responseCode = 302; headers.put("Location", "/nested/list"); }
            else if (path.equals("/player_api.php")) { responseCode = 302; headers.put("Location", "/moved/player_api.php"); }
            else if (path.equals("/moved/player_api.php")) { responseCode = 521; headers.put("X-Dock-Redirect", "untrusted"); }
            else if (path.equals("/foreign")) { responseCode = 307; headers.put("Location", "http://other.invalid/private"); }
            else if (path.equals("/other-port")) { responseCode = 301; headers.put("Location", "http://provider.invalid:81/private"); }
            else if (path.equals("/loop")) { responseCode = 302; headers.put("Location", "loop"); }
            else if (path.equals("/nested/list")) {
                data = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key?k=1\"\n#EXT-X-MAP:URI=\"/init\"\n" +
                    "#EXTINF:8.0,URI=\"Bonus\"\n" +
                    "../variant/main.m3u8\n" + PROVIDER + "/media/s.ts?q=a%2Fb\n";
            } else if (path.equals("/bad.m3u8")) data = "#EXTM3U\nhttp://foreign.invalid/segment\n";
            else if (path.equals("/range")) {
                responseCode = 206; data = "1234";
                headers.put("Content-Range", "bytes 5-8/20"); headers.put("Accept-Ranges", "bytes");
            } else if (path.equals("/movie")) data = "media";
            else if (path.equals("/sleeve")) data = "picture";
            else if (!path.equals("/titles")) throw new AssertionError("Unexpected path");
            body = path.equals("/titles") ? TITLES : data.getBytes(StandardCharsets.UTF_8);
            headers.put("Content-Length", String.valueOf(body.length));
        }
        public void connect() {}
        public void disconnect() {}
        public boolean usingProxy() { return false; }
        public int getResponseCode() {
            if (url.getPath().equals("/range") && !"bytes=5-8".equals(getRequestProperty("Range")))
                throw new AssertionError("Missing range");
            if (getInstanceFollowRedirects()) throw new AssertionError("Unchecked redirect");
            // The provider is not told a browser is calling, nor what the page calls a list of titles.
            if (getRequestProperty("User-Agent") != null) throw new AssertionError("Browser identity forwarded");
            accepted = getRequestProperty("Accept");
            if (HttpSource.TITLE_LIST.equals(accepted)) throw new AssertionError("Title list marker forwarded");
            return responseCode;
        }
        public InputStream getInputStream() { return new ByteArrayInputStream(body); }
        public String getHeaderField(String key) { return headers.get(key); }
        public String getContentType() { return url.getPath().equals("/sleeve") ? "image/jpeg" : "application/octet-stream"; }
    }

    private static HttpSource.Response get(HttpSource source, String path) {
        return source.fetch(URI.create(source.proxy + path), "GET", Collections.emptyMap());
    }
    private static byte[] read(InputStream input) throws Exception {
        try (InputStream stream = input; ByteArrayOutputStream data = new ByteArrayOutputStream()) {
            byte[] chunk = new byte[512];
            for (int count; (count = stream.read(chunk)) != -1;) data.write(chunk, 0, count);
            return data.toByteArray();
        }
    }

    public static void main(String[] args) throws Exception {
        if (!HttpSourceTest.class.desiredAssertionStatus()) throw new AssertionError("Run with -ea");
        URL.setURLStreamHandlerFactory(protocol -> "http".equals(protocol) ? new URLStreamHandler() {
            protected URLConnection openConnection(URL url) { return new Connection(url); }
        } : null);
        HttpSource source = new HttpSource(URI.create(PROVIDER), "fixture");
        assert !source.accepts(URI.create("https://guessed.flux-source.invalid/media"));
        HttpSource.Response moved = get(source, "/player_api.php");
        assert moved.code == 521 && "HTTP".equals(moved.headers.get("X-Dock-Redirect"));
        assert moved.headers.get("Access-Control-Expose-Headers").contains("X-Dock-Redirect");
        assert !moved.headers.containsKey("Location");
        assert !get(source, "/moved/player_api.php").headers.containsKey("X-Dock-Redirect");
        HttpSource.Response list = get(source, "/entry");
        assert list.code == 200;
        String text = new String(read(list.body), StandardCharsets.UTF_8);
        for (String resource : new String[]{"/nested/key?k=1", "/init", "/variant/main.m3u8", "/media/s.ts?q=a%2Fb"})
            assert text.contains(source.proxy + resource) : resource;
        assert text.contains("#EXTINF:8.0,URI=\"Bonus\"\n") : "segment title treated as a resource";
        assert !text.contains(PROVIDER);
        assert get(source, "/foreign").code == 403 && get(source, "/other-port").code == 403;
        assert get(source, "/bad.m3u8").code == 421;
        int previous = opened;
        assert get(source, "/loop").code == 502 && opened - previous <= 7;
        HttpSource.Response range = source.fetch(URI.create(source.proxy + "/range"), "GET", Collections.singletonMap("Range", "bytes=5-8"));
        assert range.code == 206 && "bytes 5-8/20".equals(range.headers.get("Content-Range"));
        try (InputStream stream = range.webViewBody()) {
            assert stream.available() == 20 && stream.skip(5) == 5;
            for (int digit = '1'; digit <= '4'; digit++) assert stream.read() == digit;
            // WebView checks available() and reads again after reaching the end of a partial response.
            assert stream.read() == -1 && stream.available() == 0 && stream.read() == -1;
        }
        // The sleeve of a film may stay in the memory of the page while it is open; nothing else may be kept.
        assert "private, max-age=86400".equals(get(source, "/sleeve").headers.get("Cache-Control"));
        assert "no-store".equals(get(source, "/movie").headers.get("Cache-Control"));
        Map<String,String> browser = new HashMap<>();
        browser.put("User-Agent", "Mozilla/5.0 (Linux; Android 9; MIBOX4 Build/PI; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/120.0 Safari/537.36");
        browser.put("Accept", "*/*");
        assert source.fetch(URI.create(source.proxy + "/movie"), "GET", browser).code == 200 && "*/*".equals(accepted);
        // Asked as a list of titles, the list of a provider comes whole and untouched, addresses of other hosts included.
        browser.put("accept", HttpSource.TITLE_LIST);
        browser.remove("Accept");
        HttpSource.Response titles = source.fetch(URI.create(source.proxy + "/titles"), "GET", browser);
        assert titles.code == 200 && accepted == null && Arrays.equals(read(titles.body), TITLES) && TITLES.length > 3 * 1024 * 1024;
        // Asked as a player would, it is a manifest, and too large a one.
        assert get(source, "/titles").code >= 400;
        // A screen full of sleeves leaves the list, the guide and the player their own connections, and they have theirs.
        HttpSource busy = new HttpSource(URI.create(PROVIDER), "busy");
        Map<String,String> picture = Collections.singletonMap("Accept", "image/avif,image/webp,*/*;q=0.8");
        List<InputStream> sleeves = new ArrayList<>(), others = new ArrayList<>();
        for (int n = 0; n < 32; n++) sleeves.add(busy.fetch(URI.create(busy.proxy + "/sleeve"), "GET", picture).body);
        assert !sleeves.contains(null) && busy.fetch(URI.create(busy.proxy + "/sleeve"), "GET", picture).code == 503;
        for (int n = 0; n < 32; n++) others.add(get(busy, "/movie").body);
        assert !others.contains(null) && get(busy, "/movie").code == 503;
        sleeves.remove(0).close();
        others.remove(0).close();
        assert busy.fetch(URI.create(busy.proxy + "/sleeve"), "GET", picture).code == 200 && get(busy, "/movie").code == 200;
        for (InputStream stream : sleeves) stream.close();
        for (InputStream stream : others) stream.close();
        previous = opened;
        assert source.fetch(URI.create(source.proxy + "/movie"), "GET", Collections.singletonMap("Origin","https://foreign.invalid")).code == 403;
        assert source.fetch(URI.create(source.proxy + "/movie"), "POST", Collections.emptyMap()).code == 405;
        assert opened == previous;
        source.close();
        assert get(source, "/movie").code >= 400;
        System.out.println("PASS: HLS after redirect, absolute and relative segments and keys, bounded redirects, host and port isolation, byte ranges, no browser identity, whole lists of titles, sleeves apart, request origin and revocation");
    }
}
