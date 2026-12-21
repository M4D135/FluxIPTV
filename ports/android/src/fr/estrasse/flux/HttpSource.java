package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** One authorized provider. The WebView sees a private HTTPS hostname, including inside HLS playlists. */
class HttpSource implements Closeable {
    static final String SUFFIX = ".flux-source.invalid";
    static final String APP = "https://appassets.androidplatform.net";
    private static final Pattern HLS_URI = Pattern.compile("([,:]\\s*(?:URI|SERVER-URI|X-ASSET-URI|X-ASSET-LIST)=\")([^\"]*)(\")");
    private static final int MAX_PLAYLIST = 2 * 1024 * 1024;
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
    private volatile Boolean providerLocal;
    private final Map<String, Boolean> localHosts = new ConcurrentHashMap<>();
    private boolean closed;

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
        String value = reference.trim().replace(" ", "%20");
        if (value.startsWith("?")) return URI.create(base.getScheme() + "://" + base.getRawAuthority() + base.getRawPath() + value);
        return base.resolve(value);
    }

    /** A list of titles is handed over as the provider sent it, whatever its size. A playback never asks for one. */
    boolean readsTitleLists() { return true; }

    static final class Response {
        final int code;
        final String type;
        final Map<String,String> headers = new HashMap<>();
        InputStream body;
        InputStream webViewBody() {
            if (body == null || code != 206) return body;
            String range = headers.get("Content-Range");
            if (range == null) return body;
            Matcher parsed = Pattern.compile("^bytes (\\d+)-\\d+/(\\d+|\\*)$", Pattern.CASE_INSENSITIVE).matcher(range);
            if (!parsed.matches()) return body;
            long first, total;
            try {
                first = Long.parseLong(parsed.group(1));
                total = "*".equals(parsed.group(2)) ? 0 : Long.parseLong(parsed.group(2));
            } catch (NumberFormatException ignored) { return body; }
            // WebView's InputStreamReader seeks the original request's range even when the
            // provider has already supplied a 206. Advertise the file size for that first
            // seek and acknowledge its skipped prefix without fetching or discarding it.
            final int size = total <= Integer.MAX_VALUE ? (int)total : 0;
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
        if (!accepts(webURL)) return new Response(403, "text/plain");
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
        if (rawPath != null && rawPath.startsWith(IMAGE_PREFIX)) return fetchImage(webURL, method);
        boolean titles = false, picture = false;
        for (Map.Entry<String,String> h : requestHeaders.entrySet()) if (h.getKey().equalsIgnoreCase("Accept")) {
            if (TITLE_LIST.equals(h.getValue())) titles = readsTitleLists();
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
                for (Map.Entry<String,String> h : requestHeaders.entrySet()) {
                    String k = h.getKey().toLowerCase(Locale.ROOT);
                    if (k.equals("range") || k.equals("if-range") || k.equals("accept") && !TITLE_LIST.equals(h.getValue()))
                        conn.setRequestProperty(h.getKey(), h.getValue());
                }
                int status = conn.getResponseCode();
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
                if (hops > 0 && rawPath != null && rawPath.endsWith("/player_api.php")) {
                    response.headers.put("X-Dock-Redirect", "https".equalsIgnoreCase(url.getScheme()) ? "HTTPS" : "HTTP");
                    response.headers.put("Access-Control-Expose-Headers",
                        response.headers.get("Access-Control-Expose-Headers") + ", X-Dock-Redirect");
                }
                // The sleeve of a film and the logo of a channel may stay in the memory of the page while
                // it is open: a sleeve already seen was asked of the provider again each time it came back
                // on screen, and the grid stayed empty meanwhile ("le temps que ça affiche les jaquettes
                // c'est vide", David, 3/12). An answer made here never reaches the cache on disk.
                if (status == 200 && mime.toLowerCase(Locale.ROOT).startsWith("image/"))
                    response.headers.put("Cache-Control", "private, max-age=86400");
                for (String name : new String[]{"Accept-Ranges", "Content-Range", "Content-Length"}) {
                    String value = conn.getHeaderField(name);
                    if (value != null) response.headers.put(name, value);
                }
                if ("HEAD".equals(method) || status == 204) return response;
                InputStream raw = status >= 400 ? conn.getErrorStream() : conn.getInputStream();
                if (raw == null) return response;
                BufferedInputStream stream = new BufferedInputStream(raw);
                if (status == 200 && !titles && isPlaylist(url, mime, stream)) {
                    byte[] data;
                    try (InputStream input = stream) { data = rewritePlaylist(url, input); }
                    Response list = new Response(status, "application/vnd.apple.mpegurl");
                    list.headers.put("Content-Length", String.valueOf(data.length));
                    list.body = new ByteArrayInputStream(data);
                    return list;
                }
                // Android closes this stream when the browser cancels, including a channel change.
                final HttpURLConnection owner = conn;
                response.body = new FilterInputStream(stream) {
                    private boolean done;
                    @Override public int read() throws IOException {
                        return done ? -1 : super.read();
                    }
                    @Override public int read(byte[] b, int off, int len) throws IOException {
                        return len == 0 ? 0 : done ? -1 : super.read(b, off, len);
                    }
                    @Override public int available() throws IOException { return done ? 0 : super.available(); }
                    @Override public long skip(long n) throws IOException { return done ? 0 : super.skip(n); }
                    @Override public void close() throws IOException {
                        if (done) return;
                        done = true;
                        try { super.close(); } finally { release(owner); }
                    }
                };
                conn = null;
                return response;
            }
        } catch (Forbidden denied) {
            return new Response(403, "text/plain");
        } catch (OtherProvider other) {
            // A playlist of this provider naming another one: the relay does not follow it there,
            // and says so with a code of its own rather than the 502 of an unreachable provider.
            return new Response(421, "text/plain");
        } catch (IllegalArgumentException | IOException ignored) {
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
                if (url.getHost() == null || url.getRawUserInfo() != null || url.getPort() == 0 || url.getPort() > 65535 ||
                    (!"http".equalsIgnoreCase(url.getScheme()) && !"https".equalsIgnoreCase(url.getScheme())) ||
                    !providerIsLocal() && isLocalHost(url.getHost()))
                    return new Response(403, "text/plain");
                conn = (HttpURLConnection) url.toURL().openConnection();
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
                String length = conn.getHeaderField("Content-Length");
                if (length != null) {
                    try { if (Long.parseLong(length.trim()) > MAX_IMAGE) return new Response(502, "text/plain"); }
                    catch (NumberFormatException ignored) { }
                    response.headers.put("Content-Length", length);
                }
                if ("HEAD".equals(method) || status == 204) return response;
                InputStream raw = conn.getInputStream();
                if (raw == null) return response;
                final HttpURLConnection owner = conn;
                response.body = new FilterInputStream(raw) {
                    private boolean done;
                    private long size;
                    @Override public int read() throws IOException {
                        if (done) return -1;
                        int value = super.read();
                        if (value >= 0 && ++size > MAX_IMAGE) throw new IOException("Image too large");
                        return value;
                    }
                    @Override public int read(byte[] b, int off, int len) throws IOException {
                        if (done) return -1;
                        if (len == 0) return 0;
                        int count = super.read(b, off, len);
                        if (count > 0 && (size += count) > MAX_IMAGE) throw new IOException("Image too large");
                        return count;
                    }
                    @Override public void close() throws IOException {
                        if (done) return;
                        done = true;
                        try { super.close(); } finally { release(owner); }
                    }
                };
                conn = null;
                return response;
            }
        } catch (IOException ignored) {
            // An image that cannot be fetched leaves the page its own fallback; nothing is logged.
        } finally { if (conn != null) release(conn); }
        return new Response(502, "text/plain");
    }

    /** A provider living on a private or local network may point its images at other local hosts. */
    private boolean providerIsLocal() {
        if (providerLocal == null) providerLocal = isLocalHost(origin.getHost());
        return providerLocal;
    }

    /** Nothing is held while a name is looked up: without a network that takes many seconds, and
        close(), which is called by the thread that draws, waited for it. */
    private boolean isLocalHost(String host) {
        if (host == null) return false;
        String name = host.toLowerCase(Locale.ROOT);
        if (name.startsWith("[") && name.endsWith("]")) name = name.substring(1, name.length() - 1);
        Boolean known = localHosts.get(name);
        if (known != null) return known;
        boolean local = false;
        try {
            for (InetAddress address : InetAddress.getAllByName(host))
                if (isLocalAddress(address)) { local = true; break; }
        } catch (IOException ignored) {
            // A host that does not resolve is not a local one; the connection will say so.
        }
        localHosts.put(name, local);
        return local;
    }

    private static boolean isLocalAddress(InetAddress address) {
        if (address.isLoopbackAddress() || address.isAnyLocalAddress() ||
            address.isLinkLocalAddress() || address.isSiteLocalAddress())
            return true;
        return address instanceof Inet6Address && (address.getAddress()[0] & 0xFE) == 0xFC;
    }

    private static boolean isPlaylist(URI url, String mime, BufferedInputStream stream) throws IOException {
        if (mime.toLowerCase(Locale.ROOT).contains("mpegurl") || url.getPath().toLowerCase(Locale.ROOT).endsWith(".m3u8"))
            return true;
        stream.mark(8);
        byte[] prefix = "#EXTM3U".getBytes(StandardCharsets.US_ASCII);
        boolean matches = true;
        for (byte b : prefix) if (stream.read() != b) { matches = false; break; }
        stream.reset();
        return matches;
    }

    private byte[] rewritePlaylist(URI base, InputStream input) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        for (int size; (size = input.read(buffer)) != -1;) {
            if (bytes.size() + size > MAX_PLAYLIST) throw new IOException("Playlist too large");
            bytes.write(buffer, 0, size);
        }
        String text = new String(bytes.toByteArray(), StandardCharsets.UTF_8);
        StringBuilder out = new StringBuilder(text.length());
        for (String line : text.split("\\r?\\n")) {
            // EXTINF text is a title, even when it contains URI="...".
            // Most tags do not carry a quoted attribute at all.
            if (line.startsWith("#") && !line.startsWith("#EXTINF:") && line.indexOf("=\"") >= 0) {
                Matcher match = HLS_URI.matcher(line);
                int start = 0;
                while (match.find()) {
                    out.append(line, start, match.start(2)).append(resourceURL(base, match.group(2)));
                    if (out.length() > MAX_PLAYLIST * 4) throw new IOException("Expanded playlist too large");
                    start = match.end(2);
                }
                line = line.substring(start);
            } else if (!line.startsWith("#") && !line.trim().isEmpty()) line = resourceURL(base, line.trim());
            out.append(line).append('\n');
            if (out.length() > MAX_PLAYLIST * 4) throw new IOException("Expanded playlist too large");
        }
        return out.toString().getBytes(StandardCharsets.UTF_8);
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
        conn.disconnect();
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
            for (HttpURLConnection conn : pending) conn.disconnect();
        }, "FLUX HTTP close").start();
    }
}
