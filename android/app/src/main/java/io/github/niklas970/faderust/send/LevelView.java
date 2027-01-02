package io.github.niklas970.faderust.send;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;

/** A level meter from -60 to 0 dB that falls slowly. */
final class LevelView extends View {
    private final Paint track = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint bar = new Paint(Paint.ANTI_ALIAS_FLAG);
    private float shown;

    LevelView(Context context, int trackColor, int barColor) {
        super(context);
        track.setColor(trackColor);
        bar.setColor(barColor);
    }

    /** Takes the loudest sample (0..32768) since the last call. */
    void show(int peak) {
        float db = peak > 0 ? (float) (20 * Math.log10(peak / 32768.0)) : -60;
        float level = Math.max(0, Math.min(1, (db + 60) / 60));
        float next = Math.max(level, shown - 0.04f);
        if (next != shown) {
            shown = next;
            invalidate();
        }
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float height = getHeight();
        float round = height / 2;
        canvas.drawRoundRect(0, 0, getWidth(), height, round, round, track);
        if (shown > 0) {
            canvas.drawRoundRect(0, 0, getWidth() * shown, height, round, round, bar);
        }
    }
}
