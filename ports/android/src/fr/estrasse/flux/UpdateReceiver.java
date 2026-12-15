package fr.estrasse.flux;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

/**
 * What Android answers to an update started by `UpdateAccess`, and the
 * return of the application once it has been replaced ("direct update et
 * restart autonome", David, 2/12).
 */
public final class UpdateReceiver extends BroadcastReceiver {
    @Override public void onReceive(Context context, Intent intent) {
        String action = intent.getAction();
        if (Intent.ACTION_MY_PACKAGE_REPLACED.equals(action)) {
            // Only the update that the application made of itself brings it
            // back: one made by a store, or from a computer, leaves it closed.
            if (UpdateAccess.DIRECT && UpdateAccess.wasReplacingItself(context)) open(context);
            return;
        }
        if (!UpdateAccess.STATUS.equals(action)) return;
        int id = intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1);
        if (!UpdateAccess.currentSession(context, id)) return;
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            // Android asks its owner: an application that was never allowed
            // to install packages, or an Android older than the 12.
            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm == null) {
                UpdateAccess.cancelConfirmation(context, id, UpdateFailure.UNKNOWN, "no confirmation to show");
                return;
            }
            UpdateAccess.report("confirming");
            try { context.startActivity(confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); }
            catch (RuntimeException refused) {
                UpdateAccess.cancelConfirmation(context, id, UpdateFailure.BLOCKED, refused.getClass().getSimpleName());
            }
        } else if (status != PackageInstaller.STATUS_SUCCESS) {
            UpdateAccess.wasReplacingItself(context);
            // What Android says of its refusal is kept: the page tells it ("maj sur android probleme", David, 9/12).
            String said = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
            String why = UpdateFailure.ofInstaller(status, said);
            if (UpdateFailure.STORAGE.equals(why)) UpdateAccess.room(context.getCacheDir().getUsableSpace());
            UpdateAccess.fail(why, said);
        }
    }

    /**
     * Opens the new build. Android lets an application that was just replaced
     * come back by itself up to Android 9; from Android 10 it may refuse an
     * application that has nothing on screen, which then stays closed until
     * its owner opens it again.
     */
    private static void open(Context context) {
        Intent launch = context.getPackageManager().getLeanbackLaunchIntentForPackage(context.getPackageName());
        if (launch == null) launch = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        if (launch == null) return;
        try { context.startActivity(launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); }
        catch (RuntimeException refused) { /* closed until it is opened again */ }
    }
}
