package io.github.niklas970.faderust.send;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.media.projection.MediaProjectionManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** The one screen: pair once, then start and stop. */
public class MainActivity extends Activity {
    private static final int ASK_PERMISSIONS = 1;
    private static final int ASK_CAPTURE = 2;
    /** Faderust's colors. */
    private static final int BACKGROUND = Color.rgb(0, 0, 0);
    private static final int TEXT = Color.rgb(236, 236, 236);
    private static final int MUTED = Color.rgb(140, 144, 151);
    private static final int ACCENT = Color.rgb(0xff, 0x8a, 0x1f);

    private final ExecutorService network = Executors.newSingleThreadExecutor();
    private final Handler ui = new Handler(Looper.getMainLooper());
    private final List<String[]> found = new ArrayList<>();

    private LinearLayout pairingView;
    private LinearLayout sendingView;
    private RadioGroup computers;
    private EditText address;
    private EditText code;
    private Button startStop;
    private TextView pairedWith;
    private TextView status;
    private String message = "";

    private final Runnable refresh = new Runnable() {
        @Override
        public void run() {
            update();
            ui.postDelayed(this, 500);
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        LinearLayout page = column();
        int pad = dp(20);
        page.setPadding(pad, pad, pad, pad);
        page.addView(text(getString(R.string.app_name), 24, ACCENT));

        pairingView = column();
        pairingView.addView(text(getString(R.string.intro), 15, TEXT));
        address = field(getString(R.string.address), InputType.TYPE_CLASS_TEXT);
        pairingView.addView(address);
        pairingView.addView(button(getString(R.string.search), v -> search()));
        computers = new RadioGroup(this);
        pairingView.addView(computers);
        code = field(getString(R.string.code), InputType.TYPE_CLASS_NUMBER);
        pairingView.addView(code);
        pairingView.addView(button(getString(R.string.pair), v -> pair()));
        page.addView(pairingView);

        sendingView = column();
        pairedWith = text("", 17, TEXT);
        sendingView.addView(pairedWith);
        startStop = button("", v -> startOrStop());
        sendingView.addView(startStop);
        sendingView.addView(button(getString(R.string.toggle), v -> toggle()));
        sendingView.addView(button(getString(R.string.forget), v -> forget()));
        sendingView.addView(text(getString(R.string.note), 13, MUTED));
        page.addView(sendingView);

        status = text("", 14, MUTED);
        page.addView(status);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(BACKGROUND);
        // Keeps clear of the system bars on Android 15.
        scroll.setFitsSystemWindows(true);
        scroll.addView(page);
        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh.run();
    }

    @Override
    protected void onPause() {
        ui.removeCallbacks(refresh);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        network.shutdown();
        super.onDestroy();
    }

    private void update() {
        Pairing pairing = Pairing.load(this);
        pairingView.setVisibility(pairing == null ? View.VISIBLE : View.GONE);
        sendingView.setVisibility(pairing == null ? View.GONE : View.VISIBLE);
        if (pairing != null) {
            pairedWith.setText(getString(R.string.paired_with, pairing.computer));
            startStop.setText(CaptureService.running ? R.string.stop : R.string.start);
        }
        String line = message;
        if (CaptureService.error != null) {
            line = getString(R.string.failed, CaptureService.error);
        } else if (pairing != null && message.isEmpty()) {
            line = CaptureService.running
                    ? getString(R.string.sending, pairing.computer)
                    : getString(R.string.stopped);
        }
        status.setText(line);
    }

    private void say(String text) {
        message = text;
        update();
    }

    private void fail(Exception e) {
        ui.post(() -> say(getString(R.string.failed, e.getMessage())));
    }

    private void search() {
        String extra = address.getText().toString().trim();
        say(getString(R.string.searching));
        network.execute(() -> {
            try {
                String answer = Native.search(extra);
                ui.post(() -> show(answer));
            } catch (Exception e) {
                fail(e);
            }
        });
    }

    private void show(String answer) {
        found.clear();
        computers.removeAllViews();
        for (String line : answer.split("\n")) {
            String[] computer = line.split("\t");
            if (computer.length != 2) {
                continue;
            }
            RadioButton choice = new RadioButton(this);
            choice.setId(View.generateViewId());
            choice.setText(computer[0] + " (" + computer[1] + ")");
            choice.setTextColor(TEXT);
            choice.setButtonTintList(ColorStateList.valueOf(ACCENT));
            found.add(computer);
            computers.addView(choice);
        }
        if (!found.isEmpty()) {
            computers.check(computers.getChildAt(0).getId());
        }
        say(found.isEmpty() ? getString(R.string.not_found) : "");
    }

    private void pair() {
        int chosen = computers.indexOfChild(computers.findViewById(computers.getCheckedRadioButtonId()));
        String digits = code.getText().toString().trim();
        if (chosen < 0 || digits.isEmpty()) {
            say(getString(R.string.choose_first));
            return;
        }
        String[] computer = found.get(chosen);
        network.execute(() -> {
            try {
                String[] pairing = Native.pair(computer[1], computer[0], digits, Build.MODEL).split("\t");
                ui.post(() -> {
                    Pairing.save(this, computer[0], computer[1], pairing[0], pairing[1]);
                    code.setText("");
                    say("");
                });
            } catch (Exception e) {
                fail(e);
            }
        });
    }

    private void startOrStop() {
        CaptureService.error = null;
        say("");
        if (CaptureService.running) {
            stopService(new Intent(this, CaptureService.class));
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            String[] wanted = Build.VERSION.SDK_INT >= 33
                    ? new String[] {Manifest.permission.RECORD_AUDIO, Manifest.permission.POST_NOTIFICATIONS}
                    : new String[] {Manifest.permission.RECORD_AUDIO};
            requestPermissions(wanted, ASK_PERMISSIONS);
            return;
        }
        askToCapture();
    }

    private void askToCapture() {
        MediaProjectionManager manager = getSystemService(MediaProjectionManager.class);
        startActivityForResult(manager.createScreenCaptureIntent(), ASK_CAPTURE);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        if (request != ASK_PERMISSIONS) {
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            askToCapture();
        } else {
            say(getString(R.string.need_audio));
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request == ASK_CAPTURE && result == RESULT_OK && data != null) {
            startForegroundService(new Intent(this, CaptureService.class)
                    .putExtra(CaptureService.RESULT_CODE, result)
                    .putExtra(CaptureService.RESULT_DATA, data));
        }
    }

    private void toggle() {
        Pairing pairing = Pairing.load(this);
        if (pairing == null) {
            return;
        }
        network.execute(() -> {
            try {
                Native.toggle(pairing.address(), pairing.token, pairing.key);
            } catch (Exception e) {
                fail(e);
            }
        });
    }

    private void forget() {
        stopService(new Intent(this, CaptureService.class));
        Pairing.forget(this);
        CaptureService.error = null;
        say("");
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private LinearLayout column() {
        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        return column;
    }

    private LinearLayout.LayoutParams spaced() {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        params.topMargin = dp(14);
        return params;
    }

    private TextView text(String content, int size, int color) {
        TextView view = new TextView(this);
        view.setText(content);
        view.setTextSize(size);
        view.setTextColor(color);
        view.setLayoutParams(spaced());
        return view;
    }

    private EditText field(String hint, int type) {
        EditText field = new EditText(this);
        field.setHint(hint);
        field.setInputType(type);
        field.setSingleLine();
        field.setTextColor(TEXT);
        field.setHintTextColor(MUTED);
        field.setBackgroundTintList(ColorStateList.valueOf(ACCENT));
        field.setLayoutParams(spaced());
        return field;
    }

    private Button button(String label, View.OnClickListener onClick) {
        Button button = new Button(this);
        button.setText(label);
        button.setAllCaps(false);
        button.setTextColor(BACKGROUND);
        button.setBackgroundTintList(ColorStateList.valueOf(ACCENT));
        button.setOnClickListener(onClick);
        button.setLayoutParams(spaced());
        return button;
    }
}
