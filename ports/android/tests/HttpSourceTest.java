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

    private static class Connection extends HttpURLConnection {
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
            else if (path.equals("/foreign")) { responseCode = 307; headers.put("Location", "http://other.invalid/private"); }
            else if (path.equals("/other-port")) { responseCode = 301; headers.put("Location", "http://provider.invalid:81/private"); }
            else if (path.equals("/loop")) { responseCode = 302; headers.put("Location", "loop"); }
            else if (path.equals("/nested/list")) {
                data = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key?k=1\"\n#EXT-X-MAP:URI=\"/init\"\n" +
                    "#EXTINF:8.0,URI=\"Bonus\"\n" +
                    "../variant/main.m3u8\n" + PROVIDER + "/media/s.ts?q=a%2Fb\n";
            } else if (path.equals("/bad.m3u8")) data = "#EXTM3U\nhttp://foreign.invalid/segment\n";
            else if (path.equals("/bom") || path.equals("/bom.m3u8"))
                data = "\ufeff#EXTM3U\r#EXT-X-MAP:URI=\"init\"\rclip.ts\r";
            else if (path.equals("/stream.m3u8")) data = "G\u0000\u0010raw-ts";
            else if (path.equals("/blank.m3u8")) data = "#EXTM3U\n" + new String(new char[700000]).replace('\0', '\n') + "clip.ts";
            else if (path.equals("/range")) {
                responseCode = 206; data = "1234";
                headers.put("Content-Range", "bytes 5-8/20"); headers.put("Accept-Ranges", "bytes");
            } else if (path.equals("/movie")) data = "media";
            else if (path.equals("/sleeve")) data = "picture";
            else if (path.equals("/compressed")) {
                try {
                    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                    try (OutputStream zipped = new java.util.zip.GZIPOutputStream(bytes)) {
                        zipped.write("#EXTM3U\nclip.ts\n".getBytes(StandardCharsets.UTF_8));
                    }
                    headers.put("Content-Encoding", "GZip");
                    body = bytes.toByteArray();
                    headers.put("Content-Length", String.valueOf(body.length));
                    return;
                } catch (IOException impossible) { throw new AssertionError(impossible); }
            } else if (!path.equals("/titles")) throw new AssertionError("Unexpected path");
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
        HttpSource.Response list = get(source, "/entry");
        assert list.code == 200;
        String text = new String(read(list.body), StandardCharsets.UTF_8);
        for (String resource : new String[]{"/nested/key?k=1", "/init", "/variant/main.m3u8", "/media/s.ts?q=a%2Fb"})
            assert text.contains(source.proxy + resource) : resource;
        assert text.contains("#EXTINF:8.0,URI=\"Bonus\"\n") : "segment title treated as a resource";
        assert !text.contains(PROVIDER);
        assert get(source, "/foreign").code == 403 && get(source, "/other-port").code == 403;
        assert get(source, "/bad.m3u8").code == 421;
        for (String path : new String[]{"/bom", "/bom.m3u8"}) {
            String decoded = new String(read(get(source, path).body), StandardCharsets.UTF_8);
            assert decoded.equals("#EXTM3U\n#EXT-X-MAP:URI=\"" + source.proxy + "/init\"\n" + source.proxy + "/clip.ts\n");
        }
        assert new String(read(get(source, "/blank.m3u8").body), StandardCharsets.UTF_8).endsWith(source.proxy + "/clip.ts\n");
        HttpSource.Response direct = get(source, "/stream.m3u8");
        assert direct.code == 200 && Arrays.equals(read(direct.body), "G\u0000\u0010raw-ts".getBytes(StandardCharsets.UTF_8));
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
        // A shifted 206 would make WebView read the wrong part of the movie.
        for (String partial : new String[]{null, "bytes 7-10/20", "bytes 5-9/20", "bytes 5-8/8",
                "bytes 5-4/20", "bytes 5-7/20", "bytes 5-8/2000000000000000000000000", "bytes 5-8/20"}) {
            HttpSource video = new HttpSource(URI.create(PROVIDER), "video") {
                @Override HttpURLConnection connect(URI url, boolean parentHTTPS) throws IOException {
                    Connection reply = new Connection(url.toURL());
                    reply.headers.put("Content-Range", partial);
                    return reply;
                }
            };
            boolean valid = "bytes 5-8/20".equals(partial);
            HttpSource.Response part = video.fetch(URI.create(video.proxy + "/range"), "GET", Collections.singletonMap("range", "bytes=5-8"));
            assert part.code == (valid ? 206 : 502) : partial;
            if (valid) part.body.close();
            else assert part.body == null;
        }
        HttpSource.Response tail = new HttpSource.Response(206, "video/mp4");
        tail.headers.put("Content-Range", "bytes 3000000000-3000000003/3000000004");
        assert tail.matchesRange("bytes=-4") && tail.matchesRange("bytes=3000000000-");
        assert !tail.matchesRange("bytes=-5") && !tail.matchesRange("bytes=3000000000-3000000002");
        tail.headers.put("Content-Range", "bytes 3000000000-3000000003/*");
        assert tail.matchesRange("bytes=3000000000-") && !tail.matchesRange("bytes=-4");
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
        // Some providers ignore Accept-Encoding: identity.
        HttpSource.Response zipped = source.fetch(URI.create(source.proxy + "/compressed"), "GET", browser);
        assert "#EXTM3U\nclip.ts\n".equals(new String(read(zipped.body), StandardCharsets.UTF_8));
        assert !zipped.headers.containsKey("Content-Length");
        HttpSource.Response manifest = get(source, "/compressed");
        assert new String(read(manifest.body), StandardCharsets.UTF_8).equals("#EXTM3U\n" + source.proxy + "/clip.ts\n");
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
        // WebView can release completed requests later than it starts the next grid.
        HttpSource grid = new HttpSource(URI.create(PROVIDER), "grid");
        List<InputStream> completed = new ArrayList<>();
        for (int n = 0; n < 65; n++) {
            HttpSource.Response response = grid.fetch(URI.create(grid.proxy + "/sleeve"), "GET", picture);
            assert response.code == 200 : "completed cover retained at " + n;
            InputStream body = response.body;
            if (n % 2 == 0) while (body.read() != -1) {}
            else while (body.read(new byte[64]) != -1) {}
            assert body.available() == 0 && body.read() == -1;
            completed.add(body);
        }
        for (InputStream body : completed) body.close();
        HttpSource cuts = new HttpSource(URI.create(PROVIDER), "cuts") {
            @Override HttpURLConnection connect(URI url, boolean parentHTTPS) throws IOException {
                return new Connection(url.toURL()) {
                    public InputStream getInputStream() {
                        return new InputStream() {
                            public int read() throws IOException { throw new IOException("cut"); }
                        };
                    }
                };
            }
        };
        for (int n = 0; n < 33; n++) {
            HttpSource.Response response = cuts.fetch(URI.create(cuts.proxy + "/sleeve"), "GET", picture);
            assert response.code == 200 : "broken cover retained";
            try { response.body.read(); assert false; } catch (IOException expected) {}
        }
        previous = opened;
        assert source.fetch(URI.create(source.proxy + "/movie"), "GET", Collections.singletonMap("Origin","https://foreign.invalid")).code == 403;
        assert source.fetch(URI.create(source.proxy + "/movie"), "POST", Collections.emptyMap()).code == 405;
        assert opened == previous;
        InputStream buffered = get(source, "/movie").body;
        InputStream manifestBody = get(source, "/entry").body;
        assert manifestBody.read() == '#';
        assert buffered.read() == 'm';
        source.close();
        assert buffered.read() == -1 && buffered.available() == 0;
        assert manifestBody.available() == 0 && manifestBody.skip(3) == 0;
        assert manifestBody.read(new byte[8]) == -1 && manifestBody.read() == -1;
        manifestBody.close();
        buffered.close();
        assert get(source, "/movie").code >= 400;
        HttpSource revoked = new HttpSource(URI.create(PROVIDER), "revoked") {
            @Override HttpURLConnection connect(URI url, boolean parentHTTPS) throws IOException {
                HttpSource source = this;
                return new Connection(url.toURL()) {
                    public int getResponseCode() { source.close(); return 200; }
                };
            }
        };
        assert get(revoked, "/movie").code == 403;
        // A permission change during connection or a late disconnect must not escape the callback.
        HttpSource unavailable = new HttpSource(URI.create(PROVIDER), "unavailable") {
            @Override HttpURLConnection connect(URI url, boolean parentHTTPS) throws IOException {
                if (url.getPath().equals("/denied")) throw new SecurityException();
                return new Connection(url.toURL()) {
                    public int getResponseCode() {
                        if ("HEAD".equals(getRequestMethod())) throw new IllegalStateException("closed during request");
                        return super.getResponseCode();
                    }
                    public void disconnect() { throw new IllegalStateException("already closed"); }
                };
            }
        };
        assert get(unavailable, "/denied").code == 403;
        assert unavailable.fetch(URI.create(unavailable.proxy + "/movie"), "HEAD", Collections.emptyMap()).code == 502;
        assert Arrays.equals(read(get(unavailable, "/movie").body), "media".getBytes(StandardCharsets.UTF_8));
        assert get(unavailable, "/entry").code == 200;
        HttpSource terminated = new HttpSource(URI.create(PROVIDER), "terminated") {
            @Override HttpURLConnection connect(URI url, boolean parentHTTPS) throws IOException {
                return new Connection(url.toURL()) {
                    public InputStream getInputStream() {
                        return new InputStream() {
                            public int read() { throw new IllegalStateException("closed during read"); }
                            public void close() { throw new SecurityException(); }
                        };
                    }
                };
            }
        };
        for (int n = 0; n < 34; n++) {
            InputStream body = get(terminated, "/sleeve").body;
            try {
                if (n % 2 == 0) body.read(); else body.read(new byte[8]);
                assert false;
            } catch (IOException expected) { assert body.read() == -1; }
        }
        System.out.println("PASS: HLS after redirect, absolute and relative segments and keys, bounded redirects, host and port isolation, byte ranges, no browser identity, whole lists of titles, sleeves apart, request origin and revocation");
    }
}
