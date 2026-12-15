package fr.estrasse.flux;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.security.cert.Certificate;
import java.util.ArrayDeque;
import java.util.Arrays;
import javax.net.ssl.HttpsURLConnection;

/** The SDK jar supplies the types of UpdateAccess. No Android method or real URL handler runs. */
public final class UpdateAccessTest {
    private static final UpdatePackage UPDATE = UpdatePackage.announced("1", 1);
    private static final ArrayDeque<Reply> replies = new ArrayDeque<>();

    private static final class Reply extends HttpsURLConnection {
        final String range, body;
        final long size;
        boolean closed;
        Reply(int status, String range, String body, long size) throws IOException {
            super(UPDATE.address());
            responseCode = status;
            this.range = range;
            this.body = body;
            this.size = size;
            replies.add(this);
        }
        public int getResponseCode() throws IOException {
            assert !getInstanceFollowRedirects();
            if (responseCode < 0) throw new IOException("cut");
            return responseCode;
        }
        public long getContentLengthLong() { return size; }
        public String getHeaderField(String name) { return "Content-Range".equals(name) ? range : null; }
        public InputStream getInputStream() { return new ByteArrayInputStream(body.getBytes(StandardCharsets.US_ASCII)); }
        public void disconnect() { closed = true; }
        public void connect() {}
        public boolean usingProxy() { return false; }
        public String getCipherSuite() { return null; }
        public Certificate[] getLocalCertificates() { return null; }
        public Certificate[] getServerCertificates() { return null; }
    }

    public static void main(String[] args) throws Exception {
        if (!UpdateAccessTest.class.desiredAssertionStatus()) throw new AssertionError("Run with -ea");
        URL.setURLStreamHandlerFactory(protocol -> "https".equals(protocol) ? new URLStreamHandler() {
            protected URLConnection openConnection(URL url) { return replies.remove(); }
        } : null);
        File file = File.createTempFile("update", ".fixture");
        try {
            byte[] data = "abcdef".getBytes(StandardCharsets.US_ASCII);
            StringBuilder hex = new StringBuilder();
            for (byte b : MessageDigest.getInstance("SHA-256").digest(data)) hex.append(String.format("%02x", b));
            String digest = hex.toString();
            Reply cut = new Reply(200, null, "abc", 6);
            try { UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile()); assert false; }
            catch (EOFException expected) { assert file.length() == 3 && cut.closed; }
            for (long size : new long[]{0, -1}) {
                Reply empty = new Reply(200, null, "", size);
                try { UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile()); assert false; }
                catch (EOFException expected) {
                    assert empty.closed && Arrays.equals(Arrays.copyOf(data, 3), Files.readAllBytes(file.toPath()));
                }
            }
            // A server can ignore Range. A second cut must not shorten the saved prefix.
            Reply unknown = new Reply(200, null, "ab", -1);
            try { UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile()); assert false; }
            catch (EOFException expected) {
                assert "bytes=3-".equals(unknown.getRequestProperty("Range")) && unknown.closed;
                assert Arrays.equals(Arrays.copyOf(data, 3), Files.readAllBytes(file.toPath()));
            }
            Reply ignored = new Reply(200, null, "a", 6);
            try { UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile()); assert false; }
            catch (EOFException expected) {
                assert "bytes=3-".equals(ignored.getRequestProperty("Range")) && ignored.closed;
                assert Arrays.equals(Arrays.copyOf(data, 3), Files.readAllBytes(file.toPath())) : "lost prefix";
            }
            Reply resume = new Reply(206, "bytes 3-5/6", "def", 3);
            UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile());
            assert "bytes=3-".equals(resume.getRequestProperty("Range")) && resume.closed;
            assert Arrays.equals(data, Files.readAllBytes(file.toPath()));
            Reply complete = new Reply(416, null, "", 0);
            UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile());
            assert complete.closed && Arrays.equals(data, Files.readAllBytes(file.toPath()));
            Files.write(file.toPath(), Arrays.copyOf(data, 3));
            Reply wrong = new Reply(206, "bytes 1-5/6", "bcdef", 5);
            Reply full = new Reply(200, null, "abcdef", 6);
            UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile());
            assert wrong.closed && full.closed && full.getRequestProperty("Range") == null;
            assert Arrays.equals(data, Files.readAllBytes(file.toPath()));
            // A complete replacement must not leave the tail of a longer, obsolete file.
            Files.write(file.toPath(), new byte[10]);
            Reply replacement = new Reply(200, null, "abcdef", 6);
            UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile());
            assert replacement.closed && Arrays.equals(data, Files.readAllBytes(file.toPath()));
            for (int status : new int[]{302, -1}) {
                Reply failure = new Reply(status, null, "", 0);
                try { UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile()); assert false; }
                catch (IOException expected) { assert failure.closed; }
            }
            Reply altered = new Reply(200, null, "abcdeX", 6);
            try { UpdateAccess.fetch(UPDATE, digest, file, file.getParentFile()); assert false; }
            catch (UpdateFailure expected) { assert altered.closed && UpdateFailure.PROOF.equals(expected.reason); }
            assert replies.isEmpty();
        } finally { file.delete(); }
        System.out.println("UpdateAccessTest: OK");
    }
}
