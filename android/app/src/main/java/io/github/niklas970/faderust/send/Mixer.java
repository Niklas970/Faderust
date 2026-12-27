package io.github.niklas970.faderust.send;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.os.Handler;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.SeekBar;
import android.widget.TextView;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;

/** Faderust's faders and mutes, shown and moved from the phone. */
final class Mixer {
    /** The faders run from here to +12 dB. */
    private static final int FLOOR = -60;
    private static final int TOP = 12;
    private static final long EVERY_MS = 2000;
    private static final int TEXT = Color.rgb(236, 236, 236);
    private static final int ACCENT = Color.rgb(0xff, 0x8a, 0x1f);

    final LinearLayout view;
    private final Context context;
    private final ExecutorService network;
    private final Handler ui;
    private final TextView note;
    private final List<Row> rows = new ArrayList<>();
    private String names = "";
    private String address;
    private boolean open;
    private boolean dragging;

    private static final class Row {
        String kind;
        String number;
        boolean muted;
        Button mute;
        SeekBar fader;
    }

    private final Runnable poll = new Runnable() {
        @Override
        public void run() {
            if (open) {
                if (!dragging) {
                    ask("GET");
                }
                ui.postDelayed(this, EVERY_MS);
            }
        }
    };

    Mixer(Context context, ExecutorService network, Handler ui) {
        this.context = context;
        this.network = network;
        this.ui = ui;
        view = new LinearLayout(context);
        view.setOrientation(LinearLayout.VERTICAL);
        view.setVisibility(View.GONE);
        note = label("");
        view.addView(note);
    }

    void toggle() {
        if (open) {
            close();
            return;
        }
        open = true;
        address = null;
        view.setVisibility(View.VISIBLE);
        say(context.getString(R.string.mixer_wait));
        poll.run();
    }

    void close() {
        open = false;
        ui.removeCallbacks(poll);
        view.setVisibility(View.GONE);
    }

    private void say(String text) {
        note.setText(text);
        note.setVisibility(text.isEmpty() ? View.GONE : View.VISIBLE);
    }

    private void ask(String command) {
        Pairing pairing = Pairing.load(context);
        if (pairing == null) {
            return;
        }
        network.execute(() -> {
            try {
                // Searching takes seconds: once per opening, not per command.
                if (address == null) {
                    address = pairing.address();
                }
                String answer = Native.mix(address, pairing.token, pairing.key, command);
                ui.post(() -> show(answer));
            } catch (IOException e) {
                address = null;
                ui.post(() -> say(context.getString(R.string.failed, e.getMessage())));
            }
        });
    }

    private void show(String answer) {
        List<String[]> strips = new ArrayList<>();
        StringBuilder now = new StringBuilder();
        for (String line : answer.split("\n")) {
            String[] strip = line.split("\t", 5);
            if (strip.length == 5) {
                strips.add(strip);
                now.append(strip[0]).append(strip[1]).append(strip[4]).append('\n');
            }
        }
        say("");
        if (!now.toString().equals(names)) {
            names = now.toString();
            build(strips);
        }
        if (dragging) {
            return;
        }
        for (int i = 0; i < rows.size() && i < strips.size(); i++) {
            Row row = rows.get(i);
            row.fader.setProgress(Math.round(Float.parseFloat(strips.get(i)[2])) - FLOOR);
            row.muted = strips.get(i)[3].equals("1");
            row.mute.setText(row.muted ? R.string.muted : R.string.mute);
            row.mute.setTextColor(row.muted ? ACCENT : TEXT);
        }
    }

    private void build(List<String[]> strips) {
        view.removeViews(1, view.getChildCount() - 1);
        rows.clear();
        for (String[] strip : strips) {
            Row row = new Row();
            row.kind = strip[0].equals("O") ? "OUT" : "IN";
            row.number = strip[1];
            LinearLayout head = new LinearLayout(context);
            TextView name = label(strip[4]);
            name.setLayoutParams(new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1));
            head.addView(name);
            row.mute = new Button(context);
            row.mute.setAllCaps(false);
            row.mute.setBackgroundColor(Color.TRANSPARENT);
            row.mute.setOnClickListener(v -> ask(row.kind + "MUTE " + row.number + (row.muted ? " 0" : " 1")));
            head.addView(row.mute);
            view.addView(head);
            row.fader = new SeekBar(context);
            row.fader.setMax(TOP - FLOOR);
            row.fader.setProgressTintList(ColorStateList.valueOf(ACCENT));
            row.fader.setThumbTintList(ColorStateList.valueOf(ACCENT));
            row.fader.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
                @Override
                public void onProgressChanged(SeekBar bar, int progress, boolean fromUser) {}

                @Override
                public void onStartTrackingTouch(SeekBar bar) {
                    dragging = true;
                }

                @Override
                public void onStopTrackingTouch(SeekBar bar) {
                    dragging = false;
                    ask(row.kind + " " + row.number + " " + (bar.getProgress() + FLOOR));
                }
            });
            view.addView(row.fader);
            rows.add(row);
        }
    }

    private TextView label(String content) {
        TextView label = new TextView(context);
        label.setText(content);
        label.setTextSize(15);
        label.setTextColor(TEXT);
        return label;
    }
}
