package fr.estrasse.flux;

public final class RendererRecoveryTest {
    private static void expect(boolean expected, boolean actual, String label) {
        if (expected != actual) throw new AssertionError(label);
    }
    public static void main(String[] args) {
        RendererRecovery a = new RendererRecovery();
        expect(true, a.allowAutomatic(2_000), "first exit after starting the device");
        expect(false, a.allowAutomatic(7_000), "second exit after recreating the Activity");
        expect(false, a.allowAutomatic(9_000), "extra exit or failed manual retry");
        expect(false, a.allowAutomatic(68_999), "last millisecond of the quiet period");
        expect(true, a.allowAutomatic(128_999), "a new burst after a full quiet minute");
        expect(false, a.allowAutomatic(128_999), "two callbacks on the same tick do not reopen twice");
        expect(true, a.allowAutomatic(5), "timer reset does not disable recovery forever");
        System.out.println("PASS: renderer recovery is bounded across recreated activities");
    }
}
