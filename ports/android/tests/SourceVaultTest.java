package fr.estrasse.flux;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.Comparator;
import java.util.stream.Stream;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;

/** Run 'java -ea' after compiling this class with SourceVault. The vault stays in a temp directory. */
public final class SourceVaultTest {
    public static void main(String[] args) throws Exception {
        Path dir = Files.createTempDirectory("flux-vault-test");
        try {
            KeyGenerator generator = KeyGenerator.getInstance("AES");
            generator.init(256, new SecureRandom());
            SecretKey key = generator.generateKey();
            File file = dir.resolve("source.json").toFile();
            SourceVault vault = new SourceVault(file, key);

            // A source comes back as it was kept, and the file holds no address in clear.
            String config = "{\"format\":\"xtream\",\"server\":\"http://provider.invalid:8080/\","
                + "\"username\":\"user\",\"password\":\"secret\"}";
            vault.save(config);
            assert config.equals(vault.read()) : "The source did not come back";
            String stored = new String(Files.readAllBytes(file.toPath()), StandardCharsets.ISO_8859_1);
            for (String word : new String[] {"provider.invalid", "secret", "user", "xtream"})
                assert !stored.contains(word) : "An identifier of the source was written in clear";

            // A second save replaces the first, and no temp file is left beside it.
            vault.save("{\"format\":\"url\"}");
            assert "{\"format\":\"url\"}".equals(vault.read()) : "The second save did not replace the first";
            assert !dir.resolve("source.json.new").toFile().exists() : "A temp file was left beside the vault";

            // An empty vault reads as none, and a tampered file is none too, never an error told
            // to the page with what it carries.
            assert vault.clear() : "The vault was not emptied";
            assert vault.read() == null : "An emptied vault read a source";
            vault.save(config);
            byte[] tampered = Files.readAllBytes(file.toPath());
            tampered[tampered.length - 1] ^= 0x01;
            Files.write(file.toPath(), tampered);
            assert vault.read() == null : "A tampered file was read as a source";

            // A source too large for the vault is refused, and nothing beside it is written.
            char[] heavy = new char[SourceVault.CAP + 16];
            Arrays.fill(heavy, 'x');
            boolean refused = false;
            try { vault.save(new String(heavy)); } catch (IOException expected) { refused = true; }
            assert refused : "An oversized source was kept";
            assert !dir.resolve("source.json.new").toFile().exists() : "An oversized save left a temp file";

            // A file that is not the vault's at all is none.
            Files.write(file.toPath(), "not the vault".getBytes(StandardCharsets.UTF_8));
            assert vault.read() == null : "A foreign file was read as a source";
        } finally {
            try (Stream<Path> paths = Files.walk(dir)) {
                paths.sorted(Comparator.reverseOrder()).forEach(path -> path.toFile().delete());
            }
        }
        System.out.println("SourceVaultTest: le coffre de l'application rend sa source, et rien de clair.");
    }
}
