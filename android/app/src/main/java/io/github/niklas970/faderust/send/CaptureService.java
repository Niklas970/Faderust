package io.github.niklas970.faderust.send;

import android.annotation.SuppressLint;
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
import android.media.MediaRecorder;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.Build;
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
    /** True: send the microphone instead of what the phone plays. */
    static final String MICROPHONE = "microphone";
    private static final String CHANNEL = "sending";
    private static final int RATE = 48_000;
    /** 10 ms of stereo. */
    private static final int STEP = RATE / 100 * 2;

    /** For the window: whether sound is being sent, and the last error. */
    static volatile boolean running;
    static volatile String error;
    /** The loudest sample of the last 10 ms, 0..32768. */
    static volatile int level;

    private boolean microphone;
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
        microphone = intent.getBooleanExtra(MICROPHONE, false);
        // Android wants the notification up before the projection is taken.
        if (!microphone) {
            startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
        } else if (Build.VERSION.SDK_INT >= 30) {
            startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
        } else {
            startForeground(1, notification());
        }
        Pairing pairing = Pairing.load(this);
        if (pairing == null || (!microphone && !project(intent))) {
            stopSelf();
            return START_NOT_STICKY;
        }
        error = null;
        wanted = true;
        running = true;
        thread = new Thread(() -> send(pairing), "faderust-send");
        thread.start();
        SendTileService.refresh(this);
        return START_NOT_STICKY;
    }

    /** Takes the permission to record what plays. */
    private boolean project(Intent intent) {
        Intent data = intent.getParcelableExtra(RESULT_DATA);
        if (data == null) {
            return false;
        }
        MediaProjectionManager manager = getSystemService(MediaProjectionManager.class);
        projection = manager.getMediaProjection(intent.getIntExtra(RESULT_CODE, Activity.RESULT_CANCELED), data);
        if (projection == null) {
            return false;
        }
        projection.registerCallback(new MediaProjection.Callback() {
            @Override
            public void onStop() {
                stopSelf();
            }
        }, new Handler(Looper.getMainLooper()));
        return true;
    }

    private void send(Pairing pairing) {
        PowerManager.WakeLock awake = getSystemService(PowerManager.class)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "faderust:send");
        AudioRecord record = null;
        long link = 0;
        try {
            awake.acquire();
            link = Native.open(pairing.address(), pairing.token, pairing.key);
            record = microphone ? microphone() : recorder();
            record.startRecording();
            // The microphone is mono; Faderust always gets two channels.
            short[] read = new short[microphone ? STEP / 2 : STEP];
            short[] stereo = new short[STEP];
            while (wanted) {
                int n = record.read(read, 0, read.length);
                if (n < 0) {
                    throw new IllegalStateException("AudioRecord " + n);
                }
                short[] samples = read;
                if (microphone) {
                    for (int i = 0; i < n; i++) {
                        stereo[2 * i] = read[i];
                        stereo[2 * i + 1] = read[i];
                    }
                    samples = stereo;
                    n *= 2;
                }
                level = peak(samples, n);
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
            level = 0;
            SendTileService.refresh(this);
            stopSelf();
        }
    }

    private static int peak(short[] samples, int n) {
        int peak = 0;
        for (int i = 0; i < n; i++) {
            peak = Math.max(peak, Math.abs(samples[i]));
        }
        return peak;
    }

    /** The phone's microphone; the permission was asked for by the window. */
    @SuppressLint("MissingPermission")
    private AudioRecord microphone() {
        int smallest = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT);
        return new AudioRecord(MediaRecorder.AudioSource.MIC, RATE, AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT, Math.max(smallest * 2, STEP * 4));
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
                .setSmallIcon(R.drawable.tile)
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
