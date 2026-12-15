package fr.estrasse.flux;

/** Drive the VLC output events and the page's polls without loading a decoder. */
public final class VideoOutputTest {
    public static void main(String[] args) {
        if (!VideoOutputTest.class.desiredAssertionStatus()) throw new AssertionError("Run with -ea");
        VlcPlayer.VideoOutput output = new VlcPlayer.VideoOutput();
        output.count(1);
        assert output.present();
        output.count(0);
        assert !output.present();
        assert !output.lost(false, 0); // No first frame yet.
        assert !output.lost(true, 50000);
        assert !output.lost(true, 55000);
        output.count(2); // Change of resolution.
        assert !output.lost(true, 70000);
        output.count(0);
        assert !output.lost(true, 80000);
        output.count(0); // A duplicate event must not restart the wait.
        assert output.lost(true, 92000);
        output.count(1);
        output.count(0);
        assert !output.lost(true, 95000);
        assert !output.lost(false, 99000); // Pause, seek or buffering.
        assert !output.lost(true, 160000);
        assert output.lost(true, 172000);
        output.reset();
        assert !output.present() && !output.lost(true, 200000);
        System.out.println("VideoOutputTest: OK");
    }
}
