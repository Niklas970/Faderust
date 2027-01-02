package io.github.niklas970.faderust.send;

import android.annotation.SuppressLint;
import android.app.PendingIntent;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

/** Start and stop from the quick settings, without opening the app first. */
public class SendTileService extends TileService {
    static void refresh(Context context) {
        try {
            requestListeningState(context, new ComponentName(context, SendTileService.class));
        } catch (IllegalArgumentException ignored) {
            // The tile is not in the quick settings.
        }
    }

    @Override
    public void onStartListening() {
        show(CaptureService.running);
    }

    private void show(boolean on) {
        Tile tile = getQsTile();
        if (tile == null) {
            return;
        }
        tile.setState(on ? Tile.STATE_ACTIVE : Tile.STATE_INACTIVE);
        tile.updateTile();
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    @SuppressWarnings("deprecation")
    @Override
    public void onClick() {
        if (CaptureService.running) {
            stopService(new Intent(this, CaptureService.class));
            show(false);
            return;
        }
        // Recording needs a window: Android asks there, and only there.
        Class<?> window = Pairing.load(this) == null ? MainActivity.class : StartActivity.class;
        Intent open = new Intent(this, window).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE));
        } else {
            startActivityAndCollapse(open);
        }
    }
}
