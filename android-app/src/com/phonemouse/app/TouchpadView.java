package com.phonemouse.app;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.os.Handler;
import android.os.Looper;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;

public class TouchpadView extends View {

    public interface Callback {
        void onMove(float dx, float dy);
        void onLeftTap();
        void onRightTap();
        void onDragStart();
        void onDragEnd();
        void onScroll(float dx, float dy);
    }

    private final Callback callback;
    private final float density;
    private final Handler handler = new Handler(Looper.getMainLooper());

    private boolean darkMode = false;
    private float sensitivity = 1.35f;
    private float scrollSpeed = 1.0f;
    private boolean naturalScroll = false;

    // Paints
    private final Paint bgPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint borderPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint dotPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint cursorPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint labelPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint hintPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint ripplePaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF cardRect = new RectF();
    private final Path cursorPath = new Path();

    // Gesture state
    private int primaryPointerId = MotionEvent.INVALID_POINTER_ID;
    private float lastX, lastY;
    private float downX, downY;
    private float totalMove;
    private long downTime;
    private int maxPointers;
    private float lastTwoX, lastTwoY;
    private float twoMoveTotal;

    // Double-tap-and-drag detection
    private long lastTapUpTime = 0;
    private boolean dragging = false;

    // Tap visual ripple
    private float rippleX = -1, rippleY = -1;
    private float rippleRadius = 0;
    private int rippleAlpha = 0;
    private final Runnable rippleTick = new Runnable() {
        @Override
        public void run() {
            if (rippleAlpha > 0) {
                rippleRadius += 4f * density;
                rippleAlpha = Math.max(0, rippleAlpha - 18);
                invalidate();
                if (rippleAlpha > 0) {
                    handler.postDelayed(this, 16);
                }
            }
        }
    };

    public TouchpadView(Context context, Callback callback) {
        super(context);
        this.callback = callback;
        this.density = context.getResources().getDisplayMetrics().density;

        // Critical: never steal focus from the native Android keyboard
        setFocusable(false);
        setFocusableInTouchMode(false);

        borderPaint.setStyle(Paint.Style.STROKE);
        borderPaint.setStrokeWidth(1.5f * density);

        cursorPaint.setStyle(Paint.Style.STROKE);
        cursorPaint.setStrokeWidth(1.8f * density);
        cursorPaint.setStrokeJoin(Paint.Join.ROUND);
        cursorPaint.setStrokeCap(Paint.Cap.ROUND);

        labelPaint.setTextAlign(Paint.Align.CENTER);
        labelPaint.setTextSize(12f * density);
        labelPaint.setFakeBoldText(true);
        labelPaint.setLetterSpacing(0.06f);

        hintPaint.setTextSize(10f * density);

        ripplePaint.setStyle(Paint.Style.STROKE);
        ripplePaint.setStrokeWidth(2f * density);

        applyPalette();
    }

    public void setDarkMode(boolean dark) {
        this.darkMode = dark;
        applyPalette();
        invalidate();
    }

    public void setSensitivity(float sens) {
        this.sensitivity = sens;
    }

    public void setScrollSpeed(float speed) {
        this.scrollSpeed = speed;
    }

    public void setNaturalScroll(boolean natural) {
        this.naturalScroll = natural;
    }

    private void applyPalette() {
        if (darkMode) {
            bgPaint.setColor(0xFF171C23);
            borderPaint.setColor(dragging ? 0xFF10B981 : 0xFF2C3440);
            dotPaint.setColor(0xFF2A323F);
            cursorPaint.setColor(0xFF64748B);
            labelPaint.setColor(0xFF64748B);
            hintPaint.setColor(0xFF526074);
            ripplePaint.setColor(0xFF10B981);
        } else {
            bgPaint.setColor(Color.WHITE);
            borderPaint.setColor(dragging ? 0xFF0F766E : 0xFFD5DDE8);
            dotPaint.setColor(0xFFCBD5E1);
            cursorPaint.setColor(0xFF7B8798);
            labelPaint.setColor(0xFF7B8798);
            hintPaint.setColor(0xFF94A3B8);
            ripplePaint.setColor(0xFF0F766E);
        }
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float pad = 1f * density;
        float radius = 14f * density;
        cardRect.set(pad, pad, getWidth() - pad, getHeight() - pad);

        canvas.drawRoundRect(cardRect, radius, radius, bgPaint);

        // Micro-dot tactile grid clipped inside the touchpad surface
        canvas.save();
        Path clip = new Path();
        clip.addRoundRect(cardRect, radius, radius, Path.Direction.CW);
        canvas.clipPath(clip);

        float spacing = 16f * density;
        float dotR = 1.0f * density;
        for (float y = spacing; y < getHeight() - spacing * 0.5f; y += spacing) {
            for (float x = spacing; x < getWidth() - spacing * 0.5f; x += spacing) {
                canvas.drawCircle(x, y, dotR, dotPaint);
            }
        }

        // Center subtle cursor glyph & label
        float cx = getWidth() * 0.5f;
        float cy = getHeight() * 0.46f;
        float s = 12f * density;
        cursorPath.reset();
        cursorPath.moveTo(cx - s * 0.5f, cy - s);
        cursorPath.lineTo(cx + s * 0.75f, cy - s * 0.1f);
        cursorPath.lineTo(cx + s * 0.12f, cy + s * 0.08f);
        cursorPath.lineTo(cx - s * 0.12f, cy + s * 0.72f);
        cursorPath.close();
        canvas.drawPath(cursorPath, cursorPaint);

        String centerText = dragging ? "MODE DRAG AKTIF" : "AREA TOUCHPAD";
        canvas.drawText(centerText, cx, cy + 26f * density, labelPaint);

        // Subtle gesture hint along bottom edge
        float bottomY = getHeight() - 10f * density;
        hintPaint.setTextAlign(Paint.Align.LEFT);
        canvas.drawText("1 jari: Gerak / Tap Klik", 12f * density, bottomY, hintPaint);
        hintPaint.setTextAlign(Paint.Align.RIGHT);
        canvas.drawText("2 jari: Scroll / Klik Kanan", getWidth() - 12f * density, bottomY, hintPaint);

        // Tap ripple visual feedback
        if (rippleAlpha > 0 && rippleX >= 0) {
            ripplePaint.setAlpha(rippleAlpha);
            canvas.drawCircle(rippleX, rippleY, rippleRadius, ripplePaint);
        }

        canvas.restore();

        borderPaint.setStrokeWidth((dragging ? 2.4f : 1.5f) * density);
        borderPaint.setColor(dragging
                ? (darkMode ? 0xFF10B981 : 0xFF0F766E)
                : (darkMode ? 0xFF2C3440 : 0xFFD5DDE8));
        canvas.drawRoundRect(cardRect, radius, radius, borderPaint);
    }

    private void triggerRipple(float x, float y) {
        rippleX = x;
        rippleY = y;
        rippleRadius = 8f * density;
        rippleAlpha = 170;
        handler.removeCallbacks(rippleTick);
        handler.post(rippleTick);
    }

    @Override
    public boolean onTouchEvent(MotionEvent ev) {
        int action = ev.getActionMasked();
        int count = ev.getPointerCount();

        switch (action) {
            case MotionEvent.ACTION_DOWN: {
                primaryPointerId = ev.getPointerId(0);
                downX = lastX = ev.getX(0);
                downY = lastY = ev.getY(0);
                totalMove = 0f;
                twoMoveTotal = 0f;
                maxPointers = 1;
                downTime = System.currentTimeMillis();

                // Double-tap and hold initiates left-button drag
                if (downTime - lastTapUpTime < 260) {
                    dragging = true;
                    callback.onDragStart();
                    performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                    invalidate();
                }
                return true;
            }

            case MotionEvent.ACTION_POINTER_DOWN: {
                maxPointers = Math.max(maxPointers, count);
                if (dragging) {
                    dragging = false;
                    callback.onDragEnd();
                    invalidate();
                }
                if (count >= 2) {
                    lastTwoX = (ev.getX(0) + ev.getX(1)) * 0.5f;
                    lastTwoY = (ev.getY(0) + ev.getY(1)) * 0.5f;
                }
                return true;
            }

            case MotionEvent.ACTION_MOVE: {
                if (count >= 2) {
                    float cx = (ev.getX(0) + ev.getX(1)) * 0.5f;
                    float cy = (ev.getY(0) + ev.getY(1)) * 0.5f;
                    float dx = cx - lastTwoX;
                    float dy = cy - lastTwoY;
                    lastTwoX = cx;
                    lastTwoY = cy;
                    twoMoveTotal += (float) Math.hypot(dx, dy);

                    // Scale finger pixels to Windows wheel delta
                    float dir = naturalScroll ? 1f : -1f;
                    float wheelY = (dy / density) * 3.6f * scrollSpeed * dir;
                    float wheelX = (dx / density) * 3.0f * scrollSpeed * (-dir);
                    if (Math.abs(wheelY) >= 1f || Math.abs(wheelX) >= 1f) {
                        callback.onScroll(wheelX, wheelY);
                    }
                } else if (maxPointers == 1) {
                    int idx = ev.findPointerIndex(primaryPointerId);
                    if (idx < 0) idx = 0;
                    float x = ev.getX(idx);
                    float y = ev.getY(idx);
                    float dx = (x - lastX) / density;
                    float dy = (y - lastY) / density;
                    lastX = x;
                    lastY = y;
                    totalMove += (float) Math.hypot(dx * density, dy * density);

                    float speed = (float) Math.hypot(dx, dy);
                    float accel = 1.0f + Math.min(speed * 0.055f, 1.9f);
                    callback.onMove(dx * sensitivity * accel, dy * sensitivity * accel);
                }
                return true;
            }

            case MotionEvent.ACTION_POINTER_UP: {
                int upIdx = ev.getActionIndex();
                if (ev.getPointerId(upIdx) == primaryPointerId && count > 1) {
                    int newIdx = upIdx == 0 ? 1 : 0;
                    primaryPointerId = ev.getPointerId(newIdx);
                    lastX = ev.getX(newIdx);
                    lastY = ev.getY(newIdx);
                }
                return true;
            }

            case MotionEvent.ACTION_UP: {
                long duration = System.currentTimeMillis() - downTime;
                if (dragging) {
                    dragging = false;
                    callback.onDragEnd();
                    invalidate();
                } else if (maxPointers == 1 && duration < 230 && totalMove < 14f * density) {
                    callback.onLeftTap();
                    lastTapUpTime = System.currentTimeMillis();
                    triggerRipple(downX, downY);
                    performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                } else if (maxPointers == 2 && duration < 280 && twoMoveTotal < 22f * density) {
                    callback.onRightTap();
                    triggerRipple(getWidth() * 0.5f, getHeight() * 0.5f);
                    performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                }
                primaryPointerId = MotionEvent.INVALID_POINTER_ID;
                return true;
            }

            case MotionEvent.ACTION_CANCEL: {
                if (dragging) {
                    dragging = false;
                    callback.onDragEnd();
                    invalidate();
                }
                primaryPointerId = MotionEvent.INVALID_POINTER_ID;
                return true;
            }
        }
        return super.onTouchEvent(ev);
    }
}
