package org.moli.affichage;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.WindowManager;

/** The display as the screensaver shows it, opened by the app's icon (or the
 *  setup's Preview); Back closes it. Not set up yet: the setup opens instead. */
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

    @Override protected void onDestroy() {
        if (view != null) view.release();
        super.onDestroy();
    }
}
