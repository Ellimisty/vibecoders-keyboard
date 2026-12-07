# Vibe Phrase Pad

A small Windows GUI utility written in Rust. It works like a tiny on-screen keyboard whose keys are complete phrases commonly typed into AI/vibe-coding input boxes.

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

## Limitations

- Windows-only.
- Windows UIPI blocks input into higher-integrity targets. If the target application runs as administrator, run this pad as administrator too.
- Input cannot be injected into secure desktops such as UAC prompts or the Windows sign-in screen.
