package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.regex.*;

/** JVM-only media fixtures. Run with assertions enabled alongside HttpSourceTest. */
public final class MediaSourceTest {
    private static class Fixture extends HttpURLConnection {
        final byte[] bytes;
        final Map<String,String> headers = new HashMap<>();
        Fixture(URI url, int status, String body) throws IOException {
            super(url.toURL()); responseCode = status;
            bytes = body.getBytes(StandardCharsets.UTF_8);
            headers.put("Content-Length", "" + bytes.length);
        }
        public void connect() {}
        public void disconnect() {}
        public boolean usingProxy() {return false;}
        public int getResponseCode() {
            assert !getInstanceFollowRedirects();
            for (String secret : new String[]{"Authorization", "Proxy-Authorization", "Cookie", "Referer", "X-Private", "User-Agent"})
                assert getRequestProperty(secret) == null : secret;
            assert !HttpSource.TITLE_LIST.equals(getRequestProperty("Accept"));
            return responseCode;
        }
        public String getHeaderField(String k) {return headers.get(k);}
        public InputStream getInputStream() {return new ByteArrayInputStream(bytes);}
        public String getContentType() {return "application/octet-stream";}
    }
    private static class Network implements MediaSource.Network {
        final List<URI> requests = new ArrayList<>();
        boolean privateProvider;
        public InetAddress[] resolve(String host) throws IOException {
            // Fixed IPs are used only by the policy. No real network request leaves this process.
            byte[] publicIP = {8,8,8,8}, lan = {10,0,0,1};
            return new InetAddress[]{InetAddress.getByAddress(host.equals("lan.test") || host.equals("home.test") ||
                    privateProvider && host.equals("provider.test") ? lan : publicIP)};
        }
        public HttpURLConnection open(URI u, InetAddress[] addresses) throws IOException {
            requests.add(u);
            String path = u.getPath(), host = u.getHost();
            if (path.equals("/clear") || path.equals("/private") || path.equals("/live")) {
                Fixture moved = new Fixture(u, 302, "");
                moved.headers.put("Location", path.equals("/clear") ? "http://cdn.test/ts" :
                    path.equals("/private") ? "https://lan.test/ts" : "https://cdn.test/group/list");
                return moved;
            }
            if (path.equals("/group/list")) return new Fixture(u,200,
                "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,URI=\"audio/list.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=400\nvideo.m3u8\n");
            if (path.endsWith("video.m3u8")) return new Fixture(u,200,
                "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://keys.test/k.bin?sig=a%2Fb\"\n" +
                "#EXT-X-MAP:URI=\"/map.mp4\"\n#EXTINF:3,\n//media.test/chunk.ts?sig=x%2By\n#EXT-X-ENDLIST\n");
            if (host.equals("keys.test")) {assert u.getRawQuery().equals("sig=a%2Fb"); return new Fixture(u,200,"fixture-key");}
            if (host.equals("media.test")) {assert u.getRawQuery().equals("sig=x%2By"); return new Fixture(u,200,"ts-packets");}
            if (path.equals("/movie.mp4")) {
                Fixture f = new Fixture(u,206,"abcd") {
                    public int getResponseCode() {assert "bytes=128-131".equals(getRequestProperty("Range")); return super.getResponseCode();}
                };
                f.headers.put("Content-Range", "bytes 128-131/200");return f;
            }
            return new Fixture(u,200,"data");
        }
    }

    private static String body(HttpSource.Response response) throws Exception {
        assert response.code == 200 : response.code;
        try (InputStream in = response.body; ByteArrayOutputStream data = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[512];for (int n; (n=in.read(buffer))!=-1;) data.write(buffer,0,n);
            return data.toString("UTF-8");
        }
    }
    private static final Map<String,String> outbound = new HashMap<>();
    private static HttpSource.Response get(MediaSource source, String url) {return source.fetch(URI.create(url), "GET", outbound);}
    private static List<String> links(String m3u) {
        Matcher m = Pattern.compile("https://[^\\s\"]+").matcher(m3u);
        List<String> results=new ArrayList<>();while(m.find()) results.add(m.group());return results;
    }
    public static void main(String[] args) throws Exception {
        if (!MediaSourceTest.class.desiredAssertionStatus()) throw new AssertionError("Run with -ea");
        for (String h : new String[]{"Authorization","Proxy-Authorization","Referer","Cookie","X-Private","User-Agent"}) outbound.put(h,"fixture");
        Network n = new Network(); List<String> consents = new ArrayList<>();
        MediaSource.Consent allow=(s,o,local,down)->{consents.add(o.getScheme()+":"+local+":"+down);return s.interactive;};
        MediaSource live = new MediaSource(URI.create("https://provider.test/live"),false,allow,n);
        for (String suffix : new String[]{".ts",".M4S",".a12345",".",".1234567",".t-s",".%20",".é","/clip"}) {
            URI input = URI.create("https://cdn.test/video" + suffix + "?format=.other");
            String expected = suffix.matches("\\.[a-zA-Z0-9]{1,6}") ? suffix : "";
            MediaSource direct = new MediaSource(input,false,allow,n);
            assert direct.entryURL.equals(direct.proxy + "/play" + expected);
            assert direct.resource(URI.create(direct.entryURL)).url.toASCIIString().equals(input.toASCIIString());
            String url = live.resourceURL(input, input.toASCIIString());
            String path = URI.create(url).getPath();
            assert (path.contains(".") ? path.substring(path.lastIndexOf('.')) : "").equals(expected);
            assert live.resource(URI.create(url)).url.toASCIIString().equals(input.toASCIIString());
            direct.close();
        }
        List<String> variants=links(body(get(live,live.entryURL)));assert variants.size()==2;
        String variant=variants.get(1); assert variant.startsWith(live.proxy+"/r/") && !variant.contains("cdn.test");
        List<String> resources=links(body(get(live,variant)));assert resources.size()==3;
        assert body(get(live,resources.get(0))).equals("fixture-key");
        assert body(get(live,resources.get(1))).equals("data");
        assert body(get(live,resources.get(2))).equals("ts-packets");
        assert n.requests.stream().anyMatch(u->u.getHost().equals("cdn.test")) && consents.isEmpty();
        assert body(get(live,variant+"?_HLS_msn=2&_HLS_part=1")).startsWith("#EXTM3U");
        // A playback is never handed a manifest as a list of titles: its addresses stay behind the session.
        outbound.put("Accept", HttpSource.TITLE_LIST);
        assert links(body(get(live,variant))).equals(resources) && !body(get(live,variant)).contains("media.test");
        outbound.remove("Accept");
        assert get(live,variant+"?url=http://lan.test").code==403;
        String tampered=resources.get(0);int i=tampered.indexOf("/r/")+6;
        assert get(live,tampered.substring(0,i)+(tampered.charAt(i)=='X'?'Y':'X')+tampered.substring(i+1)).code==403;
        MediaSource movie=new MediaSource(URI.create("https://media-file.test/movie.mp4"),false,allow,n);
        outbound.put("Range","bytes=128-131");HttpSource.Response part=get(movie,movie.entryURL);assert part.code==206;
        try(InputStream in=part.webViewBody()){assert in.available()==200&&in.skip(128)==128&&in.read()=='a';}outbound.remove("Range");
        int count=n.requests.size();MediaSource local=new MediaSource(URI.create("https://provider.test/private"),true,allow,n);
        assert get(local,local.entryURL).code==403 && n.requests.size()==count+1;
        MediaSource clear=new MediaSource(URI.create("https://provider.test/clear"),false,allow,n);
        assert get(clear,clear.entryURL).code==403&&consents.get(consents.size()-1).equals("http:false:true");
        clear=new MediaSource(URI.create("https://provider.test/clear"),true,allow,n);
        assert get(clear,clear.entryURL).code==200&&consents.get(consents.size()-1).equals("http:false:true");
        MediaSource privateEntry=new MediaSource(URI.create("http://home.test/movie.mp4"),false,allow,n);
        assert get(privateEntry,privateEntry.entryURL).code==403 && consents.get(consents.size()-1).equals("http:true:false");
        n.privateProvider = true;
        count = n.requests.size();
        assert get(live,live.entryURL).code == 403 && n.requests.size() == count;
        assert get(movie,live.entryURL).code==403;live.close();assert get(live,live.entryURL).code==403;
        System.out.println("PASS: HLS across HTTPS redirect and CDN origins, nested audio/variant/key/map/TS, signed queries, range seek, no credential headers, no browser identity, private redirect blocked, downgrade consent, capability isolation and revocation");
    }
}
