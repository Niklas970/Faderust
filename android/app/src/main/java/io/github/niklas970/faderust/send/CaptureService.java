package io.github.niklas970.faderust.send;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioPlaybackCaptureConfiguration;
import android.media.AudioRecord;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.view.KeyEvent;

/** Records what the phone plays and sends it, also with the screen off. */
public class CaptureService extends Service {
    static final String STOP = "stop";
    static final String RESULT_CODE = "code";
    static final String RESULT_DATA = "data";
    private static final String CHANNEL = "sending";
    private static final int RATE = 48_000;
    /** 10 ms of stereo. */
    private static final int STEP = RATE / 100 * 2;

    /** For the window: whether sound is being sent, and the last error. */
    static volatile boolean running;
    static volatile String error;

    private volatile boolean wanted;
    private Thread thread;
    private MediaProjection projection;

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null || STOP.equals(intent.getAction())) {
            stopSelf();
            return START_NOT_STICKY;
        }
        if (thread != null) {
            return START_NOT_STICKY;
        }
        // Android wants the notification up before the projection is taken.
        startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
        Pairing pairing = Pairing.load(this);
        Intent data = intent.getParcelableExtra(RESULT_DATA);
        if (pairing == null || data == null) {
            stopSelf();
            return START_NOT_STICKY;
        }
        MediaProjectionManager manager = getSystemService(MediaProjectionManager.class);
        projection = manager.getMediaProjection(intent.getIntExtra(RESULT_CODE, Activity.RESULT_CANCELED), data);
        if (projection == null) {
            stopSelf();
            return START_NOT_STICKY;
        }
        projection.registerCallback(new MediaProjection.Callback() {
            @Override
            public void onStop() {
                stopSelf();
            }
        }, new Handler(Looper.getMainLooper()));
        error = null;
        wanted = true;
        running = true;
        thread = new Thread(() -> send(pairing), "faderust-send");
        thread.start();
        return START_NOT_STICKY;
    }

    private void send(Pairing pairing) {
        PowerManager.WakeLock awake = getSystemService(PowerManager.class)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "faderust:send");
        AudioRecord record = null;
        long link = 0;
        try {
            awake.acquire();
            link = Native.open(pairing.address(), pairing.token, pairing.key);
            record = recorder();
            record.startRecording();
            short[] samples = new short[STEP];
            while (wanted) {
                int n = record.read(samples, 0, STEP);
                if (n < 0) {
                    throw new IllegalStateException("AudioRecord " + n);
                }
                media(Native.push(link, samples, n));
            }
        } catch (Exception e) {
            error = e.getMessage();
        } finally {
            if (record != null) {
                record.release();
            }
            if (link != 0) {
                Native.close(link);
            }
            if (awake.isHeld()) {
                awake.release();
            }
            running = false;
            stopSelf();
        }
    }

    private AudioRecord recorder() {
        AudioPlaybackCaptureConfiguration capture = new AudioPlaybackCaptureConfiguration.Builder(projection)
                .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                .addMatchingUsage(AudioAttributes.USAGE_GAME)
                .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
                .build();
        AudioFormat format = new AudioFormat.Builder()
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .setSampleRate(RATE)
                .setChannelMask(AudioFormat.CHANNEL_IN_STEREO)
                .build();
        int smallest = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_STEREO,
                AudioFormat.ENCODING_PCM_16BIT);
        return new AudioRecord.Builder()
                .setAudioFormat(format)
                .setBufferSizeInBytes(Math.max(smallest * 2, STEP * 2 * 4))
                .setAudioPlaybackCaptureConfig(capture)
                .build();
    }

    /** Faderust's pause button: works on whatever player is active. */
    private void media(int command) {
        if (command == 0) {
            return;
        }
        int key = command == 1 ? KeyEvent.KEYCODE_MEDIA_PAUSE
                : command == 2 ? KeyEvent.KEYCODE_MEDIA_PLAY
                : KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE;
        AudioManager audio = getSystemService(AudioManager.class);
        audio.dispatchMediaKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, key));
        audio.dispatchMediaKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, key));
    }

    private Notification notification() {
        getSystemService(NotificationManager.class).createNotificationChannel(new NotificationChannel(
                CHANNEL, getString(R.string.channel), NotificationManager.IMPORTANCE_LOW));
        PendingIntent open = PendingIntent.getActivity(this, 0,
                new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE);
        PendingIntent stop = PendingIntent.getService(this, 1,
                new Intent(this, CaptureService.class).setAction(STOP), PendingIntent.FLAG_IMMUTABLE);
        Pairing pairing = Pairing.load(this);
        String text = getString(R.string.sending, pairing == null ? "?" : pairing.computer);
        return new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_lock_silent_mode_off)
                .setContentTitle(text)
                .setContentIntent(open)
                .setOngoing(true)
                .addAction(new Notification.Action.Builder(null, getString(R.string.stop), stop).build())
                .build();
    }

    @Override
    public void onDestroy() {
        wanted = false;
        if (thread != null && thread != Thread.currentThread()) {
            try {
                thread.join(1000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
        if (projection != null) {
            projection.stop();
        }
        super.onDestroy();
    }
}
