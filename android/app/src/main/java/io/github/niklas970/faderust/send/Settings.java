package io.github.niklas970.faderust.send;

import android.content.Context;
import android.content.SharedPreferences;

/** What the user chose; the pairing is kept in {@link Pairing}. */
final class Settings {
    private static SharedPreferences store(Context context) {
        return context.getSharedPreferences("settings", Context.MODE_PRIVATE);
    }

    static boolean microphone(Context context) {
        return store(context).getBoolean("microphone", false);
    }

    static void setMicrophone(Context context, boolean on) {
        store(context).edit().putBoolean("microphone", on).apply();
    }

    static boolean auto(Context context) {
        return store(context).getBoolean("auto", false);
    }

    static void setAuto(Context context, boolean on) {
        store(context).edit().putBoolean("auto", on).apply();
    }

    private Settings() {}
}
