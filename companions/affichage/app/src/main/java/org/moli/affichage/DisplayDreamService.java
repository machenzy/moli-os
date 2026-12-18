package org.moli.affichage;

import android.service.dreams.DreamService;

/** The screensaver, chosen in Android's settings. Not interactive: any key
 *  or touch ends it, so nothing on the page can be pressed. */
public final class DisplayDreamService extends DreamService {
    private DisplayWebView view;

    @Override public void onAttachedToWindow() {
        super.onAttachedToWindow();
        setInteractive(false);
        setFullscreen(true);
        setScreenBright(true);
        Settings settings = Settings.read(this);
        if (settings == null) {
            finish();
            return;
        }
        view = new DisplayWebView(this, settings);
        setContentView(view);
    }

    private void release() {
        if (view != null) {
            view.release();
            view = null;
        }
    }

    @Override public void onDreamingStopped() {
        release();
        super.onDreamingStopped();
    }

    @Override public void onDetachedFromWindow() {
        release();
        super.onDetachedFromWindow();
    }
}
