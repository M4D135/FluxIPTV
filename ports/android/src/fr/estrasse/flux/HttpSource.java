package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.GZIPInputStream;

/** One authorized provider. The WebView sees a private HTTPS hostname, including inside HLS playlists. */
class HttpSource implements Closeable {
    static final String SUFFIX = ".flux-source.invalid";
    static final String APP = "https://appassets.androidplatform.net";
    private static final Pattern HLS_URI = Pattern.compile("([,:]\\s*(?:URI|SERVER-URI|X-ASSET-URI|X-ASSET-LIST)=\")([^\"]*)(\")");
    private static final int MAX_PLAYLIST = 2 * 1024 * 1024;
    static final int MAX_URL = 32768;
    /** What the page accepts when it reads a list of titles: the M3U of a provider, which no player follows. */
    static final String TITLE_LIST = "application/x-flux-title-list";
    /** The image relay of another http origin: https://<proxy>/__flux-image/<encoded target>. */
    private static final String IMAGE_PREFIX = "/__flux-image/";
    /** A logo, a poster or a thumbnail never needs more than this; an answer over it is refused. */
    private static final int MAX_IMAGE = 8 * 1024 * 1024;
    final URI origin;
    final String token, proxy;
    /** At most 32 sleeves and logos at once, and 32 of anything else: a screen full of sleeves that a
        provider is slow to give turned its list away, which was then said not to have answered. */
    private final Set<HttpURLConnection> connections = new HashSet<>(), pictures = new HashSet<>();
    private volatile boolean closed;

    HttpSource(URI origin, String token) {
        this(origin, token, SUFFIX);
    }

    HttpSource(URI origin, String token, String suffix) {
        this.origin = origin;
        this.token = token;
        proxy = "https://" + token + suffix;
    }

    static URI originOf(URI url) {
        if (!"http".equalsIgnoreCase(url.getScheme()) || url.getHost() == null ||
            url.getRawUserInfo() != null || url.getPort() == 0 || url.getPort() > 65535)
            throw new IllegalArgumentException("Invalid provider origin");
        try {
            int port = url.getPort() == 80 ? -1 : url.getPort();
            return new URI("http", null, url.getHost().toLowerCase(Locale.ROOT), port, null, null, null);
        } catch (URISyntaxException e) { throw new IllegalArgumentException(e); }
    }

    boolean accepts(URI url) {
        return "https".equals(url.getScheme()) && proxy.equals("https://" + url.getRawAuthority());
    }

    static String pathAndQuery(URI url) {
        String path = url.getRawPath();
        return (path == null || path.isEmpty() ? "/" : path) + (url.getRawQuery() == null ? "" : "?" + url.getRawQuery());
    }

    static class Forbidden extends IOException {}

    private static boolean gzip(HttpURLConnection connection) {
        String encoding = connection.getHeaderField("Content-Encoding");
        return encoding != null && "gzip".equalsIgnoreCase(encoding.trim());
    }

    /** A playlist that names another provider. The relay does not chase a second provider, but
        this is not an unreachable provider either: fetch answers it a code of its own, so the
        page can tell the two apart instead of blaming the browser (audit of 0.9.61, finding 3). */
    static final class OtherProvider extends IllegalArgumentException {
        OtherProvider(String message) { super(message); }
    }

    static final class Resource {
        final URI url;
        final boolean parentHTTPS;
        Resource(URI url, boolean parentHTTPS) { this.url = url; this.parentHTTPS = parentHTTPS; }
    }

    Resource resource(URI requested) throws Forbidden {
        return new Resource(URI.create(origin + pathAndQuery(requested)), false);
    }

    HttpURLConnection connect(URI url, boolean parentHTTPS) throws IOException {
        if (!origin.equals(originOf(url))) throw new Forbidden();
        return (HttpURLConnection) url.toURL().openConnection();
    }

    static URI resolve(URI base, String reference) {
        // Check before escaping spaces, resolving and converting a malformed line to ASCII.
        if (reference.length() > MAX_URL) throw new IllegalArgumentException("Oversized URL");
        String value = reference.trim().replace(" ", "%20");
        if (value.startsWith("?")) return URI.create(base.getScheme() + "://" + base.getRawAuthority() + base.getRawPath() + value);
        return base.resolve(value);
    }

    /** Only the provider relay may fetch lists of titles and third-party artwork. */
    boolean isProvider() { return true; }

    static final class Response {
        private static final Pattern RANGE = Pattern.compile("bytes=(\\d*)-(\\d*)", Pattern.CASE_INSENSITIVE);
        private static final Pattern PART = Pattern.compile("bytes (\\d+)-(\\d+)/(\\d+|\\*)", Pattern.CASE_INSENSITIVE);
        final int code;
        final String type;
        final Map<String,String> headers = new HashMap<>();
        InputStream body;
        private long first, total;

        boolean matchesRange(String request) {
            String range = headers.get("Content-Range");
            if (range == null) return false;
            Matcher parsed = PART.matcher(range.trim());
            if (!parsed.matches()) return false;
            try {
                first = Long.parseLong(parsed.group(1));
                long end = Long.parseLong(parsed.group(2));
                total = "*".equals(parsed.group(3)) ? -1 : Long.parseLong(parsed.group(3));
                if (end < first || (total >= 0 && end >= total)) return false;
                String length = headers.get("Content-Length");
                if (length != null && Long.parseLong(length.trim()) != end - first + 1) return false;
                if (request == null) return first == 0;
                Matcher asked = RANGE.matcher(request.trim());
                if (!asked.matches()) return false;
                if (asked.group(1).isEmpty())
                    return total > 0 && end == total - 1 && first == Math.max(0, total - Long.parseLong(asked.group(2)));
                return first == Long.parseLong(asked.group(1)) &&
                    (asked.group(2).isEmpty() || end <= Long.parseLong(asked.group(2)));
            } catch (NumberFormatException invalid) { return false; }
        }

        InputStream webViewBody() {
            if (body == null || code != 206) return body;
            // WebView's InputStreamReader seeks the original request's range even when the
            // provider has already supplied a 206. Advertise the file size for that first
            // seek and acknowledge its skipped prefix without fetching or discarding it.
            final int size = total > 0 && total <= Integer.MAX_VALUE ? (int)total : 0;
            return new FilterInputStream(body) {
                private boolean initial = true;
                private long prefix = first;
                @Override public int available() throws IOException { return initial ? size : super.available(); }
                @Override public long skip(long n) throws IOException {
                    if (prefix == 0) return super.skip(n);
                    long skipped = Math.max(0, Math.min(n, prefix));
                    prefix -= skipped;
                    if (prefix == 0) initial = false;
                    return skipped;
                }
                @Override public int read() throws IOException { initial = false; prefix = 0; return super.read(); }
                @Override public int read(byte[] b, int off, int len) throws IOException {
                    initial = false; prefix = 0; return super.read(b, off, len);
                }
            };
        }
        Response(int status, String mime) {
            code = status; type = mime;
            headers.put("Access-Control-Allow-Origin", APP);
            headers.put("Access-Control-Expose-Headers", "Content-Length, Content-Range, Accept-Ranges");
            headers.put("Cache-Control", "no-store");
            headers.put("Referrer-Policy", "no-referrer");
            headers.put("X-Content-Type-Options", "nosniff");
            // Provider bytes are data, even when a server sends an HTML error or an SVG logo.
            headers.put("Content-Security-Policy", "default-src 'none'; frame-ancestors 'none'; sandbox");
        }
    }

    Response fetch(URI webURL, String method, Map<String,String> requestHeaders) {
        if (closed || !accepts(webURL)) return new Response(403, "text/plain");
        for (Map.Entry<String,String> h : requestHeaders.entrySet())
            if (h.getKey().equalsIgnoreCase("Origin") && !APP.equals(h.getValue())) return new Response(403, "text/plain");
        if ("OPTIONS".equals(method)) {
            Response options = new Response(204, "text/plain");
            options.headers.put("Access-Control-Allow-Methods", "GET, HEAD");
            options.headers.put("Access-Control-Allow-Headers", "Range, If-Range, If-None-Match, If-Modified-Since");
            return options;
        }
        if (!"GET".equals(method) && !"HEAD".equals(method)) return new Response(405, "text/plain");
        String rawPath = webURL.getRawPath();
        if (rawPath != null && rawPath.startsWith(IMAGE_PREFIX))
            return isProvider() ? fetchImage(webURL, method) : new Response(403, "text/plain");
        boolean titles = false, picture = false;
        for (Map.Entry<String,String> h : requestHeaders.entrySet()) if (h.getKey().equalsIgnoreCase("Accept")) {
            if (TITLE_LIST.equals(h.getValue())) titles = isProvider();
            picture = h.getValue().startsWith("image/");
        }
        HttpURLConnection conn = null;
        try {
            Resource resource = resource(webURL);
            URI url = resource.url;
            boolean parentHTTPS = resource.parentHTTPS;
            for (int hops = 0; hops <= 6; hops++) {
                synchronized (this) { if (closed) return new Response(403, "text/plain"); }
                conn = connect(url, parentHTTPS);
                synchronized (this) {
                    if (closed || (picture ? pictures : connections).size() >= 32) return new Response(503, "text/plain");
                    (picture ? pictures : connections).add(conn);
                }
                conn.setInstanceFollowRedirects(false);
                conn.setUseCaches(false);
                conn.setRequestMethod(method);
                conn.setConnectTimeout(12000);
                conn.setReadTimeout(30000);
                conn.setRequestProperty("Accept-Encoding", "identity");
                // The provider is addressed as by any Android application, under the identity Android
                // gives one. The WebView's own, a browser's, is not forwarded: providers turn browsers
                // away ("non il fait erreur 513", David's box, 2/12, where other players were served).
                String range = null;
                for (Map.Entry<String,String> h : requestHeaders.entrySet()) {
                    String k = h.getKey().toLowerCase(Locale.ROOT);
                    if (k.equals("range")) range = h.getValue();
                    if (k.equals("range") || k.equals("if-range") || k.equals("accept") && !TITLE_LIST.equals(h.getValue()))
                        conn.setRequestProperty(h.getKey(), h.getValue());
                }
                int status = conn.getResponseCode();
                if (closed) return new Response(403, "text/plain");
                if (status == 301 || status == 302 || status == 303 || status == 307 || status == 308) {
                    String location = conn.getHeaderField("Location");
                    if (location == null) return new Response(502, "text/plain");
                    parentHTTPS = "https".equalsIgnoreCase(url.getScheme());
                    url = resolve(url, location);
                    release(conn);
                    conn = null;
                    continue;
                }
                if (status < 200 || status > 599 || status / 100 == 3) return new Response(502, "text/plain");
                String mime = conn.getContentType();
                mime = mime == null ? "application/octet-stream" : mime.split(";", 2)[0].trim();
                Response response = new Response(status, mime);
                // The sleeve of a film and the logo of a channel may stay in the memory of the page while
                // it is open: a sleeve already seen was asked of the provider again each time it came back
                // on screen, and the grid stayed empty meanwhile ("le temps que ça affiche les jaquettes
                // c'est vide", David, 3/12). An answer made here never reaches the cache on disk.
                boolean image = mime.toLowerCase(Locale.ROOT).startsWith("image/");
                boolean artwork = isProvider() && !titles && (picture || image);
                if (artwork && conn.getHeaderFieldLong("Content-Length", -1) > MAX_IMAGE)
                    return new Response(502, "text/plain");
                if (status == 200 && artwork && image)
                    response.headers.put("Cache-Control", "private, max-age=86400");
                // The WebView receives no Content-Encoding. Decode before inspecting the manifest.
                boolean compressed = gzip(conn);
                if (compressed && status == 206) return new Response(502, "text/plain");
                if (!compressed) for (String name : new String[]{"Accept-Ranges", "Content-Range", "Content-Length"}) {
                    String value = conn.getHeaderField(name);
                    if (value != null) response.headers.put(name, value);
                }
                if (status == 206 && !response.matchesRange(range)) return new Response(502, "text/plain");
                if ("HEAD".equals(method) || status == 204) return response;
                InputStream raw = status >= 400 ? conn.getErrorStream() : conn.getInputStream();
                if (raw == null) return response;
                if (compressed) raw = new GZIPInputStream(raw, 8192);
                // A cover is never a manifest. Stream it under the same limit on either route.
                if (artwork) {
                    response.body = responseStream(conn, raw, true);
                    conn = null;
                    return response;
                }
                BufferedInputStream stream = new BufferedInputStream(raw);
                if (status == 200 && !titles && isPlaylist(url, mime, stream)) {
                    Playlist data;
                    try (InputStream input = stream) { data = rewritePlaylist(url, input); }
                    if (closed) return new Response(403, "text/plain");
                    Response list = new Response(status, "application/vnd.apple.mpegurl");
                    list.headers.put("Content-Length", String.valueOf(data.bytes));
                    list.body = responseStream(null, new SequenceInputStream(Collections.enumeration(data.parts)), false);
                    return list;
                }
                // Android closes this stream when the browser cancels, including a channel change.
                response.body = responseStream(conn, stream, false);
                conn = null;
                return response;
            }
        } catch (Forbidden | SecurityException denied) {
            return new Response(403, "text/plain");
        } catch (OtherProvider other) {
            // A playlist of this provider naming another one: the relay does not follow it there,
            // and says so with a code of its own rather than the 502 of an unreachable provider.
            return new Response(421, "text/plain");
        } catch (IllegalArgumentException | IllegalStateException | IOException ignored) {
            // Provider URLs can contain credentials. Do not copy upstream exceptions into logs or the UI.
        } finally { if (conn != null) release(conn); }
        return new Response(502, "text/plain");
    }

    /**
     * Images only, for another http origin the provider points at: a channel's logo, a film's
     * poster, a thumbnail (David's box, 5/12, showed no image at all). GET and HEAD only; the
     * target is asked as an image and nothing of the page travels with it; an answer that is not
     * an image is refused; an answer over the cap is refused; and no private or local address is
     * ever reached, unless the provider itself lives on a local network, which is then trusted.
     */
    private Response fetchImage(URI webURL, String method) {
        URI url;
        try {
            url = new URI(URLDecoder.decode(webURL.getRawPath().substring(IMAGE_PREFIX.length()), "UTF-8"));
        } catch (UnsupportedEncodingException | URISyntaxException | IllegalArgumentException e) {
            return new Response(404, "text/plain");
        }
        if (!"http".equalsIgnoreCase(url.getScheme())) return new Response(403, "text/plain");
        HttpURLConnection conn = null;
        try {
            for (int hops = 0; hops <= 6; hops++) {
                synchronized (this) { if (closed) return new Response(403, "text/plain"); }
                URI destination = MediaSource.mediaOrigin(url);
                InetAddress[] addresses = MediaSource.SYSTEM.resolve(destination.getHost());
                if (addresses.length == 0) throw new UnknownHostException();
                for (InetAddress address : addresses) {
                    if (!MediaSource.privateAddress(address)) continue;
                    if (!providerIsLocal()) return new Response(403, "text/plain");
                    break;
                }
                // Connect to the checked addresses, including after a redirect.
                conn = MediaSource.SYSTEM.open(url, addresses);
                synchronized (this) {
                    if (closed || pictures.size() >= 32) return new Response(503, "text/plain");
                    pictures.add(conn);
                }
                conn.setInstanceFollowRedirects(false);
                conn.setUseCaches(false);
                conn.setRequestMethod(method);
                conn.setConnectTimeout(12000);
                conn.setReadTimeout(30000);
                // An image is asked of the host as an image, under the identity Android gives an
                // application. No cookie, no identity and no header of the page goes with it.
                conn.setRequestProperty("Accept", "image/*");
                conn.setRequestProperty("Accept-Encoding", "identity");
                int status = conn.getResponseCode();
                if (closed) return new Response(403, "text/plain");
                if (status == 301 || status == 302 || status == 303 || status == 307 || status == 308) {
                    String location = conn.getHeaderField("Location");
                    if (location == null) return new Response(502, "text/plain");
                    url = resolve(url, location);
                    release(conn);
                    conn = null;
                    continue;
                }
                if (status < 200 || status > 599 || status / 100 == 3) return new Response(502, "text/plain");
                String mime = conn.getContentType();
                mime = mime == null ? "" : mime.split(";", 2)[0].trim().toLowerCase(Locale.ROOT);
                if (!mime.startsWith("image/")) return new Response(403, "text/plain");
                Response response = new Response(status, mime);
                // A logo already seen stays in the memory of the page while it is open, and never
                // reaches the cache on disk, like the sleeve of a film.
                if (status == 200) response.headers.put("Cache-Control", "private, max-age=86400");
                boolean compressed = gzip(conn);
                if (compressed && status == 206) return new Response(502, "text/plain");
                String length = conn.getHeaderField("Content-Length");
                if (length != null) {
                    try { if (Long.parseLong(length.trim()) > MAX_IMAGE) return new Response(502, "text/plain"); }
                    catch (NumberFormatException ignored) { }
                    if (!compressed) response.headers.put("Content-Length", length);
                }
                if ("HEAD".equals(method) || status == 204) return response;
                InputStream raw = conn.getInputStream();
                if (raw == null) return response;
                response.body = responseStream(conn, compressed ? new GZIPInputStream(raw) : raw, true);
                conn = null;
                return response;
            }
        } catch (IllegalArgumentException | SecurityException denied) {
            return new Response(403, "text/plain");
        } catch (IllegalStateException | IOException ignored) {
            // An image that cannot be fetched leaves the page its own fallback; nothing is logged.
        } finally { if (conn != null) release(conn); }
        return new Response(502, "text/plain");
    }

    // Disconnect can take time and does not invalidate bytes already buffered for the old page.
    private InputStream responseStream(HttpURLConnection owner, InputStream input, boolean image) {
        return new FilterInputStream(input) {
            private volatile boolean done;
            private long remaining = image ? MAX_IMAGE : Long.MAX_VALUE;
            // Return the slot even if WebView delays closing its copy of the stream.
            private void finish() {
                try { close(); } catch (IOException ignored) {}
            }
            private IOException interrupted() {
                finish();
                return new IOException("Connection interrupted");
            }
            private void count(long bytes) throws IOException {
                if (bytes < 0) { finish(); return; }
                if (bytes > 0 && (remaining -= bytes) < 0) {
                    finish();
                    throw new IOException("Image too large");
                }
            }
            @Override public int read() throws IOException {
                if (done || closed) return -1;
                int value;
                try { value = super.read(); }
                catch (IOException failure) { finish(); throw failure; }
                catch (IllegalStateException | SecurityException closed) { throw interrupted(); }
                count(value < 0 ? -1 : 1);
                return closed ? -1 : value;
            }
            @Override public int read(byte[] b, int off, int len) throws IOException {
                if (len == 0) return 0;
                if (done || closed) return -1;
                int bytes;
                try { bytes = super.read(b, off, len); }
                catch (IOException failure) { finish(); throw failure; }
                catch (IllegalStateException | SecurityException closed) { throw interrupted(); }
                count(bytes);
                return closed ? -1 : bytes;
            }
            @Override public int available() throws IOException {
                if (done || closed) return 0;
                try { return (int) Math.min(remaining, super.available()); }
                catch (IllegalStateException | SecurityException closed) { throw interrupted(); }
            }
            @Override public long skip(long n) throws IOException {
                if (done || closed) return 0;
                long skipped;
                try { skipped = super.skip(Math.min(n, remaining)); }
                catch (IllegalStateException | SecurityException closed) { throw interrupted(); }
                count(skipped);
                return skipped;
            }
            @Override public void close() throws IOException {
                synchronized (this) {
                    if (done) return;
                    done = true;
                }
                try { super.close(); }
                catch (IllegalStateException | SecurityException ignored) {}
                finally { if (owner != null) release(owner); }
            }
        };
    }

    /** A provider living on a private or local network may point its images at other local hosts. */
    private boolean providerIsLocal() throws IOException {
        InetAddress[] addresses = MediaSource.SYSTEM.resolve(origin.getHost());
        for (InetAddress address : addresses) {
            if (address.isLoopbackAddress() || address.isAnyLocalAddress() ||
                address.isLinkLocalAddress() || address.isSiteLocalAddress()) continue;
            if (address instanceof Inet6Address && (address.getAddress()[0] & 0xFE) == 0xFC) continue;
            return false;
        }
        return addresses.length > 0;
    }

    private static boolean isPlaylist(URI url, String mime, BufferedInputStream stream) throws IOException {
        stream.mark(74);
        try {
            int first = stream.read();
            if (first == 0xef && stream.read() == 0xbb && stream.read() == 0xbf) first = stream.read();
            for (int i = 0; i < 64 && (first == '\r' || first == '\n'); i++) first = stream.read();
            if (first != '#') return false;
            // Some servers label even binary keys and segments as playlists.
            if (stream.read() != 'E' || stream.read() != 'X' || stream.read() != 'T') return false;
            return mime.toLowerCase(Locale.ROOT).contains("mpegurl") || url.getPath().toLowerCase(Locale.ROOT).endsWith(".m3u8")
                || stream.read() == 'M' && stream.read() == '3' && stream.read() == 'U';
        } finally { stream.reset(); }
    }

    // Keep only small blocks of rewritten text alongside the bytes needed by WebView.
    private static final class Playlist {
        final List<InputStream> parts = new ArrayList<>();
        int bytes, chars;

        void check(StringBuilder out) throws IOException {
            if (chars + out.length() > MAX_PLAYLIST * 4) throw new IOException("Expanded playlist too large");
            if (out.length() >= 16384) flush(out);
        }

        void flush(StringBuilder out) {
            if (out.length() == 0) return;
            byte[] data = out.toString().getBytes(StandardCharsets.UTF_8);
            parts.add(new ByteArrayInputStream(data));
            bytes += data.length;
            chars += out.length();
            out.setLength(0);
        }
    }

    private Playlist rewritePlaylist(URI base, InputStream input) throws IOException {
        // Bound the bytes before decoding. Splitting a whole manifest kept every line alive.
        InputStream limited = new FilterInputStream(input) {
            private int remaining = MAX_PLAYLIST;
            @Override public int read() throws IOException {
                int value = super.read();
                if (value >= 0 && --remaining < 0) throw new IOException("Playlist too large");
                return value;
            }
            @Override public int read(byte[] b, int off, int len) throws IOException {
                int count = super.read(b, off, Math.min(len, remaining + 1));
                if (count > 0 && (remaining -= count) < 0) throw new IOException("Playlist too large");
                return count;
            }
        };
        BufferedReader reader = new BufferedReader(new InputStreamReader(limited, StandardCharsets.UTF_8));
        Playlist list = new Playlist();
        StringBuilder out = new StringBuilder();
        for (String line; (line = reader.readLine()) != null;) {
            if (closed) throw new Forbidden();
            if (list.chars == 0 && out.length() == 0 && line.startsWith("\ufeff")) line = line.substring(1);
            // EXTINF text is a title, even when it contains URI="...".
            // Most tags do not carry a quoted attribute at all.
            if (line.startsWith("#") && (line.startsWith("#EXTINF:") || line.indexOf("=\"") < 0)) {
                out.append(line);
            } else if (line.startsWith("#")) {
                Matcher match = HLS_URI.matcher(line);
                int start = 0;
                while (match.find()) {
                    out.append(line, start, match.start(2)).append(resourceURL(base, match.group(2)));
                    list.check(out);
                    start = match.end(2);
                }
                out.append(line, start, line.length());
            } else if (!line.trim().isEmpty()) out.append(resourceURL(base, line.trim()));
            out.append('\n');
            list.check(out);
        }
        list.flush(out);
        return list;
    }

    String resourceURL(URI base, String value) {
        URI url = resolve(base, value);
        if ("https".equalsIgnoreCase(url.getScheme()) && url.getHost() != null && url.getRawUserInfo() == null)
            return url.toASCIIString();
        if (!origin.equals(originOf(url))) throw new OtherProvider("Playlist changes provider");
        return proxy + pathAndQuery(url);
    }

    private void release(HttpURLConnection conn) {
        synchronized (this) { connections.remove(conn); pictures.remove(conn); }
        disconnect(conn);
    }

    private static void disconnect(HttpURLConnection conn) {
        // Revocation and WebView closing its stream can race on the same connection.
        try { conn.disconnect(); } catch (IllegalStateException | SecurityException ignored) {}
    }

    @Override public void close() {
        List<HttpURLConnection> pending;
        synchronized (this) {
            closed = true;
            pending = new ArrayList<>(connections);
            pending.addAll(pictures);
            connections.clear();
            pictures.clear();
        }
        if (!pending.isEmpty()) new Thread(() -> {
            for (HttpURLConnection conn : pending) disconnect(conn);
        }, "FLUX HTTP close").start();
    }
}
