package io.github.niklas970.faderust.send;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Scanner;

/**
 * Looks for a newer APK in the latest release. Android itself checks that an
 * update is signed with the same key as the installed app.
 */
final class Update {
    private static final String LATEST = "https://api.github.com/repos/Niklas970/faderust/releases/latest";
    private static final String ASSET = "faderust-send-android.apk";

    final String version;
    final String url;

    private Update(String version, String url) {
        this.version = version;
        this.url = url;
    }

    /** Null when there is nothing newer, or nobody answers. Blocks. */
    static Update find(Context context) {
        try {
            String mine = context.getPackageManager()
                    .getPackageInfo(context.getPackageName(), 0).versionName;
            HttpURLConnection link = (HttpURLConnection) new URL(LATEST).openConnection();
            link.setConnectTimeout(5000);
            link.setReadTimeout(5000);
            try (InputStream in = link.getInputStream();
                    Scanner all = new Scanner(in, StandardCharsets.UTF_8.name())) {
                JSONObject release = new JSONObject(all.useDelimiter("\\A").next());
                String version = release.getString("tag_name").replaceFirst("^v", "");
                if (!newer(version, mine)) {
                    return null;
                }
                JSONArray assets = release.getJSONArray("assets");
                for (int i = 0; i < assets.length(); i++) {
                    JSONObject asset = assets.getJSONObject(i);
                    if (ASSET.equals(asset.getString("name"))) {
                        return new Update(version, asset.getString("browser_download_url"));
                    }
                }
            }
        } catch (Exception ignored) {
            // No network or an unexpected answer: no update to offer.
        }
        return null;
    }

    static boolean newer(String there, String here) {
        String[] a = there.split("\\.");
        String[] b = here.split("\\.");
        for (int i = 0; i < Math.max(a.length, b.length); i++) {
            int x = i < a.length ? Integer.parseInt(a[i]) : 0;
            int y = i < b.length ? Integer.parseInt(b[i]) : 0;
            if (x != y) {
                return x > y;
            }
        }
        return false;
    }
}
