package org.moli.affichage;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.WindowManager;

/** The display as the screensaver shows it, opened by the app's icon (or the
 *  setup's Preview); Back closes it, OK opens the setup (some TVs show only one
 *  icon per app, and not the setup's). Not set up yet: the setup opens instead. */
public final class PreviewActivity extends Activity {
    private DisplayWebView view;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        Settings settings = Settings.read(this);
        if (settings == null) {
            startActivity(new Intent(this, SetupActivity.class));
            finish();
            return;
        }
        view = new DisplayWebView(this, settings);
        setContentView(view);
    }

    private static boolean isOk(int key) {
        return key == KeyEvent.KEYCODE_DPAD_CENTER || key == KeyEvent.KEYCODE_ENTER || key == KeyEvent.KEYCODE_NUMPAD_ENTER;
    }

    @Override public boolean onKeyDown(int key, KeyEvent event) {
        if (!isOk(key)) return super.onKeyDown(key, event);
        event.startTracking();
        return true;
    }

    // Only a press that began here: not the end of the one that opened the app.
    @Override public boolean onKeyUp(int key, KeyEvent event) {
        if (!isOk(key) || !event.isTracking() || event.isCanceled()) return super.onKeyUp(key, event);
        startActivity(new Intent(this, SetupActivity.class).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP));
        finish();
        return true;
    }

    @Override protected void onDestroy() {
        if (view != null) view.release();
        super.onDestroy();
    }
}
