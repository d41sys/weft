package dev.weft.platform;

import android.content.ClipboardManager;
import android.content.Context;

/** A notification only: clipboard contents are read separately, if the app asks. */
public final class ClipboardWatch implements ClipboardManager.OnPrimaryClipChangedListener {
    private final ClipboardManager manager;
    private final long id;

    public ClipboardWatch(Context context, long id) {
        this.id = id;
        manager = (ClipboardManager) context.getSystemService(Context.CLIPBOARD_SERVICE);
        manager.addPrimaryClipChangedListener(this);
    }

    public void stop() {
        manager.removePrimaryClipChangedListener(this);
    }

    @Override public void onPrimaryClipChanged() {
        changed(id);
    }

    private static native void changed(long id);
}
