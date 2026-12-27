package io.github.niklas970.faderust.send;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.media.projection.MediaProjectionManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.CheckBox;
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
    private static final int PANEL = Color.rgb(16, 17, 20);
    private static final int BORDER = Color.rgb(52, 55, 60);
    private static final int SIGNAL = Color.rgb(0x5c, 0xcf, 0x6a);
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
    private Button phoneSource;
    private Button micSource;
    private LevelView meter;
    private Button update;
    private Mixer mixer;
    private String download;

    private final Runnable refresh = new Runnable() {
        @Override
        public void run() {
            update();
            ui.postDelayed(this, 80);
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        LinearLayout page = column();
        int pad = dp(20);
        page.setPadding(pad, pad, pad, pad);
        page.addView(text(getString(R.string.app_name), 24, ACCENT));

        pairingView = card();
        pairingView.addView(text(getString(R.string.intro), 15, TEXT));
        address = field(getString(R.string.address), InputType.TYPE_CLASS_TEXT);
        pairingView.addView(address);
        pairingView.addView(button(getString(R.string.search), false, v -> search()));
        computers = new RadioGroup(this);
        pairingView.addView(computers);
        code = field(getString(R.string.code), InputType.TYPE_CLASS_NUMBER);
        pairingView.addView(code);
        pairingView.addView(button(getString(R.string.pair), true, v -> pair()));
        page.addView(pairingView);

        sendingView = column();
        LinearLayout send = card();
        pairedWith = text("", 17, TEXT);
        send.addView(pairedWith);
        LinearLayout sources = new LinearLayout(this);
        sources.setLayoutParams(spaced());
        phoneSource = button(getString(R.string.source_phone), false, v -> choose(false));
        micSource = button(getString(R.string.source_mic), false, v -> choose(true));
        for (Button source : new Button[] {phoneSource, micSource}) {
            source.setLayoutParams(new LinearLayout.LayoutParams(0, dp(48), 1));
            sources.addView(source);
        }
        send.addView(sources);
        meter = new LevelView(this, BORDER, SIGNAL);
        LinearLayout.LayoutParams thin = spaced();
        thin.height = dp(8);
        meter.setLayoutParams(thin);
        send.addView(meter);
        startStop = button("", true, v -> startOrStop());
        send.addView(startStop);
        send.addView(button(getString(R.string.toggle), false, v -> toggle()));
        sendingView.addView(send);

        LinearLayout mixerCard = card();
        mixer = new Mixer(this, network, ui);
        mixerCard.addView(button(getString(R.string.mixer), false, v -> mixer.toggle()));
        mixerCard.addView(mixer.view);
        sendingView.addView(mixerCard);

        LinearLayout settings = card();
        CheckBox auto = new CheckBox(this);
        auto.setText(R.string.auto);
        auto.setTextColor(TEXT);
        auto.setButtonTintList(ColorStateList.valueOf(ACCENT));
        auto.setChecked(Settings.auto(this));
        auto.setOnCheckedChangeListener((box, on) -> Settings.setAuto(this, on));
        settings.addView(auto);
        settings.addView(text(getString(R.string.auto_note), 13, MUTED));
        settings.addView(button(getString(R.string.forget), false, v -> forget()));
        sendingView.addView(settings);
        sendingView.addView(text(getString(R.string.note), 13, MUTED));
        page.addView(sendingView);

        status = text("", 14, MUTED);
        page.addView(status);
        update = button("", true, v -> startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(download))));
        update.setVisibility(View.GONE);
        page.addView(update);
        lookForUpdate();

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(BACKGROUND);
        // Keeps clear of the system bars on Android 15.
        scroll.setFitsSystemWindows(true);
        scroll.addView(page);
        setContentView(scroll);
        boolean started = getClass() == StartActivity.class || Settings.auto(this);
        if (saved == null && started && Pairing.load(this) != null && !CaptureService.running) {
            startOrStop();
        }
    }

    private void choose(boolean microphone) {
        Settings.setMicrophone(this, microphone);
        update();
    }

    private void lookForUpdate() {
        network.execute(() -> {
            Update found = Update.find(this);
            if (found != null) {
                ui.post(() -> {
                    download = found.url;
                    update.setText(getString(R.string.update, found.version));
                    update.setVisibility(View.VISIBLE);
                });
            }
        });
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh.run();
    }

    @Override
    protected void onPause() {
        ui.removeCallbacks(refresh);
        mixer.close();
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
            set(pairedWith, getString(R.string.paired_with, pairing.computer));
            set(startStop, getString(CaptureService.running ? R.string.stop : R.string.start));
            boolean microphone = Settings.microphone(this);
            look(phoneSource, !microphone);
            look(micSource, microphone);
            // The source is chosen before the start.
            phoneSource.setEnabled(!CaptureService.running);
            micSource.setEnabled(!CaptureService.running);
            phoneSource.setAlpha(CaptureService.running && microphone ? 0.4f : 1);
            micSource.setAlpha(CaptureService.running && !microphone ? 0.4f : 1);
            meter.show(CaptureService.level);
        }
        String line = message;
        if (CaptureService.error != null) {
            line = getString(R.string.failed, CaptureService.error);
        } else if (pairing != null && message.isEmpty()) {
            line = CaptureService.running
                    ? getString(R.string.sending, pairing.computer)
                    : getString(R.string.stopped);
        }
        set(status, line);
    }

    /** The window redraws many times a second; unchanged text is left alone. */
    private static void set(TextView view, String text) {
        if (!text.contentEquals(view.getText())) {
            view.setText(text);
        }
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
                    // The number keyboard would stay over the next view.
                    getSystemService(InputMethodManager.class)
                            .hideSoftInputFromWindow(code.getWindowToken(), 0);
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
        record();
    }

    private void record() {
        if (Settings.microphone(this)) {
            startForegroundService(new Intent(this, CaptureService.class)
                    .putExtra(CaptureService.MICROPHONE, true));
            return;
        }
        MediaProjectionManager manager = getSystemService(MediaProjectionManager.class);
        startActivityForResult(manager.createScreenCaptureIntent(), ASK_CAPTURE);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        if (request != ASK_PERMISSIONS) {
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            record();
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
        mixer.close();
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

    private Button button(String label, boolean primary, View.OnClickListener onClick) {
        Button button = new Button(this);
        button.setText(label);
        button.setAllCaps(false);
        button.setStateListAnimator(null);
        button.setOnClickListener(onClick);
        LinearLayout.LayoutParams params = spaced();
        params.height = dp(48);
        button.setLayoutParams(params);
        look(button, primary);
        return button;
    }

    /** Filled orange for the main action, a thin outline for the others. */
    private void look(Button button, boolean filled) {
        if (Boolean.valueOf(filled).equals(button.getTag())) {
            return;
        }
        button.setTag(filled);
        button.setBackground(box(filled ? ACCENT : PANEL, filled ? ACCENT : BORDER));
        button.setTextColor(filled ? BACKGROUND : TEXT);
    }

    private GradientDrawable box(int fill, int line) {
        GradientDrawable box = new GradientDrawable();
        box.setColor(fill);
        box.setStroke(dp(1), line);
        box.setCornerRadius(dp(10));
        return box;
    }

    private LinearLayout card() {
        LinearLayout card = column();
        card.setBackground(box(PANEL, BORDER));
        card.setPadding(dp(16), dp(2), dp(16), dp(16));
        card.setLayoutParams(spaced());
        return card;
    }
}
