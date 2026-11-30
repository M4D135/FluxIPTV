import com.android.apksig.ApkSigner;
import com.android.apksig.ApkVerifier;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.cert.Certificate;
import java.security.cert.X509Certificate;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import sun.security.tools.keytool.CertAndKeyGen;
import sun.security.x509.X500Name;

final class FluxSigner {
    private static native byte[] readIdentity();
    private static native void addIdentity(byte[] identity);

    // The login keychain protects the PKCS12 bytes. They never pass through a file.
    private static final char[] PASSWORD = {};
    private static final String ALIAS = "flux-android";

    private static KeyStore createIdentity() throws Exception {
        var generator = new CertAndKeyGen("RSA", "SHA256withRSA");
        generator.generate(3072);
        var cert = generator.getSelfCertificate(new X500Name("CN=FLUX IPTV Android, O=M4D135"), 40L * 365 * 86400);
        var store = KeyStore.getInstance("PKCS12");
        store.load(null, PASSWORD);
        store.setKeyEntry(ALIAS, generator.getPrivateKey(), PASSWORD, new Certificate[]{cert});
        var buffer = new ByteArrayOutputStream();
        store.store(buffer, PASSWORD);
        byte[] encoded = buffer.toByteArray();
        try {
            addIdentity(encoded);
        } finally {
            Arrays.fill(encoded, (byte) 0);
        }
        return store;
    }

    private static String fingerprint(Certificate cert) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(cert.getEncoded()));
    }

    public static void main(String[] args) throws Exception {
        System.loadLibrary("fluxkeychain");
        boolean init = args[0].equals("init");
        Path pin = Path.of(args[1]);
        byte[] encoded = readIdentity();
        KeyStore store;
        if (encoded == null) {
            if (!init || Files.exists(pin)) {
                throw new IllegalStateException("L’identité de diffusion est absente du trousseau. Restaurez le trousseau d’origine.");
            }
            store = createIdentity();
        } else {
            store = KeyStore.getInstance("PKCS12");
            try {
                store.load(new ByteArrayInputStream(encoded), PASSWORD);
            } finally {
                Arrays.fill(encoded, (byte) 0);
            }
        }
        var cert = (X509Certificate) store.getCertificate(ALIAS);
        String digest = fingerprint(cert);
        if (init && !Files.exists(pin)) {
            Files.writeString(pin, digest + "\n", StandardOpenOption.CREATE_NEW);
        }
        if (!Files.readString(pin).strip().equals(digest)) {
            throw new IllegalStateException("Le certificat du trousseau diffère de l’empreinte publique de FLUX.");
        }
        if (init) {
            System.out.println("Certificat FLUX Android SHA-256 " + digest);
            return;
        }
        Path input = Path.of(args[2]);
        Path output = Path.of(args[3]).toAbsolutePath();
        Path temp = Files.createTempFile(output.getParent(), ".flux-sign-", ".apk");
        try {
            var key = (PrivateKey) store.getKey(ALIAS, PASSWORD);
            var signer = new ApkSigner.SignerConfig.Builder(ALIAS, key, List.of(cert)).build();
            new ApkSigner.Builder(List.of(signer)).setInputApk(input.toFile()).setOutputApk(temp.toFile())
                .setV4SigningEnabled(false).build().sign();
            var result = new ApkVerifier.Builder(temp.toFile()).build().verify();
            if (!result.isVerified() || !result.isVerifiedUsingV2Scheme() || result.getSignerCertificates().size() != 1
                    || !fingerprint(result.getSignerCertificates().get(0)).equals(digest)) {
                throw new IllegalStateException("La signature de l’APK produit a échoué à la vérification.");
            }
            Files.createLink(output, temp);
            System.out.println("APK signé et vérifié " + output.getFileName());
        } finally {
            Files.deleteIfExists(temp);
        }
    }
}
