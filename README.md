# Vibe Phrase Pad

A phrase keyboard for AI/vibe-coding input boxes. The original Windows GUI utility is written in Rust; the `android/` directory contains a native Android input-method keyboard with the same customizable phrase-list concept.

## Run

```powershell
cargo build --release
.\target\release\vibe-phrase-pad.exe
```

You can also double-click `target\release\vibe-phrase-pad.exe` after building it.

## Use

1. Click the input box where the text should go (browser chat, IDE prompt, terminal input, and so on).
2. Click a phrase button in Vibe Phrase Pad.

The pad is always topmost, resizable, and non-activating: clicking a button should not steal focus from the target input box. Its title-bar minimize button and taskbar icon let it be minimized and restored. Text is injected with Windows Unicode keyboard input events; the clipboard is not read or overwritten.

## Customize phrases

Click **Edit phrases** in the pad, edit the opened file, save it, then click **Reload phrases**.

The default file is:

```text
%APPDATA%\VibePhrasePad\phrases.txt
```

Format:

- one phrase per line;
- blank lines and lines starting with `#` are ignored;
- `\n` means Enter, `\t` means Tab, `\\` means a literal backslash, and `\#` means a literal leading `#`.

Set the `VIBE_PHRASE_PAD_DIR` environment variable to use a different configuration directory.

## Content-addressed phrase history

Every loaded phrase-file revision is stored as an immutable SHA-256-named object under `objects/`; `history` records the revision order. **Undo edit** restores the previous verified content-addressed revision. Identical revisions are naturally deduplicated.

## Verify

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
cargo run --example injection_smoke
```

The smoke example temporarily creates its own target edit window and verifies phrase injection, focus retention, resizing, minimize/restore, reload, and undo.

## Android keyboard

The `android/` directory contains a native Android input-method app. Unlike the Windows utility, it is a real keyboard replacement: after it is enabled and selected in Android's input-method settings, it appears inside any app's text field.

Features:

- a **Phrases** pane with the same one-phrase-per-line format as the Windows pad;
- `\n` and `\t` escapes are sent as Enter and Tab key presses;
- basic **ABC** and **123** keyboards for normal typing;
- a keyboard-switching button for changing back to another installed IME;
- an app screen for enabling the keyboard, choosing it, editing phrases, resetting defaults, and undoing to a prior hash-verified phrase revision.

Build the debug APK with a JDK and Android SDK installed:

```powershell
cd android
.\gradlew.bat testDebugUnitTest lintDebug assembleDebug
```

The APK is written to `android\app\build\outputs\apk\debug\app-debug.apk`. Install it with `adb install path\to\app-debug.apk`, then open the app and follow the two setup buttons.

For a signed non-debuggable release APK, create `android\keystore.properties` locally with this format:

```properties
storeFile=release-key.jks
keyAlias=your-key-alias
storePassword=your-store-password
keyPassword=your-key-password
```

For a standard PKCS12 keystore, use the same password for `storePassword` and `keyPassword`; PKCS12 does not support separate key passwords. Keep the referenced keystore and passwords private and backed up; they are intentionally excluded from git. Android uses the signing key as the app's update identity, so losing it means future versions cannot be installed as in-place upgrades. Then run:

```powershell
cd android
.\gradlew.bat assembleRelease
```

The signed APK is written to `android\app\build\outputs\apk\release\app-release.apk`.

## Limitations

Windows utility:

- Windows-only.
- Windows UIPI blocks input into higher-integrity targets. If the target application runs as administrator, run this pad as administrator too.
- Input cannot be injected into secure desktops such as UAC prompts or the Windows sign-in screen.

Android keyboard:

- Android does not permit an app to enable or select itself programmatically; those two setup steps must be approved in system dialogs.
- The QWERTY/symbol keyboard is intentionally lightweight and does not yet include suggestions, swipe typing, or autocorrect.
