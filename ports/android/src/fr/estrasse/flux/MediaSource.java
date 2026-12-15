package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.util.*;
import javax.crypto.*;
import javax.crypto.spec.*;
import javax.net.ssl.*;

/** A media URL and the resources its own HLS manifests reference. Each playback has a fresh capability. */
final class MediaSource extends HttpSource {
    static final String SUFFIX = ".flux-media.invalid";
    interface Consent { boolean allow(MediaSource source, URI origin, boolean privateNetwork, boolean downgrade); }
    interface Network {
        InetAddress[] resolve(String host) throws IOException;
        HttpURLConnection open(URI url, InetAddress[] addresses) throws IOException;
    }
    static final Network SYSTEM = new Network() {
        public InetAddress[] resolve(String host) throws IOException { return InetAddress.getAllByName(host); }
        public HttpURLConnection open(URI url, InetAddress[] addresses) throws IOException {
            if ("https".equalsIgnoreCase(url.getScheme())) {
                // Keep the original URL for SNI, hostname verification and the HTTP Host field.
                HttpsURLConnection tls = (HttpsURLConnection) url.toURL().openConnection(Proxy.NO_PROXY);
                tls.setSSLSocketFactory(new PinnedTLS(tls.getSSLSocketFactory(), addresses));
                return tls;
            }
            // Plain HTTP has no TLS socket callback. Connect directly to the vetted IP.
            URL target = new URL("http", addresses[0].getHostAddress(), url.getPort(), pathAndQuery(url));
            HttpURLConnection connection = (HttpURLConnection) target.openConnection(Proxy.NO_PROXY);
            connection.setRequestProperty("Host", url.getRawAuthority());
            return connection;
        }
    };
    private static final class PinnedTLS extends SSLSocketFactory {
        private final SSLSocketFactory delegate;
        private final List<InetAddress> addresses;
        PinnedTLS(SSLSocketFactory delegate, InetAddress[] addresses) {
            this.delegate = delegate; this.addresses = Arrays.asList(addresses);
        }
        @Override public String[] getDefaultCipherSuites() { return delegate.getDefaultCipherSuites(); }
        @Override public String[] getSupportedCipherSuites() { return delegate.getSupportedCipherSuites(); }
        @Override public Socket createSocket(Socket s, String ignored, int port, boolean autoClose) throws IOException {
            // Re-check the actual connected peer before sending the TLS handshake or any application data.
            if (!addresses.contains(s.getInetAddress())) { s.close(); throw new SSLException("Destination changed"); }
            return delegate.createSocket(s, ignored, port, autoClose);
        }
        // Only layering TLS over the preconnected TCP socket is permitted.
        @Override public Socket createSocket() throws IOException { throw new IOException("Unpinned socket"); }
        @Override public Socket createSocket(String h, int p) throws IOException { throw new IOException("Unpinned socket"); }
        @Override public Socket createSocket(String h, int p, InetAddress l, int n) throws IOException { throw new IOException("Unpinned socket"); }
        @Override public Socket createSocket(InetAddress h, int p) throws IOException { throw new IOException("Unpinned socket"); }
        @Override public Socket createSocket(InetAddress h, int p, InetAddress l, int n) throws IOException { throw new IOException("Unpinned socket"); }
    }

    private static final SecureRandom RANDOM = new SecureRandom();
    private final SecretKeySpec key;
    final boolean interactive;
    final String entryURL;
    private final String entryPath;
    private final URI entry, entryOrigin;
    private final Consent consent;
    private final Network network;
    private boolean entryWasPublic;
    // Keep repeated live segments and encryption keys stable between playlist refreshes.
    // Evicted links remain independently readable, including the first segment of a long VOD playlist.
    private static final int MAX_LINK_CHARS = 2 * 1024 * 1024;
    private final Map<String,String> recentLinks = new LinkedHashMap<>(100, .75f, true);
    private int linkChars;

    MediaSource(URI entry, boolean interactive, Consent consent, Network network) {
        super(mediaOrigin(entry), UUID.randomUUID().toString().replace("-", ""), SUFFIX);
        this.entry = entry;
        this.entryOrigin = origin;
        this.interactive = interactive;
        this.consent = consent;
        this.network = network;
        byte[] secret = new byte[16];
        RANDOM.nextBytes(secret);
        key = new SecretKeySpec(secret, "AES");
        entryPath = "/play" + extension(entry);
        entryURL = proxy + entryPath;
    }

    @Override boolean isProvider() { return false; }

    static URI mediaOrigin(URI uri) {
        String scheme = uri.getScheme();
        String host = uri.getHost();
        if (!("http".equalsIgnoreCase(scheme) || "https".equalsIgnoreCase(scheme)) || host == null ||
            uri.getRawUserInfo() != null || uri.getPort() == 0 || uri.getPort() > 65535 ||
            uri.toASCIIString().length() > MAX_URL || ".".equals(host))
            throw new IllegalArgumentException("Invalid media URL");
        host = host.toLowerCase(Locale.ROOT);
        String domain = host.endsWith(".") ? host.substring(0, host.length() - 1) : host;
        if ("appassets.androidplatform.net".equals(domain) || domain.endsWith(HttpSource.SUFFIX) || domain.endsWith(SUFFIX))
            throw new IllegalArgumentException("Internal media URL");
        try {
            int port = uri.getPort();
            if (port == ("https".equalsIgnoreCase(scheme) ? 443 : 80)) port = -1;
            return new URI(scheme.toLowerCase(Locale.ROOT), null, host, port, null, null, null);
        } catch (URISyntaxException e) { throw new IllegalArgumentException(e); }
    }

    private static String extension(URI url) {
        String path = url.getRawPath();
        int dot = path.lastIndexOf('.');
        // This runs for every new HLS segment. The suffix is at most
        // six ASCII characters, so no regular expression or temporary copy.
        if (dot < 0 || dot == path.length() - 1 || path.length() - dot > 7) return "";
        for (int i = dot + 1; i < path.length(); i++) {
            char c = path.charAt(i);
            if (!(c >= '0' && c <= '9' || c >= 'A' && c <= 'Z' || c >= 'a' && c <= 'z')) return "";
        }
        return path.substring(dot);
    }

    static boolean privateAddress(InetAddress address) {
        if (address.isAnyLocalAddress() || address.isLoopbackAddress() || address.isLinkLocalAddress() ||
            address.isSiteLocalAddress() || address.isMulticastAddress()) return true;
        byte[] bytes = address.getAddress();
        if (bytes.length == 16) {
            if ((bytes[0] & 0xfe) == 0xfc) return true;
            // NAT64, 6to4 and IPv4-mapped addresses can carry private IPv4 destinations.
            boolean nat64 = bytes[0] == 0 && bytes[1] == 0x64 && bytes[2] == (byte)0xff && bytes[3] == (byte)0x9b;
            if (nat64 || (bytes[0] == 0x20 && bytes[1] == 2)) {
                int offset = nat64 ? 12 : 2;
                try { return privateAddress(InetAddress.getByAddress(Arrays.copyOfRange(bytes,offset,offset+4))); }
                catch (UnknownHostException impossible) { throw new AssertionError(impossible); }
            }
            return (bytes[0] & 0xe0) != 0x20;
        }
        int a = bytes[0] & 255, b = bytes[1] & 255;
        return a == 0 || a >= 224 || a == 100 && b >= 64 && b < 128 || a == 198 && (b == 18 || b == 19);
    }

    @Override HttpURLConnection connect(URI url, boolean parentHTTPS) throws IOException {
        URI destination = mediaOrigin(url);
        InetAddress[] addresses = network.resolve(destination.getHost());
        if (addresses.length == 0) throw new UnknownHostException();
        boolean local = false;
        for (InetAddress ip : addresses) local |= privateAddress(ip);
        synchronized (this) {
            if (local && (!entryOrigin.equals(destination) || entryWasPublic)) throw new Forbidden();
            if (!local && entryOrigin.equals(destination)) entryWasPublic = true;
        }
        boolean clear = "http".equals(destination.getScheme());
        if ((local || clear) && !consent.allow(this, destination, local, clear && parentHTTPS)) throw new Forbidden();
        return network.open(url, addresses);
    }

    @Override String resourceURL(URI base, String value) {
        URI resource = resolve(base, value);
        mediaOrigin(resource);
        String text = ("https".equalsIgnoreCase(base.getScheme()) ? "S" : "C") + resource.toASCIIString();
        synchronized (recentLinks) {
            String existing = recentLinks.get(text);
            if (existing != null) return existing;
        }
        try {
            byte[] iv = new byte[12];
            RANDOM.nextBytes(iv);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key, new GCMParameterSpec(128, iv));
            byte[] ciphertext = cipher.doFinal(text.getBytes(StandardCharsets.UTF_8));
            byte[] packed = Arrays.copyOf(iv, iv.length + ciphertext.length);
            System.arraycopy(ciphertext, 0, packed, iv.length, ciphertext.length);
            String link = proxy + "/r/" + Base64.getUrlEncoder().withoutPadding().encodeToString(packed) + extension(resource);
            // A signed address and its encrypted link can together exceed 70,000 characters.
            synchronized (recentLinks) {
                String existing = recentLinks.get(text);
                if (existing != null) return existing;
                recentLinks.put(text, link);
                linkChars += text.length() + link.length();
                while (recentLinks.size() > 512 || linkChars > MAX_LINK_CHARS) {
                    String oldest = recentLinks.keySet().iterator().next();
                    linkChars -= oldest.length() + recentLinks.remove(oldest).length();
                }
            }
            return link;
        } catch (GeneralSecurityException e) { throw new IllegalStateException(e); }
    }

    @Override Resource resource(URI requested) throws Forbidden {
        String path = requested.getRawPath();
        Resource item;
        if (path.equals(entryPath)) item = new Resource(entry, false);
        else {
            if (!path.startsWith("/r/") || path.length() > 48000) throw new Forbidden();
            int dot = path.indexOf('.', 3);
            try {
                byte[] packed = Base64.getUrlDecoder().decode(path.substring(3, dot < 0 ? path.length() : dot));
                if (packed.length < 29) throw new Forbidden();
                Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
                cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, packed, 0, 12));
                String value = new String(cipher.doFinal(packed, 12, packed.length-12), StandardCharsets.UTF_8);
                item = new Resource(URI.create(value.substring(1)), value.charAt(0) == 'S');
            } catch (GeneralSecurityException | IllegalArgumentException e) { throw new Forbidden(); }
        }
        String query = requested.getRawQuery();
        if (query == null) return item;
        // Two sequence numbers and one skip hint. Do not recurse over an unbounded query.
        if (query.length() > 128) throw new Forbidden();
        Set<String> seen = new HashSet<>();
        for (String part : query.split("&", -1)) {
            if (!part.matches("_HLS_(?:msn|part|skip)=[a-zA-Z0-9-]+") || !seen.add(part.substring(0, part.indexOf('='))))
                throw new Forbidden();
        }
        String base = item.url.toASCIIString();
        int fragment = base.indexOf('#');
        if (fragment >= 0) base = base.substring(0, fragment);
        return new Resource(URI.create(base + (item.url.getRawQuery() == null ? "?" : "&") + query), item.parentHTTPS);
    }
}
