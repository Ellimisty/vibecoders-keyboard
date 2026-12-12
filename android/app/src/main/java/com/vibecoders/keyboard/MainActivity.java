package com.vibecoders.keyboard;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.os.Bundle;
import android.provider.Settings;
import android.text.InputType;
import android.view.View;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.IOException;

public final class MainActivity extends Activity {
    private PhraseStore store;
    private EditText editor;
    private TextView status;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        try {
            store = PhraseStore.open(this);
        } catch (IOException error) {
            store = null;
        }

        ScrollView scrollView = new ScrollView(this);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        int padding = dp(18);
        root.setPadding(padding, padding, padding, padding);
        scrollView.addView(root);
        setContentView(scrollView);

        TextView title = new TextView(this);
        title.setText("Vibe Keyboard");
        title.setTextSize(26);
        title.setTextColor(Color.BLACK);
        title.setTypeface(null, android.graphics.Typeface.BOLD);
        root.addView(title);

        TextView instructions = new TextView(this);
        instructions.setTextSize(14);
        instructions.setPadding(0, dp(8), 0, dp(12));
        instructions.setText(
                "1. Tap Enable keyboard and turn on Vibe Keyboard.\n"
                        + "2. Tap Choose keyboard in a text field and select it.\n"
                        + "3. Use the Phrases pane for one-tap prompts, or ABC/123 for normal typing.");
        root.addView(instructions);

        LinearLayout setupRow = new LinearLayout(this);
        setupRow.setOrientation(LinearLayout.HORIZONTAL);
        root.addView(setupRow);
        addButton(setupRow, "Enable keyboard", v -> startActivity(
                new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)));
        addButton(setupRow, "Choose keyboard", v -> showKeyboardPicker());

        TextView editorLabel = new TextView(this);
        editorLabel.setTextSize(16);
        editorLabel.setPadding(0, dp(16), 0, dp(6));
        editorLabel.setText("Phrases (one per line)");
        root.addView(editorLabel);

        editor = new EditText(this);
        editor.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        editor.setMinLines(11);
        editor.setTextSize(14);
        editor.setHorizontallyScrolling(true);
        editor.setSingleLine(false);
        root.addView(editor, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT));

        TextView formatHelp = new TextView(this);
        formatHelp.setTextSize(12);
        formatHelp.setPadding(0, dp(5), 0, dp(8));
        formatHelp.setText("Blank lines and # comments are ignored. Escapes: \\n = Enter, \\t = Tab, \\\\ = backslash, \\# = leading #.");
        root.addView(formatHelp);

        LinearLayout editRowOne = new LinearLayout(this);
        editRowOne.setOrientation(LinearLayout.HORIZONTAL);
        root.addView(editRowOne);
        addButton(editRowOne, "Save phrases", v -> savePhrases());
        addButton(editRowOne, "Reload", v -> loadPhrases(true));

        LinearLayout editRowTwo = new LinearLayout(this);
        editRowTwo.setOrientation(LinearLayout.HORIZONTAL);
        root.addView(editRowTwo);
        addButton(editRowTwo, "Undo edit", v -> undoEdit());
        addButton(editRowTwo, "Reset defaults", v -> resetDefaults());

        status = new TextView(this);
        status.setTextSize(13);
        status.setPadding(0, dp(10), 0, 0);
        root.addView(status);

        if (store == null) {
            setStatus("Phrase storage is unavailable.");
            editor.setEnabled(false);
        } else {
            loadPhrases(false);
        }
    }

    private void addButton(LinearLayout row, String label, View.OnClickListener listener) {
        Button button = new Button(this);
        button.setText(label);
        button.setAllCaps(false);
        button.setOnClickListener(listener);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                0,
                LinearLayout.LayoutParams.WRAP_CONTENT,
                1f);
        params.setMargins(dp(3), dp(2), dp(3), dp(2));
        row.addView(button, params);
    }

    private void loadPhrases(boolean announce) {
        if (store == null) {
            return;
        }
        try {
            editor.setText(store.readRaw());
            editor.setSelection(0);
            if (announce) {
                setStatus("Reloaded phrase file. Unsaved editor changes were discarded.");
            } else {
                setStatus("Edit phrases, then tap Save phrases.");
            }
        } catch (IOException error) {
            setStatus("Could not load phrases: " + error.getMessage());
        }
    }

    private void savePhrases() {
        if (store == null) {
            return;
        }
        try {
            store.saveRaw(editor.getText().toString());
            int count = PhraseStore.parsePhrases(editor.getText().toString()).size();
            setStatus("Saved " + count + " phrases. Open or reopen the keyboard to use them.");
        } catch (IOException error) {
            setStatus("Could not save phrases: " + error.getMessage());
        }
    }

    private void undoEdit() {
        if (store == null) {
            return;
        }
        try {
            if (store.undo()) {
                editor.setText(store.readRaw());
                setStatus("Restored the previous verified phrase revision.");
            } else {
                setStatus("No earlier phrase revision is available.");
            }
        } catch (IOException error) {
            setStatus("Undo failed: " + error.getMessage());
        }
    }

    private void resetDefaults() {
        if (store == null) {
            return;
        }
        try {
            store.resetToDefault();
            editor.setText(store.readRaw());
            setStatus("Default phrases restored. Use Undo edit if this was accidental.");
        } catch (IOException error) {
            setStatus("Reset failed: " + error.getMessage());
        }
    }

    private void showKeyboardPicker() {
        InputMethodManager manager = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (manager != null) {
            manager.showInputMethodPicker();
        }
    }

    private void setStatus(String message) {
        if (status != null) {
            status.setText(message);
        }
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
}
