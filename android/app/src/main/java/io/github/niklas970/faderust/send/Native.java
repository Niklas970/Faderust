package io.github.niklas970.faderust.send;

import java.io.IOException;

/** The Rust core (crates/android). */
final class Native {
    static {
        System.loadLibrary("faderust_android");
    }

    /** Computers running Faderust, one "name\taddress" per line. */
    static native String search(String extraIp) throws IOException;

    /** Returns "token\tkey". */
    static native String pair(String ip, String computer, String code, String sender) throws IOException;

    static native long open(String ip, String token, String key) throws IOException;

    /** Returns what Faderust asks for: 0 nothing, 1 pause, 2 play, 3 toggle. */
    static native int push(long handle, short[] samples, int len);

    static native void close(long handle);

    static native void toggle(String ip, String token, String key) throws IOException;

    /** Sends a mixer command; one line per strip: kind, number, dB, muted, name. */
    static native String mix(String ip, String token, String key, String command) throws IOException;

    private Native() {}
}
