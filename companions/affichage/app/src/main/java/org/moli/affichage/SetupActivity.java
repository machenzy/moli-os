package org.moli.affichage;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.os.Bundle;
import android.text.InputType;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** Local setup: Moli's address and the display's name. Also by adb:
 *  `am start -n org.moli.affichage/.SetupActivity --es baseUrl http://… --es display tele_cuisine`.
 *  And the house's code, typed here, for the cameras of protected rooms. */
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
        form.addView(code);

        Button open = new Button(this);
        open.setText(R.string.code_open);
        open.setOnClickListener(v -> {
            Settings settings = Settings.read(this);
            String typed = code.getText().toString();
            if (settings == null || typed.trim().isEmpty()) {
                status.setText(R.string.invalid);
                return;
            }
            open.setEnabled(false);
            status.setText(R.string.code_sending);
            HouseCode.open(settings, typed, outcome -> {
                open.setEnabled(true);
                code.setText("");
                status.setText(outcome == HouseCode.OK ? R.string.code_ok
                        : outcome == HouseCode.WRONG ? R.string.code_wrong
                        : outcome == HouseCode.LOCKED ? R.string.code_locked : R.string.code_failed);
            });
        });
        form.addView(open);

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
    }
}
