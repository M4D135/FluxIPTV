package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/** Run 'java -ea' after compiling this class with HttpSource. All provider responses stay in memory. */
public final class HttpSourceTest {
    private static final String PROVIDER = "http://provider.invalid:8123";
    private static int opened;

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
            else if (path.equals("/foreign")) { responseCode = 307; headers.put("Location", "http://other.invalid/private"); }
            else if (path.equals("/other-port")) { responseCode = 301; headers.put("Location", "http://provider.invalid:81/private"); }
            else if (path.equals("/loop")) { responseCode = 302; headers.put("Location", "loop"); }
            else if (path.equals("/nested/list")) {
                data = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key?k=1\"\n#EXT-X-MAP:URI=\"/init\"\n" +
                    "../variant/main.m3u8\n" + PROVIDER + "/media/s.ts?q=a%2Fb\n";
            } else if (path.equals("/bad.m3u8")) data = "#EXTM3U\nhttp://foreign.invalid/segment\n";
            else if (path.equals("/range")) {
                responseCode = 206; data = "1234";
                headers.put("Content-Range", "bytes 5-8/20"); headers.put("Accept-Ranges", "bytes");
            } else if (path.equals("/movie")) data = "media";
            else throw new AssertionError("Unexpected path");
            body = data.getBytes(StandardCharsets.UTF_8);
            headers.put("Content-Length", String.valueOf(body.length));
        }
        public void connect() {}
        public void disconnect() {}
        public boolean usingProxy() { return false; }
        public int getResponseCode() {
            if (url.getPath().equals("/range") && !"bytes=5-8".equals(getRequestProperty("Range")))
                throw new AssertionError("Missing range");
            if (getInstanceFollowRedirects()) throw new AssertionError("Unchecked redirect");
            return responseCode;
        }
        public InputStream getInputStream() { return new ByteArrayInputStream(body); }
        public String getHeaderField(String key) { return headers.get(key); }
        public String getContentType() { return "application/octet-stream"; }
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
        assert !text.contains(PROVIDER);
        assert get(source, "/foreign").code == 403 && get(source, "/other-port").code == 403;
        assert get(source, "/bad.m3u8").code >= 400;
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
        previous = opened;
        assert source.fetch(URI.create(source.proxy + "/movie"), "GET", Collections.singletonMap("Origin","https://foreign.invalid")).code == 403;
        assert source.fetch(URI.create(source.proxy + "/movie"), "POST", Collections.emptyMap()).code == 405;
        assert opened == previous;
        source.close();
        assert get(source, "/movie").code >= 400;
        System.out.println("PASS: HLS after redirect, absolute and relative segments and keys, bounded redirects, host and port isolation, byte ranges, request origin and revocation");
    }
}
