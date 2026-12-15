package fr.estrasse.flux;

/** Replacing the document cancels its callback but cannot recall a system result. */
public final class FilePickerTest {
    public static void main(String[] args) {
        if (!FilePickerTest.class.desiredAssertionStatus()) throw new AssertionError("Run with -ea");
        FluxActivity.FilePicker picker = new FluxActivity.FilePicker();
        int[] calls = new int[2];
        int old = picker.begin(value -> calls[0]++);
        int[] duplicate = {0};
        assert picker.begin(value -> duplicate[0]++) < 0 && duplicate[0] == 1;
        assert picker.pending(old);
        picker.finish(null);
        int current = picker.begin(value -> calls[1]++);
        assert !picker.pending(old) && picker.pending(current);
        assert calls[0] == 1 && calls[1] == 0;
        picker.finish(null);
        picker.finish(null);
        assert !picker.pending(current) && calls[1] == 1;
        FluxActivity.FilePicker recreated = new FluxActivity.FilePicker();
        int next = recreated.begin(value -> {});
        assert next >= 0 && next <= 65535 && !recreated.pending(old);
        recreated.abandon();
        assert !recreated.pending(next);
        System.out.println("FilePickerTest: OK");
    }
}
