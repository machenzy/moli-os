package org.moli.affichage;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Color;
import android.os.Handler;
import android.os.Looper;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/** Moli's display page, and nothing else: no other site, no file, no bridge
 *  to Android. The page itself is read only (inert). Reloaded when Moli
 *  could not be reached, and every six hours (a new version of the dashboard). */
@SuppressLint("ViewConstructor")
final class DisplayWebView extends WebView {
    private static final long RETRY_MS = 30_000;
    private static final long REFRESH_MS = 6 * 3_600_000L;

    private final Settings settings;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable reload = this::open;
    private final Runnable refresh = new Runnable() {
        @Override public void run() {
            open();
            handler.postDelayed(this, REFRESH_MS);
        }
    };

    @SuppressLint("SetJavaScriptEnabled")
    DisplayWebView(Context context, Settings settings) {
        super(context);
        this.settings = settings;
        setBackgroundColor(Color.rgb(13, 16, 22));
        setFocusable(false);
        WebSettings web = getSettings();
        web.setJavaScriptEnabled(true);
        web.setDomStorageEnabled(true);
        web.setAllowFileAccess(false);
        web.setAllowContentAccess(false);
        web.setGeolocationEnabled(false);
        web.setSupportMultipleWindows(false);
        web.setJavaScriptCanOpenWindowsAutomatically(false);
        web.setMediaPlaybackRequiresUserGesture(true);
        setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                // Only Moli's own pages: a link elsewhere opens nothing.
                return !settings.isMoli(request.getUrl());
            }

            @Override public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                if (request.isForMainFrame()) retry();
            }
        });
        open();
        handler.postDelayed(refresh, REFRESH_MS);
    }

    private void open() {
        handler.removeCallbacks(reload);
        loadUrl(settings.page());
    }

    private void retry() {
        handler.removeCallbacks(reload);
        loadDataWithBaseURL(null, "<body style='background:#0d1016;color:#8a93a6;font:24px sans-serif;display:grid;place-content:center;height:90vh'>"
                + android.text.Html.escapeHtml(getContext().getString(R.string.unreachable)) + "</body>", "text/html", "utf-8", null);
        handler.postDelayed(reload, RETRY_MS);
    }

    void release() {
        handler.removeCallbacksAndMessages(null);
        stopLoading();
        destroy();
    }
}
