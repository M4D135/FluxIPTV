package org.videolan.libvlc;

/**
 * FLUX does not look for renderers on the network. libVLC still asks Java for this class, and
 * for the two methods below, when it loads: the file VideoLAN ships for them carries a GPL
 * header, so it is left out of the library FLUX builds (scripts/build-android-decoder.sh) and
 * this one, written for FLUX, stands in its place.
 */
public final class RendererDiscoverer {
    public static final class Description {
        public final String name;
        public final String longName;

        Description(String name, String longName) {
            this.name = name;
            this.longName = longName;
        }
    }

    private RendererDiscoverer() {}

    @SuppressWarnings("unused") /* Called by the native library. */
    private static Description createDescriptionFromNative(String name, String longName) {
        return new Description(name, longName);
    }

    @SuppressWarnings("unused") /* Called by the native library. */
    private static RendererItem createItemFromNative(String name, String type, String iconUrl, int flags, long ref) {
        return new RendererItem(name, type, iconUrl, flags, ref);
    }
}
