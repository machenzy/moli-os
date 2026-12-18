package org.moli.affichage;

import android.app.Activity;
import android.os.Bundle;
import android.view.WindowManager;

/** The display as the screensaver shows it; Back closes it. */
public final class PreviewActivity extends Activity {
    private DisplayWebView view;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        Settings settings = Settings.read(this);
        if (settings == null) {
            finish();
            return;
        }
        view = new DisplayWebView(this, settings);
        setContentView(view);
    }

    @Override protected void onDestroy() {
        if (view != null) view.release();
        super.onDestroy();
    }
}
