package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/** Run 'java -ea' after compiling this class with HttpSource. All images stay in memory. */
public final class HttpSourceImageTest {
    /** Both addresses are literals: no name is resolved, and no answer leaves the machine. */
    private static final String PUBLIC = "http://93.184.216.34:8123";
    private static final String LOCAL = "http://192.168.1.10:8080";
    private static int opened;
    private static String accepted, userAgent, cookie;

    private static final class Connection extends HttpURLConnection {
        final Map<String,String> headers = new HashMap<>();
        final byte[] body;
        Connection(URL url) {
            super(url);
            opened++;
            String path = url.getPath();
            int code = 200;
            String data;
            String type = "image/png";
            if (path.equals("/redirect")) { code = 302; data = ""; headers.put("Location", "/moved.png"); }
            else if (path.equals("/moved.png")) data = "picture";
            else if (path.equals("/to-private")) { code = 302; data = ""; headers.put("Location", "http://127.0.0.1:9/x.png"); }
            else if (path.equals("/html")) { type = "text/html"; data = "<html>"; }
            else if (path.equals("/huge")) { data = ""; headers.put("Content-Length", String.valueOf(9 * 1024 * 1024)); }
            else if (path.equals("/unknown")) data = "";
            else data = "img:" + path;
            responseCode = code;
            body = data.getBytes(StandardCharsets.UTF_8);
            headers.put("Content-Type", type);
            if (!path.equals("/unknown") && !headers.containsKey("Content-Length") && code == 200)
                headers.put("Content-Length", String.valueOf(body.length));
        }
        public void connect() {}
        public void disconnect() {}
        public boolean usingProxy() { return false; }
        public int getResponseCode() {
            if (getInstanceFollowRedirects()) throw new AssertionError("Unchecked redirect");
            // An image is asked of the host as an image: no identity of the page, no cookie, travels with it.
            userAgent = getRequestProperty("User-Agent");
            cookie = getRequestProperty("Cookie");
            accepted = getRequestProperty("Accept");
            return responseCode;
        }
        public InputStream getInputStream() {
            if (url.getPath().equals("/unknown")) return new InputStream() {
                public int read() { return 1; }
                public int read(byte[] b, int off, int len) { return len; }
            };
            return new ByteArrayInputStream(body);
        }
        public InputStream getErrorStream() { return null; }
        public String getHeaderField(String key) { return headers.get(key); }
        public String getContentType() { return headers.get("Content-Type"); }
    }

    private static HttpSource.Response relay(HttpSource source, String target, String method) {
        try {
            return source.fetch(URI.create(source.proxy + "/__flux-image/" + URLEncoder.encode(target, "UTF-8")),
                method, Collections.emptyMap());
        } catch (Exception e) { throw new AssertionError(e); }
    }
    private static byte[] read(InputStream input) throws Exception {
        try (InputStream stream = input; ByteArrayOutputStream data = new ByteArrayOutputStream()) {
            byte[] chunk = new byte[512];
            for (int count; (count = stream.read(chunk)) != -1;) data.write(chunk, 0, count);
            return data.toByteArray();
        }
    }

    public static void main(String[] args) throws Exception {
        if (!HttpSourceImageTest.class.desiredAssertionStatus()) throw new AssertionError("Run with -ea");
        URL.setURLStreamHandlerFactory(protocol -> "http".equals(protocol) ? new URLStreamHandler() {
            protected URLConnection openConnection(URL url) { return new Connection(url); }
            protected URLConnection openConnection(URL url, Proxy proxy) { return new Connection(url); }
        } : null);
        // A playback session only grants its own movie and its HLS dependencies.
        MediaSource film = new MediaSource(URI.create(PUBLIC + "/movie"), false, (s,o,l,d) -> false, MediaSource.SYSTEM);
        assert relay(film, "http://93.184.216.34/logo.png", "GET").code == 403;
        assert opened == 0;
        // A public provider: the relay serves an image of its own origin, and asks it as an image.
        HttpSource source = new HttpSource(URI.create(PUBLIC), "fixture");
        HttpSource.Response logo = relay(source, "http://93.184.216.34/logo.png", "GET");
        assert logo.code == 200 && "image/png".equals(logo.type);
        assert "private, max-age=86400".equals(logo.headers.get("Cache-Control"));
        assert Arrays.equals(read(logo.body), "img:/logo.png".getBytes(StandardCharsets.UTF_8));
        assert "image/*".equals(accepted) && userAgent == null && cookie == null;
        // The answer is followed as far as it leads, and refused when it stops being an image.
        assert relay(source, "http://93.184.216.34/redirect", "GET").code == 200;
        assert relay(source, "http://93.184.216.34/html", "GET").code == 403;
        // A private or local address is never reached, whatever its name, and no connection is opened for it.
        int previous = opened;
        for (String target : new String[]{"http://127.0.0.1:9/x.png", "http://192.168.50.4/x.png",
                                          "http://169.254.1.1/x.png", "http://10.0.0.5/x.png",
                                          "http://100.64.1.2/logo", "http://224.0.0.2/logo"})
            assert relay(source, target, "GET").code == 403;
        assert opened == previous;
        // So is a redirect to one, an https target which needs no relay, a target carrying an identity,
        // and a target that is not an address.
        assert relay(source, "http://93.184.216.34/to-private", "GET").code == 403;
        assert relay(source, "https://93.184.216.34/logo.png", "GET").code == 403;
        assert relay(source, "http://u:p@93.184.216.34/logo.png", "GET").code == 403;
        assert relay(source, "not-an-address", "GET").code == 403;
        // A method other than GET and HEAD never reaches the relay.
        assert relay(source, "http://93.184.216.34/logo.png", "POST").code == 405;
        // An answer over the cap is refused, head or not, before its body is read.
        assert relay(source, "http://93.184.216.34/huge", "GET").code == 502;
        assert relay(source, "http://93.184.216.34/huge", "HEAD").code == 502;
        // Artwork on the provider's own port uses the ordinary route.
        Map<String,String> picture = Collections.singletonMap("Accept", "image/avif,image/*");
        assert source.fetch(URI.create(source.proxy + "/huge"), "GET", picture).code == 502;
        for (InputStream input : new InputStream[]{
            source.fetch(URI.create(source.proxy + "/unknown"), "GET", picture).body,
            relay(source, "http://93.184.216.34/unknown", "GET").body}) {
            try (InputStream stream = input) {
                byte[] chunk = new byte[8192];
                for (int i = 0; i < 1024; i++) assert stream.read(chunk) == chunk.length;
                try { stream.read(); assert false : "unbounded image"; } catch (IOException expected) {}
            }
        }
        // HEAD carries the answer's length without a body.
        HttpSource.Response head = relay(source, "http://93.184.216.34/logo.png", "HEAD");
        assert head.code == 200 && head.body == null && "13".equals(head.headers.get("Content-Length"));
        // A provider on a local network may point its images at other local hosts (David's box),
        // and the relay then trusts the network the provider itself lives on.
        HttpSource local = new HttpSource(URI.create(LOCAL), "fixture-local");
        HttpSource.Response neighbour = relay(local, "http://10.0.0.5/logo.png", "GET");
        assert neighbour.code == 200 && Arrays.equals(read(neighbour.body), "img:/logo.png".getBytes(StandardCharsets.UTF_8));
        assert relay(local, "http://127.0.0.1:9/x.png", "GET").code == 200;
        InputStream pending = relay(local, "http://10.0.0.5/logo.png", "GET").body;
        local.close();
        assert pending.read() == -1;
        pending.close();
        System.out.println("PASS: image relay of other http origins, asked as an image, non-images and oversized answers refused, private and local addresses refused unless the provider is one, bounded redirects, no identity or cookie, HEAD without a body");
    }
}
