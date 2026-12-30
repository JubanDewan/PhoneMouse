package com.phonemouse.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

public class MainActivity extends Activity implements NetworkClient.Listener {

    private static final String PREFS = "phonemouse_prefs";
    private static final String KEY_LAST_IP = "last_ip";
    private static final String KEY_SENS = "sens";
    private static final String KEY_SCROLL = "scroll";
    private static final String KEY_NATURAL = "natural";
    private static final String KEY_DARK = "dark";

    private SharedPreferences prefs;
    private NetworkClient client;
    private float density;

    // UI references
    private LinearLayout rootLayout;
    private LinearLayout topBar;
    private View topDivider;
    private View statusDot;
    private TextView titleText;
    private TextView hostBadge;
    private TextView latencyBadge;
    private TextView btnConnect;
    private TextView btnSettings;
    private TextView btnKeyboardToggle;

    private LinearLayout pcKeysRow;
    private TouchpadView touchpadView;
    private ScrollRailView scrollRailView;
    private LinearLayout mouseBtnRow;
    private TextView btnLeftClick;
    private TextView btnMiddleClick;
    private TextView btnRightClick;
    private KeyboardCaptureView keyboardCapture;

    // State
    private boolean keyboardVisible = true;
    private boolean darkMode = false;
    private float sensitivity = 1.35f;
    private float scrollSpeed = 1.0f;
    private boolean naturalScroll = false;

    // Sticky modifier keys (Ctrl, Alt, Win)
    private final Map<String, Boolean> stickyMods = new HashMap<>();
    private final Map<String, TextView> modButtons = new HashMap<>();

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        density = getResources().getDisplayMetrics().density;
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE);

        sensitivity = prefs.getFloat(KEY_SENS, 1.35f);
        scrollSpeed = prefs.getFloat(KEY_SCROLL, 1.0f);
        naturalScroll = prefs.getBoolean(KEY_NATURAL, false);
        darkMode = prefs.getBoolean(KEY_DARK, false);

        stickyMods.put("CTRL", false);
        stickyMods.put("ALT", false);
        stickyMods.put("WIN", false);

        client = new NetworkClient(this);

        buildUi();
        applyTheme();

        // Keep native Android keyboard open by default right under the white touchpad
        rootLayout.postDelayed(this::showNativeKeyboard, 280);

        // Auto-connect to last PC or open connection picker
        String lastIp = prefs.getString(KEY_LAST_IP, "");
        if (!lastIp.isEmpty()) {
            client.connect(lastIp, NetworkClient.DEFAULT_PORT);
        } else {
            rootLayout.postDelayed(this::showConnectionDialog, 450);
        }
    }

    private int dp(float v) {
        return Math.round(v * density);
    }

    private GradientDrawable roundedBox(int fillColor, int strokeColor, float radiusDp, int strokePx) {
        GradientDrawable gd = new GradientDrawable();
        gd.setColor(fillColor);
        gd.setCornerRadius(radiusDp * density);
        if (strokePx > 0) {
            gd.setStroke(strokePx, strokeColor);
        }
        return gd;
    }

    private void buildUi() {
        rootLayout = new LinearLayout(this);
        rootLayout.setOrientation(LinearLayout.VERTICAL);
        rootLayout.setLayoutParams(new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        // Handle Android 11-16 edge-to-edge status bar, cutout, navigation bar, and native IME height
        if (Build.VERSION.SDK_INT >= 30) {
            rootLayout.setOnApplyWindowInsetsListener((v, insets) -> {
                Insets sys = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                Insets ime = insets.getInsets(WindowInsets.Type.ime());
                int bottom = Math.max(sys.bottom, ime.bottom);
                v.setPadding(sys.left, sys.top, sys.right, bottom);
                return WindowInsets.CONSUMED;
            });
        }

        // 1. Top Status Bar
        topBar = new LinearLayout(this);
        topBar.setOrientation(LinearLayout.HORIZONTAL);
        topBar.setGravity(Gravity.CENTER_VERTICAL);
        topBar.setPadding(dp(12), dp(6), dp(10), dp(6));
        topBar.setFocusable(false);

        LinearLayout statusCluster = new LinearLayout(this);
        statusCluster.setOrientation(LinearLayout.HORIZONTAL);
        statusCluster.setGravity(Gravity.CENTER_VERTICAL);
        statusCluster.setFocusable(false);
        statusCluster.setOnClickListener(v -> showConnectionDialog());

        statusDot = new View(this);
        LinearLayout.LayoutParams dotLp = new LinearLayout.LayoutParams(dp(9), dp(9));
        dotLp.rightMargin = dp(7);
        statusDot.setLayoutParams(dotLp);
        statusDot.setBackground(roundedBox(0xFF94A3B8, 0, 5, 0));
        statusCluster.addView(statusDot);

        titleText = new TextView(this);
        titleText.setText("PhoneMouse");
        titleText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        titleText.setTypeface(Typeface.DEFAULT_BOLD);
        statusCluster.addView(titleText);

        hostBadge = new TextView(this);
        hostBadge.setText("Pilih PC");
        hostBadge.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        hostBadge.setPadding(dp(7), dp(2), dp(7), dp(2));
        LinearLayout.LayoutParams hostLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        hostLp.leftMargin = dp(6);
        hostBadge.setLayoutParams(hostLp);
        statusCluster.addView(hostBadge);

        latencyBadge = new TextView(this);
        latencyBadge.setText("-- ms");
        latencyBadge.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        latencyBadge.setTypeface(Typeface.DEFAULT_BOLD);
        latencyBadge.setPadding(dp(6), dp(2), dp(6), dp(2));
        LinearLayout.LayoutParams latLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        latLp.leftMargin = dp(5);
        latencyBadge.setLayoutParams(latLp);
        latencyBadge.setVisibility(View.GONE);
        statusCluster.addView(latencyBadge);

        LinearLayout.LayoutParams clusterLp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        topBar.addView(statusCluster, clusterLp);

        // Top Bar Action Buttons (non-focusable so keyboard never drops)
        btnConnect = makeHeaderChip("PC", v -> showConnectionDialog());
        btnSettings = makeHeaderChip("Atur", v -> showSettingsDialog());
        btnKeyboardToggle = makeHeaderChip("KB", v -> toggleNativeKeyboard());

        topBar.addView(btnConnect);
        topBar.addView(btnSettings);
        topBar.addView(btnKeyboardToggle);

        rootLayout.addView(topBar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(46)));

        // Subtle divider below top bar
        topDivider = new View(this);
        topDivider.setBackgroundColor(0xFFE2E8F0);
        rootLayout.addView(topDivider, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(1)));

        // Inner padded workspace (keeps everything snug above the Android keyboard)
        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(dp(9), dp(7), dp(9), dp(7));
        rootLayout.addView(body, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // 2. Hidden 1px Keyboard Focus Holder (receives native Gboard/Samsung input)
        keyboardCapture = new KeyboardCaptureView(this, new KeyboardCaptureView.Callback() {
            @Override
            public void onTextInput(String text) {
                client.sendText(text);
                releaseStickyModifiers();
            }

            @Override
            public void onBackspace(int count) {
                for (int i = 0; i < count; i++) {
                    client.sendSpecialKey("BACKSPACE", "T");
                }
            }

            @Override
            public void onEnter() {
                client.sendSpecialKey("ENTER", "T");
                releaseStickyModifiers();
            }
        });
        body.addView(keyboardCapture, new LinearLayout.LayoutParams(1, 1));

        // 3. Windows PC Shortcut Row (Esc, Tab, Ctrl, Alt, Win, Arrows)
        pcKeysRow = new LinearLayout(this);
        pcKeysRow.setOrientation(LinearLayout.HORIZONTAL);
        pcKeysRow.setFocusable(false);
        LinearLayout.LayoutParams pcRowLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(33));
        pcRowLp.bottomMargin = dp(7);
        body.addView(pcKeysRow, pcRowLp);

        String[][] pcKeyDefs = {
                {"Esc", "ESC", "tap"},
                {"Tab", "TAB", "tap"},
                {"Ctrl", "CTRL", "mod"},
                {"Alt", "ALT", "mod"},
                {"Win", "WIN", "mod"},
                {"←", "LEFT", "tap"},
                {"↑", "UP", "tap"},
                {"↓", "DOWN", "tap"},
                {"→", "RIGHT", "tap"}
        };
        for (int i = 0; i < pcKeyDefs.length; i++) {
            final String label = pcKeyDefs[i][0];
            final String keyCode = pcKeyDefs[i][1];
            final boolean isMod = "mod".equals(pcKeyDefs[i][2]);

            TextView tv = new TextView(this);
            tv.setText(label);
            tv.setGravity(Gravity.CENTER);
            tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, i >= 5 ? 13f : 11f);
            tv.setTypeface(Typeface.DEFAULT_BOLD);
            tv.setFocusable(false);
            tv.setFocusableInTouchMode(false);

            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.MATCH_PARENT, i >= 5 ? 0.85f : 1f);
            if (i < pcKeyDefs.length - 1) lp.rightMargin = dp(4);
            tv.setLayoutParams(lp);

            tv.setOnClickListener(v -> {
                v.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                if (isMod) {
                    toggleStickyModifier(keyCode);
                } else {
                    client.sendSpecialKey(keyCode, "T");
                    releaseStickyModifiers();
                }
            });

            if (isMod) {
                modButtons.put(keyCode, tv);
            }
            pcKeysRow.addView(tv);
        }

        // 4. Main White Touchpad + Right Vertical Scroll Strip
        LinearLayout padRow = new LinearLayout(this);
        padRow.setOrientation(LinearLayout.HORIZONTAL);
        padRow.setFocusable(false);
        LinearLayout.LayoutParams padRowLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f);
        padRowLp.bottomMargin = dp(7);
        body.addView(padRow, padRowLp);

        touchpadView = new TouchpadView(this, new TouchpadView.Callback() {
            @Override
            public void onMove(float dx, float dy) {
                client.sendMove(dx, dy);
            }

            @Override
            public void onLeftTap() {
                client.sendClick("L", "T");
            }

            @Override
            public void onRightTap() {
                client.sendClick("R", "T");
            }

            @Override
            public void onDragStart() {
                client.sendClick("L", "D");
            }

            @Override
            public void onDragEnd() {
                client.sendClick("L", "U");
            }

            @Override
            public void onScroll(float dx, float dy) {
                client.sendScroll(dx, dy);
            }
        });
        touchpadView.setSensitivity(sensitivity);
        touchpadView.setScrollSpeed(scrollSpeed);
        touchpadView.setNaturalScroll(naturalScroll);

        LinearLayout.LayoutParams tpLp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.MATCH_PARENT, 1f);
        tpLp.rightMargin = dp(7);
        padRow.addView(touchpadView, tpLp);

        scrollRailView = new ScrollRailView(this, delta -> client.sendScroll(0f, delta));
        scrollRailView.setScrollSpeed(scrollSpeed);
        scrollRailView.setNaturalScroll(naturalScroll);
        padRow.addView(scrollRailView, new LinearLayout.LayoutParams(
                dp(58), ViewGroup.LayoutParams.MATCH_PARENT));

        // 5. Tactile Mouse Click Row (directly above the built-in Android keyboard)
        mouseBtnRow = new LinearLayout(this);
        mouseBtnRow.setOrientation(LinearLayout.HORIZONTAL);
        mouseBtnRow.setFocusable(false);
        body.addView(mouseBtnRow, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(54)));

        btnLeftClick = makeMouseButton("KLIK KIRI", "L");
        btnMiddleClick = makeMouseButton("MID", "M");
        btnRightClick = makeMouseButton("KLIK KANAN", "R");

        LinearLayout.LayoutParams leftLp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.MATCH_PARENT, 1f);
        leftLp.rightMargin = dp(6);
        mouseBtnRow.addView(btnLeftClick, leftLp);

        LinearLayout.LayoutParams midLp = new LinearLayout.LayoutParams(
                dp(60), ViewGroup.LayoutParams.MATCH_PARENT);
        midLp.rightMargin = dp(6);
        mouseBtnRow.addView(btnMiddleClick, midLp);

        LinearLayout.LayoutParams rightLp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.MATCH_PARENT, 1f);
        mouseBtnRow.addView(btnRightClick, rightLp);

        setContentView(rootLayout);
    }

    private TextView makeHeaderChip(String label, View.OnClickListener click) {
        TextView tv = new TextView(this);
        tv.setText(label);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setGravity(Gravity.CENTER);
        tv.setPadding(dp(10), dp(5), dp(10), dp(5));
        tv.setFocusable(false);
        tv.setFocusableInTouchMode(false);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, dp(32));
        lp.leftMargin = dp(5);
        tv.setLayoutParams(lp);
        tv.setOnClickListener(click);
        return tv;
    }

    private TextView makeMouseButton(String label, final String btnCode) {
        TextView tv = new TextView(this);
        tv.setText(label);
        tv.setGravity(Gravity.CENTER);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, "M".equals(btnCode) ? 11f : 12.5f);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setClickable(true);
        tv.setFocusable(false);
        tv.setFocusableInTouchMode(false);

        final boolean[] isDown = {false};
        tv.setOnTouchListener((v, ev) -> {
            switch (ev.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    if (!isDown[0]) {
                        isDown[0] = true;
                        client.sendClick(btnCode, "D");
                        v.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                        styleMouseButton((TextView) v, true);
                    }
                    return true;
                case MotionEvent.ACTION_MOVE:
                    return true;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_CANCEL:
                    if (isDown[0]) {
                        isDown[0] = false;
                        client.sendClick(btnCode, "U");
                        styleMouseButton((TextView) v, false);
                    }
                    return true;
            }
            return true;
        });
        return tv;
    }

    private void styleMouseButton(TextView tv, boolean pressed) {
        if (darkMode) {
            int fill = pressed ? 0xFF0F766E : 0xFF1E242D;
            int stroke = pressed ? 0xFF10B981 : 0xFF333D4B;
            tv.setBackground(roundedBox(fill, stroke, 12, dp(1.5f)));
            tv.setTextColor(pressed ? Color.WHITE : 0xFFE2E8F0);
        } else {
            int fill = pressed ? 0xFFE6F7F5 : Color.WHITE;
            int stroke = pressed ? 0xFF0F766E : 0xFFCED7E3;
            tv.setBackground(roundedBox(fill, stroke, 12, dp(1.5f)));
            tv.setTextColor(pressed ? 0xFF0F766E : 0xFF1E293B);
        }
    }

    private void toggleStickyModifier(String keyCode) {
        boolean active = Boolean.TRUE.equals(stickyMods.get(keyCode));
        boolean next = !active;
        stickyMods.put(keyCode, next);
        client.sendSpecialKey(keyCode, next ? "D" : "U");
        updateModifierStyles();
    }

    private void releaseStickyModifiers() {
        boolean changed = false;
        for (Map.Entry<String, Boolean> e : stickyMods.entrySet()) {
            if (Boolean.TRUE.equals(e.getValue())) {
                e.setValue(false);
                client.sendSpecialKey(e.getKey(), "U");
                changed = true;
            }
        }
        if (changed) {
            runOnUiThread(this::updateModifierStyles);
        }
    }

    private void updateModifierStyles() {
        for (int i = 0; i < pcKeysRow.getChildCount(); i++) {
            TextView tv = (TextView) pcKeysRow.getChildAt(i);
            boolean isActiveMod = false;
            for (Map.Entry<String, TextView> entry : modButtons.entrySet()) {
                if (entry.getValue() == tv && Boolean.TRUE.equals(stickyMods.get(entry.getKey()))) {
                    isActiveMod = true;
                    break;
                }
            }
            if (isActiveMod) {
                tv.setBackground(roundedBox(0xFF0F766E, 0xFF0F766E, 7, dp(1)));
                tv.setTextColor(Color.WHITE);
            } else if (darkMode) {
                tv.setBackground(roundedBox(0xFF1E242D, 0xFF313B49, 7, dp(1)));
                tv.setTextColor(0xFFCBD5E1);
            } else {
                tv.setBackground(roundedBox(Color.WHITE, 0xFFD8E0EA, 7, dp(1)));
                tv.setTextColor(0xFF334155);
            }
        }
    }

    private void applyTheme() {
        int pageBg = darkMode ? 0xFF0F1318 : 0xFFF4F6F9;
        int barBg = darkMode ? 0xFF141920 : Color.WHITE;
        int ink = darkMode ? 0xFFF1F5F9 : 0xFF0F172A;
        int muted = darkMode ? 0xFF94A3B8 : 0xFF475569;

        rootLayout.setBackgroundColor(pageBg);
        topBar.setBackgroundColor(barBg);
        topDivider.setBackgroundColor(darkMode ? 0xFF252D38 : 0xFFE2E8F0);
        getWindow().setStatusBarColor(barBg);
        int flags = getWindow().getDecorView().getSystemUiVisibility();
        if (darkMode) {
            flags &= ~View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
        } else {
            flags |= View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
        }
        getWindow().getDecorView().setSystemUiVisibility(flags);
        titleText.setTextColor(ink);
        hostBadge.setTextColor(muted);
        hostBadge.setBackground(roundedBox(
                darkMode ? 0xFF1E2530 : 0xFFF1F5F9,
                darkMode ? 0xFF2D3748 : 0xFFE2E8F0, 8, dp(1)));

        latencyBadge.setTextColor(darkMode ? 0xFF34D399 : 0xFF047857);
        latencyBadge.setBackground(roundedBox(
                darkMode ? 0xFF0D2B24 : 0xFFECFDF5,
                darkMode ? 0xFF065F46 : 0xFFA7F3D0, 10, dp(1)));

        styleHeaderChip(btnConnect, false);
        styleHeaderChip(btnSettings, false);
        styleHeaderChip(btnKeyboardToggle, keyboardVisible);

        updateModifierStyles();
        touchpadView.setDarkMode(darkMode);
        scrollRailView.setDarkMode(darkMode);

        styleMouseButton(btnLeftClick, false);
        styleMouseButton(btnMiddleClick, false);
        styleMouseButton(btnRightClick, false);
    }

    private void styleHeaderChip(TextView tv, boolean active) {
        if (active) {
            tv.setBackground(roundedBox(
                    darkMode ? 0xFF0F766E : 0xFFE6F7F5,
                    darkMode ? 0xFF10B981 : 0xFF0F766E, 8, dp(1)));
            tv.setTextColor(darkMode ? Color.WHITE : 0xFF0F766E);
        } else if (darkMode) {
            tv.setBackground(roundedBox(0xFF1E2530, 0xFF313B49, 8, dp(1)));
            tv.setTextColor(0xFFE2E8F0);
        } else {
            tv.setBackground(roundedBox(0xFFF8FAFC, 0xFFD8E0EA, 8, dp(1)));
            tv.setTextColor(0xFF334155);
        }
    }

    private void showNativeKeyboard() {
        keyboardVisible = true;
        styleHeaderChip(btnKeyboardToggle, true);
        keyboardCapture.requestFocus();
        InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) {
            imm.showSoftInput(keyboardCapture, InputMethodManager.SHOW_IMPLICIT);
        }
    }

    private void hideNativeKeyboard() {
        keyboardVisible = false;
        styleHeaderChip(btnKeyboardToggle, false);
        InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) {
            imm.hideSoftInputFromWindow(keyboardCapture.getWindowToken(), 0);
        }
    }

    private void toggleNativeKeyboard() {
        if (keyboardVisible) {
            hideNativeKeyboard();
        } else {
            showNativeKeyboard();
        }
    }

    private void showConnectionDialog() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(18), dp(14), dp(18), dp(8));

        // 1. Direct USB ADB Button
        Button btnUsb = new Button(this);
        btnUsb.setText("Hubungkan via Kabel USB (ADB)");
        btnUsb.setAllCaps(false);
        btnUsb.setTextColor(Color.WHITE);
        btnUsb.setBackground(roundedBox(0xFF0F766E, 0xFF0F766E, 10, 0));
        LinearLayout.LayoutParams usbLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(46));
        usbLp.bottomMargin = dp(12);
        box.addView(btnUsb, usbLp);

        // 2. Auto-discovered PCs on Wi-Fi / LAN / USB Tethering
        TextView hdrScan = new TextView(this);
        hdrScan.setText("PC Terdeteksi (Wi-Fi / LAN / USB Tethering):");
        hdrScan.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
        hdrScan.setTypeface(Typeface.DEFAULT_BOLD);
        hdrScan.setTextColor(0xFF0F172A);
        box.addView(hdrScan);

        LinearLayout discoveredList = new LinearLayout(this);
        discoveredList.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams listLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        listLp.topMargin = dp(6);
        listLp.bottomMargin = dp(12);
        box.addView(discoveredList, listLp);

        TextView scanningText = new TextView(this);
        scanningText.setText("Mencari PC dengan PhoneMouse.exe di jaringan lokal...");
        scanningText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        scanningText.setTextColor(0xFF64748B);
        discoveredList.addView(scanningText);

        // 3. Manual IP Input
        TextView hdrManual = new TextView(this);
        hdrManual.setText("Atau masukkan IP Komputer secara manual:");
        hdrManual.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
        hdrManual.setTypeface(Typeface.DEFAULT_BOLD);
        hdrManual.setTextColor(0xFF0F172A);
        box.addView(hdrManual);

        EditText ipInput = new EditText(this);
        ipInput.setHint("Contoh: 192.168.1.10");
        ipInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        ipInput.setText(prefs.getString(KEY_LAST_IP, ""));
        box.addView(ipInput);

        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle("Hubungkan ke PC")
                .setView(box)
                .setPositiveButton("Hubungkan IP", (d, w) -> {
                    String ip = ipInput.getText().toString().trim();
                    if (ip.isEmpty()) {
                        Toast.makeText(this, "Masukkan alamat IP PC terlebih dahulu", Toast.LENGTH_SHORT).show();
                        return;
                    }
                    connectAndSave(ip);
                })
                .setNeutralButton("Putuskan", (d, w) -> client.disconnect())
                .setNegativeButton("Tutup", null)
                .create();

        btnUsb.setOnClickListener(v -> {
            dialog.dismiss();
            connectAndSave("127.0.0.1");
        });

        dialog.setOnDismissListener(d -> {
            if (keyboardVisible) {
                rootLayout.postDelayed(this::showNativeKeyboard, 200);
            }
        });

        dialog.show();

        // Start UDP scan for PCs on LAN/Wi-Fi/USB Tethering
        client.discoverPcs(pcs -> {
            discoveredList.removeAllViews();
            if (pcs.isEmpty()) {
                TextView empty = new TextView(this);
                empty.setText("Belum ada PC ditemukan otomatis. Pastikan PhoneMouse.exe berjalan di PC dan satu jaringan Wi-Fi/LAN, atau pakai tombol USB di atas.");
                empty.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
                empty.setTextColor(0xFF64748B);
                discoveredList.addView(empty);
            } else {
                for (NetworkClient.DiscoveredPc pc : pcs) {
                    Button pcBtn = new Button(this);
                    pcBtn.setText(pc.name + "  (" + pc.ip + ")");
                    pcBtn.setAllCaps(false);
                    pcBtn.setTextColor(0xFF0F172A);
                    pcBtn.setBackground(roundedBox(0xFFF1F5F9, 0xFFCBD5E1, 8, dp(1)));
                    LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT, dp(44));
                    lp.bottomMargin = dp(6);
                    pcBtn.setOnClickListener(v -> {
                        dialog.dismiss();
                        connectAndSave(pc.ip);
                    });
                    discoveredList.addView(pcBtn, lp);
                }
            }
        });
    }

    private void connectAndSave(String ip) {
        prefs.edit().putString(KEY_LAST_IP, ip).apply();
        client.connect(ip, NetworkClient.DEFAULT_PORT);
    }

    private void showSettingsDialog() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(14), dp(20), dp(8));

        // Cursor Sensitivity
        TextView lblSens = new TextView(this);
        lblSens.setText(String.format(Locale.US, "Sensitivitas Kursor: %.1fx", sensitivity));
        lblSens.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f);
        lblSens.setTypeface(Typeface.DEFAULT_BOLD);
        box.addView(lblSens);

        SeekBar sbSens = new SeekBar(this);
        sbSens.setMax(25); // 0.5 .. 3.0
        sbSens.setProgress(Math.round((sensitivity - 0.5f) * 10f));
        sbSens.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar seekBar, int progress, boolean fromUser) {
                sensitivity = 0.5f + progress * 0.1f;
                lblSens.setText(String.format(Locale.US, "Sensitivitas Kursor: %.1fx", sensitivity));
                touchpadView.setSensitivity(sensitivity);
            }
            @Override public void onStartTrackingTouch(SeekBar seekBar) {}
            @Override public void onStopTrackingTouch(SeekBar seekBar) {
                prefs.edit().putFloat(KEY_SENS, sensitivity).apply();
            }
        });
        box.addView(sbSens);

        // Scroll Speed
        TextView lblScroll = new TextView(this);
        lblScroll.setText(String.format(Locale.US, "Kecepatan Scroll: %.1fx", scrollSpeed));
        lblScroll.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f);
        lblScroll.setTypeface(Typeface.DEFAULT_BOLD);
        lblScroll.setPadding(0, dp(10), 0, 0);
        box.addView(lblScroll);

        SeekBar sbScroll = new SeekBar(this);
        sbScroll.setMax(25);
        sbScroll.setProgress(Math.round((scrollSpeed - 0.5f) * 10f));
        sbScroll.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar seekBar, int progress, boolean fromUser) {
                scrollSpeed = 0.5f + progress * 0.1f;
                lblScroll.setText(String.format(Locale.US, "Kecepatan Scroll: %.1fx", scrollSpeed));
                touchpadView.setScrollSpeed(scrollSpeed);
                scrollRailView.setScrollSpeed(scrollSpeed);
            }
            @Override public void onStartTrackingTouch(SeekBar seekBar) {}
            @Override public void onStopTrackingTouch(SeekBar seekBar) {
                prefs.edit().putFloat(KEY_SCROLL, scrollSpeed).apply();
            }
        });
        box.addView(sbScroll);

        // Natural Scroll Switch
        Switch swNatural = new Switch(this);
        swNatural.setText("Natural Scroll (seperti layar HP)");
        swNatural.setChecked(naturalScroll);
        swNatural.setPadding(0, dp(14), 0, dp(6));
        swNatural.setOnCheckedChangeListener((b, checked) -> {
            naturalScroll = checked;
            touchpadView.setNaturalScroll(checked);
            scrollRailView.setNaturalScroll(checked);
            prefs.edit().putBoolean(KEY_NATURAL, checked).apply();
        });
        box.addView(swNatural);

        // Dark / Light Touchpad Theme Switch
        Switch swDark = new Switch(this);
        swDark.setText("Tema Gelap Area Touchpad");
        swDark.setChecked(darkMode);
        swDark.setPadding(0, dp(8), 0, dp(4));
        swDark.setOnCheckedChangeListener((b, checked) -> {
            darkMode = checked;
            prefs.edit().putBoolean(KEY_DARK, checked).apply();
            applyTheme();
        });
        box.addView(swDark);

        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle("Pengaturan Touchpad")
                .setView(box)
                .setPositiveButton("Selesai", null)
                .create();

        dialog.setOnDismissListener(d -> {
            if (keyboardVisible) {
                rootLayout.postDelayed(this::showNativeKeyboard, 200);
            }
        });
        dialog.show();
    }

    @Override
    public void onStateChanged(NetworkClient.State state, String pcName, String host, String detail) {
        switch (state) {
            case CONNECTED:
                statusDot.setBackground(roundedBox(0xFF10B981, 0, 5, 0));
                String label = "127.0.0.1".equals(host) ? "USB (ADB)" : (pcName.isEmpty() ? host : pcName);
                hostBadge.setText(label);
                latencyBadge.setVisibility(View.VISIBLE);
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                break;

            case CONNECTING:
                statusDot.setBackground(roundedBox(0xFFF59E0B, 0, 5, 0));
                hostBadge.setText("Menghubungkan...");
                latencyBadge.setVisibility(View.GONE);
                break;

            case DISCONNECTED:
                statusDot.setBackground(roundedBox(0xFF94A3B8, 0, 5, 0));
                hostBadge.setText("Pilih PC");
                latencyBadge.setVisibility(View.GONE);
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                break;
        }
    }

    @Override
    public void onLatencyUpdated(long rttMs) {
        latencyBadge.setText(rttMs + " ms");
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (keyboardVisible && rootLayout != null) {
            rootLayout.postDelayed(this::showNativeKeyboard, 220);
        }
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (client != null) {
            client.sendReleaseAll();
            client.disconnect();
        }
    }
}
