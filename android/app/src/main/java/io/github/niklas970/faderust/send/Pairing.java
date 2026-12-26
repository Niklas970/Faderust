package io.github.niklas970.faderust.send;

import android.content.Context;
import android.content.SharedPreferences;

import java.io.IOException;

/** The computer this phone is paired with. */
final class Pairing {
    final String computer;
    final String ip;
    final String token;
    final String key;

    private Pairing(String computer, String ip, String token, String key) {
        this.computer = computer;
        this.ip = ip;
        this.token = token;
        this.key = key;
    }

    private static SharedPreferences store(Context context) {
        return context.getSharedPreferences("pairing", Context.MODE_PRIVATE);
    }

    static Pairing load(Context context) {
        SharedPreferences s = store(context);
        String computer = s.getString("computer", null);
        if (computer == null) {
            return null;
        }
        return new Pairing(computer, s.getString("ip", ""), s.getString("token", ""), s.getString("key", ""));
    }

    static void save(Context context, String computer, String ip, String token, String key) {
        store(context).edit()
                .putString("computer", computer)
                .putString("ip", ip)
                .putString("token", token)
                .putString("key", key)
                .apply();
    }

    static void forget(Context context) {
        store(context).edit().clear().apply();
    }

    /**
     * Where the computer is now: routers hand out new addresses, so it is
     * searched by name. The saved address is the fallback. Blocks for seconds.
     */
    String address() {
        try {
            for (String line : Native.search(ip).split("\n")) {
                String[] found = line.split("\t");
                if (found.length == 2 && found[0].equals(computer)) {
                    return found[1];
                }
            }
        } catch (IOException ignored) {
            // The saved address is still worth a try.
        }
        return ip;
    }
}
