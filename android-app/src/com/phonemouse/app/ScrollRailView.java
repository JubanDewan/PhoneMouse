package com.phonemouse.app;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;

public class ScrollRailView extends View {

    public interface Callback {
        void onScrollVertical(float wheelDelta);
    }

    private final Callback callback;
    private final float density;

    private boolean darkMode = false;
    private float scrollSpeed = 1.0f;
    private boolean naturalScroll = false;

    private final Paint bgPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint borderPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint arrowPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint tickPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint tickStrongPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint labelPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint thumbPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF rect = new RectF();
    private final Path arrowPath = new Path();

    private float downY;
    private float lastY;
    private float totalMove;
    private boolean touching = false;
    private float thumbY = -1f;

    public ScrollRailView(Context context, Callback callback) {
        super(context);
        this.callback = callback;
        this.density = context.getResources().getDisplayMetrics().density;

        setFocusable(false);
        setFocusableInTouchMode(false);

        borderPaint.setStyle(Paint.Style.STROKE);
        borderPaint.setStrokeWidth(1.5f * density);

        arrowPaint.setStyle(Paint.Style.STROKE);
        arrowPaint.setStrokeWidth(2f * density);
        arrowPaint.setStrokeCap(Paint.Cap.ROUND);
        arrowPaint.setStrokeJoin(Paint.Join.ROUND);

        tickPaint.setStrokeCap(Paint.Cap.ROUND);
        tickPaint.setStrokeWidth(2f * density);

        tickStrongPaint.setStrokeCap(Paint.Cap.ROUND);
        tickStrongPaint.setStrokeWidth(2f * density);

        labelPaint.setTextAlign(Paint.Align.CENTER);
        labelPaint.setTextSize(8.5f * density);
        labelPaint.setFakeBoldText(true);
        labelPaint.setLetterSpacing(0.08f);

        applyPalette();
    }

    public void setDarkMode(boolean dark) {
        this.darkMode = dark;
        applyPalette();
        invalidate();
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
            borderPaint.setColor(touching ? 0xFF10B981 : 0xFF2C3440);
            arrowPaint.setColor(0xFF94A3B8);
            tickPaint.setColor(0xFF334155);
            tickStrongPaint.setColor(0xFF64748B);
            labelPaint.setColor(0xFF64748B);
            thumbPaint.setColor(0x3310B981);
        } else {
            bgPaint.setColor(Color.WHITE);
            borderPaint.setColor(touching ? 0xFF0F766E : 0xFFD5DDE8);
            arrowPaint.setColor(0xFF475569);
            tickPaint.setColor(0xFFCBD5E1);
            tickStrongPaint.setColor(0xFF94A3B8);
            labelPaint.setColor(0xFF64748B);
            thumbPaint.setColor(0x220F766E);
        }
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float pad = 1f * density;
        float radius = 14f * density;
        rect.set(pad, pad, getWidth() - pad, getHeight() - pad);

        canvas.drawRoundRect(rect, radius, radius, bgPaint);

        float cx = getWidth() * 0.5f;
        float h = getHeight();

        // Active finger highlight band
        if (touching && thumbY >= 0) {
            float bandH = 38f * density;
            float top = Math.max(8f * density, Math.min(h - bandH - 8f * density, thumbY - bandH * 0.5f));
            RectF thumbRect = new RectF(6f * density, top, getWidth() - 6f * density, top + bandH);
            canvas.drawRoundRect(thumbRect, 8f * density, 8f * density, thumbPaint);
        }

        // Top chevron ▲
        float topY = 18f * density;
        float aw = 5.5f * density;
        float ah = 4f * density;
        arrowPath.reset();
        arrowPath.moveTo(cx - aw, topY + ah);
        arrowPath.lineTo(cx, topY);
        arrowPath.lineTo(cx + aw, topY + ah);
        canvas.drawPath(arrowPath, arrowPaint);

        // Bottom chevron ▼
        float botY = h - 18f * density;
        arrowPath.reset();
        arrowPath.moveTo(cx - aw, botY - ah);
        arrowPath.lineTo(cx, botY);
        arrowPath.lineTo(cx + aw, botY - ah);
        canvas.drawPath(arrowPath, arrowPaint);

        // Tactile horizontal grip ticks in middle
        float centerY = h * 0.47f;
        float step = 8.5f * density;
        for (int i = -4; i <= 4; i++) {
            float y = centerY + i * step;
            boolean wide = (i % 2 == 0);
            float halfW = (wide ? 12f : 8f) * density;
            canvas.drawLine(cx - halfW, y, cx + halfW, y, wide ? tickStrongPaint : tickPaint);
        }

        canvas.drawText("SCROLL", cx, centerY + 5 * step + 10f * density, labelPaint);

        borderPaint.setColor(touching
                ? (darkMode ? 0xFF10B981 : 0xFF0F766E)
                : (darkMode ? 0xFF2C3440 : 0xFFD5DDE8));
        canvas.drawRoundRect(rect, radius, radius, borderPaint);
    }

    @Override
    public boolean onTouchEvent(MotionEvent ev) {
        switch (ev.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                touching = true;
                downY = lastY = thumbY = ev.getY();
                totalMove = 0f;
                invalidate();
                return true;

            case MotionEvent.ACTION_MOVE: {
                float y = ev.getY();
                float dy = y - lastY;
                lastY = y;
                thumbY = y;
                totalMove += Math.abs(dy);

                float dir = naturalScroll ? 1f : -1f;
                float wheelDelta = (dy / density) * 4.5f * scrollSpeed * dir;
                if (Math.abs(wheelDelta) >= 1f) {
                    callback.onScrollVertical(wheelDelta);
                }
                invalidate();
                return true;
            }

            case MotionEvent.ACTION_UP: {
                // Quick tap on top arrow or bottom arrow triggers one scroll notch
                if (totalMove < 10f * density) {
                    float notch = 120f * scrollSpeed;
                    if (downY < getHeight() * 0.35f) {
                        callback.onScrollVertical(notch);
                        performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                    } else if (downY > getHeight() * 0.65f) {
                        callback.onScrollVertical(-notch);
                        performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                    }
                }
                touching = false;
                invalidate();
                return true;
            }

            case MotionEvent.ACTION_CANCEL:
                touching = false;
                invalidate();
                return true;
        }
        return super.onTouchEvent(ev);
    }
}
