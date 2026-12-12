package com.vibecoders.keyboard;

import android.content.Intent;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.inputmethodservice.InputMethodService;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.text.TextUtils;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TableLayout;
import android.widget.TableRow;
import android.widget.TextView;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

public final class VibeKeyboardService extends InputMethodService {
    private static final int MODE_PHRASES = 0;
    private static final int MODE_LETTERS = 1;
    private static final int MODE_SYMBOLS = 2;

    private static final int COLOR_BACKGROUND = 0xff202124;
    private static final int COLOR_KEY = 0xff3c4043;
    private static final int COLOR_ACTION = 0xff5f6368;
    private static final int COLOR_SELECTED = 0xff8ab4f8;
    private static final long CONTROL_KEY_DELAY_MS = 150L;

    private final Handler handler = new Handler(Looper.getMainLooper());

    private LinearLayout root;
    private FrameLayout content;
    private PhraseStore store;
    private String storeError;
    private int mode = MODE_PHRASES;
    private boolean shifted;

    @Override
    public void onCreate() {
        super.onCreate();
        try {
            store = PhraseStore.open(this);
        } catch (IOException error) {
            storeError = error.getMessage();
        }
    }

    @Override
    public View onCreateInputView() {
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(COLOR_BACKGROUND);
        root.setOnApplyWindowInsetsListener((view, insets) -> {
            int navigationBarHeight = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                    ? insets.getInsets(WindowInsets.Type.navigationBars()).bottom
                    : insets.getSystemWindowInsetBottom();
            view.setPadding(0, 0, 0, navigationBarHeight);
            return insets;
        });
        rebuildRoot();
        return root;
    }

    @Override
    public void onStartInputView(android.view.inputmethod.EditorInfo editorInfo, boolean restarting) {
        super.onStartInputView(editorInfo, restarting);
        rebuildRoot();
    }

    private void rebuildRoot() {
        if (root == null) {
            return;
        }
        root.removeAllViews();
        root.addView(createModeBar(), new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                dp(44)));
        content = new FrameLayout(this);
        root.addView(content, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                dp(252)));
        renderMode();
    }

    private View createModeBar() {
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setPadding(dp(4), dp(3), dp(4), dp(2));

        addModeButton(bar, "Phrases", MODE_PHRASES, 1.35f);
        addModeButton(bar, "ABC", MODE_LETTERS, 1f);
        addModeButton(bar, "123", MODE_SYMBOLS, 1f);

        addBarButton(bar, "Edit", 1f, v -> openSettings());
        addBarButton(bar, "Switch", 1.1f, v -> showKeyboardPicker());
        return bar;
    }

    private void addModeButton(LinearLayout bar, String label, int targetMode, float weight) {
        boolean selected = mode == targetMode;
        Button button = makeKey(label, selected ? COLOR_SELECTED : COLOR_ACTION);
        if (selected) {
            button.setTextColor(Color.BLACK);
        }
        button.setTextSize(11);
        button.setOnClickListener(v -> {
            mode = targetMode;
            rebuildRoot();
        });
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(38), weight);
        params.setMargins(dp(2), 0, dp(2), 0);
        bar.addView(button, params);
    }

    private void addBarButton(
            LinearLayout bar,
            String label,
            float weight,
            View.OnClickListener listener) {
        Button button = makeKey(label, true);
        button.setTextSize(11);
        button.setOnClickListener(listener);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(38), weight);
        params.setMargins(dp(2), 0, dp(2), 0);
        bar.addView(button, params);
    }

    private void renderMode() {
        if (content == null) {
            return;
        }
        content.removeAllViews();
        if (mode == MODE_PHRASES) {
            renderPhrases();
        } else if (mode == MODE_LETTERS) {
            renderLetters();
        } else {
            renderSymbols();
        }
    }

    private void renderPhrases() {
        ScrollView scrollView = new ScrollView(this);
        scrollView.setFillViewport(true);

        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(5), dp(4), dp(5), dp(5));
        scrollView.addView(panel, new ScrollView.LayoutParams(
                ScrollView.LayoutParams.MATCH_PARENT,
                ScrollView.LayoutParams.WRAP_CONTENT));

        if (storeError != null) {
            addMessage(panel, "Phrase storage unavailable: " + storeError);
            content.addView(scrollView);
            return;
        }

        List<String> phrases;
        try {
            phrases = store.load();
        } catch (IOException error) {
            addMessage(panel, "Could not load phrases: " + error.getMessage());
            content.addView(scrollView);
            return;
        }

        if (phrases.isEmpty()) {
            addMessage(panel, "No phrases yet. Tap Edit to add some.");
        } else {
            TableLayout table = new TableLayout(this);
            table.setStretchAllColumns(true);
            panel.addView(table, new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT));
            for (int index = 0; index < phrases.size(); index += 2) {
                TableRow row = new TableRow(this);
                table.addView(row, new TableLayout.LayoutParams(
                        TableLayout.LayoutParams.MATCH_PARENT,
                        TableLayout.LayoutParams.WRAP_CONTENT));
                addPhraseButton(row, phrases.get(index));
                if (index + 1 < phrases.size()) {
                    addPhraseButton(row, phrases.get(index + 1));
                } else {
                    View spacer = new View(this);
                    row.addView(spacer, new TableRow.LayoutParams(0, 1, 1f));
                }
            }
        }

        TextView hint = new TextView(this);
        hint.setTextColor(0xffbdc1c6);
        hint.setTextSize(11);
        hint.setPadding(dp(5), dp(6), dp(5), dp(2));
        hint.setText("Phrase keys type into the current app. Use Edit to customize them.");
        panel.addView(hint);
        content.addView(scrollView);
    }

    private void addPhraseButton(TableRow row, String phrase) {
        Button button = makeKey(preview(phrase), false);
        button.setTextSize(12);
        button.setMaxLines(3);
        button.setEllipsize(TextUtils.TruncateAt.END);
        button.setOnClickListener(v -> commitPhrase(phrase));
        TableRow.LayoutParams params = new TableRow.LayoutParams(0, dp(58), 1f);
        params.setMargins(dp(3), dp(3), dp(3), dp(3));
        row.addView(button, params);
    }

    private void addMessage(LinearLayout panel, String message) {
        TextView view = new TextView(this);
        view.setTextColor(Color.WHITE);
        view.setTextSize(14);
        view.setPadding(dp(8), dp(16), dp(8), dp(16));
        view.setText(message);
        panel.addView(view);
    }

    private void renderLetters() {
        LinearLayout rows = createKeyRows();
        addCharacterRow(rows, "qwertyuiop");
        addCharacterRow(rows, "asdfghjkl");

        LinearLayout third = keyRow(rows);
        addKey(third, shifted ? "SHIFT" : "shift", 1.45f, v -> {
            shifted = !shifted;
            rebuildRoot();
        }, true);
        addCharacterKeys(third, "zxcvbnm");
        addKey(third, "DEL", 1.45f, v -> pressBackspace(), true);

        LinearLayout bottom = keyRow(rows);
        addKey(bottom, "123", 1.35f, v -> {
            mode = MODE_SYMBOLS;
            rebuildRoot();
        }, true);
        addKey(bottom, ",", 1f, v -> typeText(","), false);
        addKey(bottom, "space", 4f, v -> typeText(" "), false);
        addKey(bottom, ".", 1f, v -> typeText("."), false);
        addKey(bottom, "ENTER", 1.55f, v -> pressEnter(), true);

        content.addView(rows);
    }

    private void renderSymbols() {
        LinearLayout rows = createKeyRows();
        addCharacterRow(rows, "1234567890");
        addPlainKeyRow(rows, new String[]{"-", "/", ":", ";", "(", ")", "$", "&", "@", "\""});

        LinearLayout third = keyRow(rows);
        addPlainKeys(third, new String[]{"#", "+", "=", ".", ",", "?", "!", "'", "\\"});
        addKey(third, "DEL", 1.45f, v -> pressBackspace(), true);

        LinearLayout bottom = keyRow(rows);
        addKey(bottom, "ABC", 1.35f, v -> {
            mode = MODE_LETTERS;
            rebuildRoot();
        }, true);
        addKey(bottom, "_", 1f, v -> typeText("_"), false);
        addKey(bottom, "space", 4f, v -> typeText(" "), false);
        addKey(bottom, "-", 1f, v -> typeText("-"), false);
        addKey(bottom, "ENTER", 1.55f, v -> pressEnter(), true);

        content.addView(rows);
    }

    private LinearLayout createKeyRows() {
        LinearLayout rows = new LinearLayout(this);
        rows.setOrientation(LinearLayout.VERTICAL);
        rows.setPadding(dp(4), dp(3), dp(4), dp(4));
        return rows;
    }

    private LinearLayout keyRow(LinearLayout rows) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        rows.addView(row, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                0,
                1f));
        return row;
    }

    private void addCharacterRow(LinearLayout rows, String characters) {
        LinearLayout row = keyRow(rows);
        addCharacterKeys(row, characters);
    }

    private void addCharacterKeys(LinearLayout row, String characters) {
        List<String> keys = new ArrayList<>();
        for (int index = 0; index < characters.length(); index++) {
            keys.add(String.valueOf(characters.charAt(index)));
        }
        for (String key : keys) {
            String label = shifted ? key.toUpperCase(Locale.ROOT) : key;
            addKey(row, label, 1f, v -> typeLetter(key.charAt(0)), false);
        }
    }

    private void addPlainKeyRow(LinearLayout rows, String[] keys) {
        LinearLayout row = keyRow(rows);
        addPlainKeys(row, keys);
    }

    private void addPlainKeys(LinearLayout row, String[] keys) {
        for (String key : keys) {
            addKey(row, key, 1f, v -> typeText(key), false);
        }
    }

    private void addKey(
            LinearLayout row,
            String label,
            float weight,
            View.OnClickListener listener,
            boolean action) {
        Button button = makeKey(label, action);
        button.setOnClickListener(listener);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(54), weight);
        params.setMargins(dp(2), dp(2), dp(2), dp(2));
        row.addView(button, params);
    }

    private Button makeKey(String label, boolean action) {
        return makeKey(label, action ? COLOR_ACTION : COLOR_KEY);
    }

    private Button makeKey(String label, int backgroundColor) {
        Button button = new Button(this);
        button.setText(label);
        button.setAllCaps(false);
        button.setTextColor(Color.WHITE);
        button.setTextSize(16);
        button.setMinWidth(0);
        button.setMinimumWidth(0);
        button.setMinHeight(0);
        button.setMinimumHeight(0);
        button.setPadding(dp(2), 0, dp(2), 0);

        GradientDrawable background = new GradientDrawable();
        background.setCornerRadius(dp(6));
        background.setColor(backgroundColor);
        button.setBackground(background);
        return button;
    }

    private void typeLetter(char letter) {
        char value = shifted ? Character.toUpperCase(letter) : letter;
        typeText(String.valueOf(value));
        if (shifted) {
            shifted = false;
            rebuildRoot();
        }
    }

    private void typeText(String text) {
        InputConnection connection = getCurrentInputConnection();
        if (connection == null) {
            return;
        }
        connection.finishComposingText();
        connection.commitText(text, 1);
    }

    private void commitPhrase(String phrase) {
        InputConnection connection = getCurrentInputConnection();
        if (connection == null) {
            return;
        }
        connection.finishComposingText();
        List<PhraseAction> actions = new ArrayList<>();
        StringBuilder pending = new StringBuilder();
        int index = 0;
        while (index < phrase.length()) {
            int codePoint = phrase.codePointAt(index);
            if (codePoint == '\r') {
                addTextAction(actions, pending);
                actions.add(PhraseAction.key(KeyEvent.KEYCODE_ENTER));
                index++;
                if (index < phrase.length() && phrase.charAt(index) == '\n') {
                    index++;
                }
                continue;
            }
            if (codePoint == '\n') {
                addTextAction(actions, pending);
                actions.add(PhraseAction.key(KeyEvent.KEYCODE_ENTER));
            } else if (codePoint == '\t') {
                addTextAction(actions, pending);
                actions.add(PhraseAction.key(KeyEvent.KEYCODE_TAB));
            } else {
                pending.appendCodePoint(codePoint);
            }
            index += Character.charCount(codePoint);
        }
        addTextAction(actions, pending);
        runPhraseActions(actions, 0);
    }

    private static void addTextAction(List<PhraseAction> actions, StringBuilder pending) {
        if (pending.length() == 0) {
            return;
        }
        actions.add(PhraseAction.text(pending.toString()));
        pending.setLength(0);
    }

    private void runPhraseActions(List<PhraseAction> actions, int index) {
        if (index >= actions.size()) {
            return;
        }
        PhraseAction action = actions.get(index);
        if (action.text == null) {
            sendDownUpKeyEvents(action.keyCode);
        } else {
            typeText(action.text);
        }
        if (index + 1 >= actions.size()) {
            return;
        }
        long delay = action.text == null ? CONTROL_KEY_DELAY_MS : 0L;
        handler.postDelayed(() -> runPhraseActions(actions, index + 1), delay);
    }

    private static final class PhraseAction {
        final String text;
        final int keyCode;

        private PhraseAction(String text, int keyCode) {
            this.text = text;
            this.keyCode = keyCode;
        }

        static PhraseAction text(String text) {
            return new PhraseAction(text, 0);
        }

        static PhraseAction key(int keyCode) {
            return new PhraseAction(null, keyCode);
        }
    }

    private void pressBackspace() {
        sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL);
    }

    private void pressEnter() {
        sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER);
    }

    private void pressTab() {
        sendDownUpKeyEvents(KeyEvent.KEYCODE_TAB);
    }

    private void openSettings() {
        Intent intent = new Intent(this, MainActivity.class);
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(intent);
    }

    private void showKeyboardPicker() {
        InputMethodManager manager = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (manager != null) {
            manager.showInputMethodPicker();
        }
    }

    private static String preview(String phrase) {
        return phrase.replace("\r", "")
                .replace("\n", "\\n")
                .replace("\t", "\\t");
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
}
