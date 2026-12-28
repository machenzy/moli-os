package org.moli.affichage;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** Local setup: Moli's address and the display's name. Also by adb:
 *  `am start -n org.moli.affichage/.SetupActivity --es baseUrl http://… --es display tele_cuisine`.
 *  And the house's code, typed here, for the cameras of protected rooms. Made
 *  for a remote: the arrows go through every field and button in order, and
 *  the field they are on is lit. */
public final class SetupActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setPadding(56, 32, 56, 32);

        TextView help = new TextView(this);
        help.setText(R.string.setup_help);
        help.setTextSize(18);
        form.addView(help);

        EditText address = new EditText(this);
        address.setHint(R.string.base_url);
        address.setSingleLine(true);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        form.addView(address);

        EditText name = new EditText(this);
        name.setHint(R.string.display_name);
        name.setSingleLine(true);
        form.addView(name);

        TextView status = new TextView(this);

        Settings saved = Settings.read(this);
        if (saved != null) {
            address.setText(saved.baseUrl);
            name.setText(saved.display);
        }
        Intent intent = getIntent();
        if (intent != null && intent.hasExtra("baseUrl")) {
            String asked = intent.getStringExtra("baseUrl");
            String display = intent.getStringExtra("display");
            address.setText(asked);
            name.setText(display == null ? "" : display);
            status.setText(Settings.save(this, asked, display) ? R.string.saved : R.string.invalid);
        }

        Button save = new Button(this);
        save.setText(R.string.save);
        save.setOnClickListener(v -> status.setText(
                Settings.save(this, address.getText().toString(), name.getText().toString()) ? R.string.saved : R.string.invalid));
        form.addView(save);
        form.addView(status);

        Button preview = new Button(this);
        preview.setText(R.string.preview);
        preview.setOnClickListener(v -> {
            if (Settings.read(this) == null) status.setText(R.string.invalid);
            else startActivity(new Intent(this, PreviewActivity.class));
        });
        form.addView(preview);

        TextView codeHelp = new TextView(this);
        codeHelp.setText(R.string.code_help);
        codeHelp.setPadding(0, 32, 0, 0);
        form.addView(codeHelp);

        EditText code = new EditText(this);
        code.setHint(R.string.code_hint);
        code.setSingleLine(true);
        code.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        code.setImeOptions(EditorInfo.IME_ACTION_DONE);
        form.addView(code);

        // Beside the code, and not at the top: the screen may have scrolled.
        TextView codeStatus = new TextView(this);

        Button open = new Button(this);
        open.setText(R.string.code_open);
        open.setOnClickListener(v -> {
            Settings settings = Settings.read(this);
            String typed = code.getText().toString();
            if (settings == null) {
                codeStatus.setText(R.string.invalid);
                return;
            }
            if (typed.trim().isEmpty()) {
                codeStatus.setText(R.string.code_empty);
                type(code);
                return;
            }
            open.setEnabled(false);
            codeStatus.setText(R.string.code_sending);
            HouseCode.open(settings, typed, outcome -> {
                open.setEnabled(true);
                code.setText("");
                codeStatus.setText(outcome == HouseCode.OK ? R.string.code_ok
                        : outcome == HouseCode.WRONG ? R.string.code_wrong
                        : outcome == HouseCode.LOCKED ? R.string.code_locked : R.string.code_failed);
            });
        });
        // The keyboard's Done key sends the code.
        code.setOnEditorActionListener((v, action, event) -> {
            if (action != EditorInfo.IME_ACTION_DONE) return false;
            if (open.isEnabled()) open.performClick();
            return true;
        });
        form.addView(open);
        form.addView(codeStatus);

        Button dreams = new Button(this);
        dreams.setText(R.string.screensaver_settings);
        dreams.setOnClickListener(v -> {
            try {
                startActivity(new Intent(android.provider.Settings.ACTION_DREAM_SETTINGS));
            } catch (ActivityNotFoundException none) {
                status.setText(R.string.no_settings);
            }
        });
        form.addView(dreams);

        ScrollView scroll = new ScrollView(this);
        scroll.addView(form);
        setContentView(scroll);

        light(address);
        light(name);
        light(code);
        chain(address, name, save, preview, code, open, dreams);
        // Already set up: one comes back here for the code, every 30 days.
        if (Settings.read(this) != null) code.requestFocus();
    }

    /** The arrows go from each view to the next: on a TV, Android's own choice
     *  could pass over the code field. */
    private static void chain(View... views) {
        for (View view : views) view.setId(View.generateViewId());
        for (int i = 0; i < views.length; i++) {
            if (i > 0) views[i].setNextFocusUpId(views[i - 1].getId());
            if (i < views.length - 1) views[i].setNextFocusDownId(views[i + 1].getId());
        }
    }

    /** A field the remote is on shows it: its line alone is hard to see from afar. */
    private static void light(EditText field) {
        Drawable plain = field.getBackground();
        field.setOnFocusChangeListener((v, focused) -> {
            if (focused) v.setBackgroundColor(0x663D8BFF);
            else v.setBackground(plain);
        });
    }

    private void type(EditText field) {
        field.requestFocus();
        InputMethodManager keyboard = getSystemService(InputMethodManager.class);
        if (keyboard != null) keyboard.showSoftInput(field, 0);
    }
}
