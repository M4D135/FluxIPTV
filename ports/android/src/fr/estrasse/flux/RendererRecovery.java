package fr.estrasse.flux;

/** One automatic retry per burst of renderer exits, across Activity recreation. */
final class RendererRecovery {
    private static final long QUIET_MILLIS = 60_000L;
    private long lastExit = Long.MIN_VALUE;

    boolean allowAutomatic(long elapsedMillis) {
        boolean quiet = lastExit == Long.MIN_VALUE || elapsedMillis < lastExit ||
            elapsedMillis - lastExit >= QUIET_MILLIS;
        lastExit = elapsedMillis;
        return quiet;
    }
}
