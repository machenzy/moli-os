package org.moli.affichage;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import java.util.regex.Pattern;

/** What this screen shows: Moli's local address and the display's name. */
final class Settings {
    private static final String FILE = "affichage";
    /** http(s)://host[:port], nothing after: no path, query, user or fragment. */
    private static final Pattern ORIGIN = Pattern.compile("^https?://[A-Za-z0-9.-]{1,253}(:[0-9]{1,5})?$");
    private static final Pattern NAME = Pattern.compile("^[A-Za-z0-9][A-Za-z0-9_-]{0,39}$");

    final String baseUrl;
    final String display;

    private Settings(String baseUrl, String display) {
        this.baseUrl = baseUrl;
        this.display = display;
    }

    static String cleanOrigin(String text) {
        if (text == null) return null;
        String origin = text.trim();
        while (origin.endsWith("/")) origin = origin.substring(0, origin.length() - 1);
        return ORIGIN.matcher(origin).matches() ? origin : null;
    }

    /** The name, or "" (the house's first display), or null when not valid. */
    static String cleanName(String text) {
        String name = text == null ? "" : text.trim();
        return name.isEmpty() || NAME.matcher(name).matches() ? name : null;
    }

    static Settings read(Context context) {
        SharedPreferences prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE);
        String origin = cleanOrigin(prefs.getString("baseUrl", null));
        String name = cleanName(prefs.getString("display", ""));
        return origin == null || name == null ? null : new Settings(origin, name);
    }

    /** Saves both, or nothing when one is not valid. */
    static boolean save(Context context, String baseUrl, String display) {
        String origin = cleanOrigin(baseUrl);
        String name = cleanName(display);
        if (origin == null || name == null) return false;
        return context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit()
                .putString("baseUrl", origin).putString("display", name).commit();
    }

    /** The page: Moli's dashboard at `#/affichage/<name>`. */
    String page() {
        return baseUrl + "/#/affichage" + (display.isEmpty() ? "" : "/" + Uri.encode(display));
    }

    /** Whether an address stays on Moli (the only site this screen opens). */
    boolean isMoli(Uri uri) {
        Uri base = Uri.parse(baseUrl);
        return uri != null && base.getScheme().equals(uri.getScheme())
                && base.getHost().equalsIgnoreCase(String.valueOf(uri.getHost()))
                && base.getPort() == uri.getPort();
    }
}
