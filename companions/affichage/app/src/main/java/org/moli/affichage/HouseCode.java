package org.moli.affichage;

import android.os.Handler;
import android.os.Looper;
import android.webkit.CookieManager;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;
import java.util.function.IntConsumer;
import org.json.JSONObject;

/** Opens a human session on Moli with the house's code, as the dashboard
 *  does, and leaves its cookie in this app's WebView: the display may then
 *  show the cameras of protected rooms. The code is sent once and never kept;
 *  the session lasts what Moli gives it (30 days), on this TV's address only. */
final class HouseCode {
    static final int OK = 0;
    static final int WRONG = 1;
    static final int LOCKED = 2;
    static final int FAILED = 3;

    private HouseCode() {}

    /** Tries the code off the main thread; `done` gets the outcome on it. */
    static void open(Settings settings, String code, IntConsumer done) {
        Handler main = new Handler(Looper.getMainLooper());
        new Thread(() -> {
            int outcome = send(settings, code);
            main.post(() -> done.accept(outcome));
        }, "moli-code").start();
    }

    private static int send(Settings settings, String code) {
        HttpURLConnection http = null;
        try {
            http = (HttpURLConnection) new URL(settings.baseUrl + "/api/session").openConnection();
            http.setConnectTimeout(8_000);
            http.setReadTimeout(8_000);
            http.setInstanceFollowRedirects(false);
            http.setRequestMethod("POST");
            http.setDoOutput(true);
            http.setRequestProperty("content-type", "application/json");
            http.setRequestProperty("x-moli-origin", "ui");
            byte[] body = new JSONObject().put("pin", code.trim()).toString().getBytes(StandardCharsets.UTF_8);
            try (OutputStream out = http.getOutputStream()) {
                out.write(body);
            }
            int status = http.getResponseCode();
            if (status == 401) return WRONG;
            if (status == 429) return LOCKED;
            if (status != 200) return FAILED;
            CookieManager cookies = CookieManager.getInstance();
            boolean kept = false;
            for (Map.Entry<String, List<String>> header : http.getHeaderFields().entrySet()) {
                if (header.getKey() == null || !header.getKey().equalsIgnoreCase("set-cookie")) continue;
                for (String cookie : header.getValue()) {
                    cookies.setCookie(settings.baseUrl, cookie);
                    kept = true;
                }
            }
            cookies.flush();
            drain(http);
            return kept ? OK : FAILED;
        } catch (IOException | org.json.JSONException e) {
            return FAILED;
        } finally {
            if (http != null) http.disconnect();
        }
    }

    private static void drain(HttpURLConnection http) throws IOException {
        try (InputStream in = http.getInputStream()) {
            byte[] skip = new byte[1024];
            while (in.read(skip) > 0) {
                // read to the end, nothing kept
            }
        }
    }
}
