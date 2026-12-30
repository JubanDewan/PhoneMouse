package com.phonemouse.app;

import android.content.Context;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;

/**
 * Non-visual focus holder that keeps the native Android keyboard (Gboard, Samsung Keyboard, etc.)
 * active while forwarding text, swipe typing, voice input, Backspace, and Enter directly to Windows.
 */
public class KeyboardCaptureView extends View {

    public interface Callback {
        void onTextInput(String text);
        void onBackspace(int count);
        void onEnter();
    }

    private final Callback callback;
    private String composing = "";

    public KeyboardCaptureView(Context context, Callback callback) {
        super(context);
        this.callback = callback;
        setFocusable(true);
        setFocusableInTouchMode(true);
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return true;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
        outAttrs.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        outAttrs.imeOptions = EditorInfo.IME_ACTION_NONE | EditorInfo.IME_FLAG_NO_FULLSCREEN;

        return new BaseInputConnection(this, false) {

            @Override
            public CharSequence getTextBeforeCursor(int n, int flags) {
                // Always return non-empty sentinel spaces so Gboard never suppresses Backspace
                int len = Math.min(Math.max(n, 1), 16);
                StringBuilder sb = new StringBuilder(len);
                for (int i = 0; i < len; i++) sb.append(' ');
                return sb.toString();
            }

            @Override
            public boolean setComposingText(CharSequence text, int newCursorPosition) {
                String next = text != null ? text.toString() : "";
                applyDiff(composing, next);
                composing = next;
                return true;
            }

            @Override
            public boolean finishComposingText() {
                composing = "";
                return true;
            }

            @Override
            public boolean commitText(CharSequence text, int newCursorPosition) {
                String next = text != null ? text.toString() : "";
                if (!composing.isEmpty()) {
                    applyDiff(composing, next);
                    composing = "";
                } else if (!next.isEmpty()) {
                    dispatchText(next);
                }
                return true;
            }

            @Override
            public boolean deleteSurroundingText(int beforeLength, int afterLength) {
                if (beforeLength > 0) {
                    if (!composing.isEmpty()) {
                        int cut = Math.min(beforeLength, composing.length());
                        composing = composing.substring(0, composing.length() - cut);
                    }
                    callback.onBackspace(beforeLength);
                }
                return true;
            }

            @Override
            public boolean sendKeyEvent(KeyEvent event) {
                if (event.getAction() == KeyEvent.ACTION_DOWN) {
                    int code = event.getKeyCode();
                    if (code == KeyEvent.KEYCODE_DEL) {
                        if (!composing.isEmpty()) {
                            composing = composing.substring(0, composing.length() - 1);
                        }
                        callback.onBackspace(1);
                        return true;
                    }
                    if (code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER) {
                        composing = "";
                        callback.onEnter();
                        return true;
                    }
                    int unicode = event.getUnicodeChar();
                    if (unicode > 0) {
                        composing = "";
                        dispatchText(new String(Character.toChars(unicode)));
                        return true;
                    }
                }
                return true;
            }
        };
    }

    private void applyDiff(String prev, String next) {
        int common = 0;
        int minLen = Math.min(prev.length(), next.length());
        while (common < minLen && prev.charAt(common) == next.charAt(common)) {
            common++;
        }
        int deletions = prev.length() - common;
        if (deletions > 0) {
            callback.onBackspace(deletions);
        }
        if (common < next.length()) {
            dispatchText(next.substring(common));
        }
    }

    private void dispatchText(String text) {
        if ("\n".equals(text)) {
            callback.onEnter();
        } else {
            callback.onTextInput(text);
        }
    }
}
