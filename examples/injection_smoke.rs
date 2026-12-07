use std::error::Error;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetActiveWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const EXPECTED_PHRASE: &str = "Alpha test";

fn main() -> Result<(), Box<dyn Error>> {
    let store_dir = temporary_store_dir();
    fs::create_dir_all(&store_dir)?;
    fs::write(
        store_dir.join("phrases.txt"),
        format!("{EXPECTED_PHRASE}\nSecond phrase\n"),
    )?;

    let pad_exe = pad_exe_path()?;
    if !pad_exe.exists() {
        return Err(format!(
            "{} does not exist; run `cargo build` before this smoke test",
            pad_exe.display()
        )
        .into());
    }

    let mut child = Command::new(&pad_exe)
        .env("VIBE_PHRASE_PAD_DIR", &store_dir)
        .spawn()?;

    let result = run_smoke_test(&store_dir);
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&store_dir);
    result
}

fn run_smoke_test(store_dir: &Path) -> Result<(), Box<dyn Error>> {
    let module = unsafe { GetModuleHandleW(None) }?;
    let instance = HINSTANCE(module.0);
    let (target, edit) = create_target(instance)?;

    let pad = wait_for_pad_window(Duration::from_secs(5))
        .ok_or("Vibe Phrase Pad window did not appear")?;
    let button = wait_for_button(pad, EXPECTED_PHRASE, Duration::from_secs(5))
        .ok_or_else(|| format!("button {EXPECTED_PHRASE:?} did not appear"))?;

    unsafe {
        let _ = ShowWindow(target, SW_SHOWNORMAL);
    }
    if !force_foreground(target) {
        return Err("could not move the smoke-test target window to the foreground".into());
    }
    unsafe {
        let _ = SetFocus(Some(edit));
    }
    pump_messages();
    sleep(Duration::from_millis(150));
    pump_messages();

    let foreground_before = unsafe { GetForegroundWindow() };
    let focus_before = unsafe { GetFocus() };
    if foreground_before != target || focus_before != edit {
        let _ = unsafe { DestroyWindow(target) };
        return Err(format!(
            "target focus precondition failed: foreground={foreground_before:?}, target={target:?}, focus={focus_before:?}, edit={edit:?}"
        )
        .into());
    }

    click_button(button);
    let text = wait_for_window_text(edit, EXPECTED_PHRASE, Duration::from_secs(3));
    let foreground_after = unsafe { GetForegroundWindow() };
    let focus_after = unsafe { GetFocus() };
    if text != EXPECTED_PHRASE {
        let _ = unsafe { DestroyWindow(target) };
        return Err(format!(
            "injected text mismatch: expected {EXPECTED_PHRASE:?}, got {text:?}; foreground_after={foreground_after:?}, focus_after={focus_after:?}"
        )
        .into());
    }
    if foreground_after != target {
        let _ = unsafe { DestroyWindow(target) };
        return Err(format!(
            "text was injected, but foreground changed from target {target:?} to {foreground_after:?}"
        )
        .into());
    }

    const REVISED_PHRASE: &str = "Gamma revision";
    fs::write(store_dir.join("phrases.txt"), format!("{REVISED_PHRASE}\n"))?;
    let reload = wait_for_button(pad, "Reload phrases", Duration::from_secs(3))
        .ok_or("Reload phrases button did not appear")?;
    click_button(reload);
    let revised_button = wait_for_button(pad, REVISED_PHRASE, Duration::from_secs(3))
        .ok_or("reloaded phrase button did not appear")?;
    set_window_text(edit, "");
    click_button(revised_button);
    let revised_text = wait_for_window_text(edit, REVISED_PHRASE, Duration::from_secs(3));
    if revised_text != REVISED_PHRASE {
        let _ = unsafe { DestroyWindow(target) };
        return Err(format!(
            "reloaded phrase injection mismatch: expected {REVISED_PHRASE:?}, got {revised_text:?}"
        )
        .into());
    }

    let undo = wait_for_button(pad, "Undo edit", Duration::from_secs(3))
        .ok_or("Undo edit button did not appear")?;
    click_button(undo);
    let restored_button = wait_for_button(pad, EXPECTED_PHRASE, Duration::from_secs(3));
    let Some(restored_button) = restored_button else {
        let _ = unsafe { DestroyWindow(target) };
        return Err("undo did not restore the original phrase button".into());
    };

    let window_result = verify_window_behavior(pad, restored_button);
    let _ = unsafe { DestroyWindow(target) };
    pump_messages();
    window_result?;

    println!(
        "injection smoke test passed: injection, no-focus-change, resize, minimize/restore, reload, and undo all verified"
    );
    Ok(())
}

fn verify_window_behavior(pad: HWND, button: HWND) -> Result<(), Box<dyn Error>> {
    let style = unsafe { GetWindowLongPtrW(pad, GWL_STYLE) } as u32;
    if style & WS_THICKFRAME.0 == 0 || style & WS_MINIMIZEBOX.0 == 0 {
        return Err("pad window is missing its resize border or minimize box".into());
    }
    let ex_style = unsafe { GetWindowLongPtrW(pad, GWL_EXSTYLE) } as u32;
    if ex_style & WS_EX_APPWINDOW.0 == 0
        || ex_style & WS_EX_NOACTIVATE.0 == 0
        || ex_style & WS_EX_TOOLWINDOW.0 != 0
    {
        return Err("pad window is missing taskbar restore or no-activate behavior".into());
    }

    let original_width = window_rect(button)?.right - window_rect(button)?.left;
    unsafe {
        SetWindowPos(
            pad,
            None,
            0,
            0,
            820,
            460,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
    }
    sleep(Duration::from_millis(100));
    pump_messages();
    let resized = window_rect(button)?;
    if resized.right - resized.left <= original_width {
        return Err("resizing the pad did not resize/reposition its phrase buttons".into());
    }

    unsafe {
        let _ = ShowWindow(pad, SW_MINIMIZE);
    }
    if !wait_until(
        || unsafe { IsIconic(pad) }.as_bool(),
        Duration::from_secs(3),
    ) {
        return Err("pad window did not minimize".into());
    }
    unsafe {
        let _ = ShowWindow(pad, SW_RESTORE);
    }
    if !wait_until(
        || !unsafe { IsIconic(pad) }.as_bool(),
        Duration::from_secs(3),
    ) {
        return Err("pad window did not restore from minimized state".into());
    }

    Ok(())
}

fn window_rect(hwnd: HWND) -> windows::core::Result<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect)? };
    Ok(rect)
}

fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        pump_messages();
        if condition() {
            return true;
        }
        sleep(Duration::from_millis(40));
    }
    false
}

fn click_button(button: HWND) {
    unsafe {
        SendMessageW(button, BM_CLICK, None, None);
    }
}

fn wait_for_window_text(hwnd: HWND, expected: &str, timeout: Duration) -> String {
    let deadline = Instant::now() + timeout;
    let mut text = String::new();
    while Instant::now() < deadline {
        pump_messages();
        text = window_text(hwnd);
        if text == expected {
            break;
        }
        sleep(Duration::from_millis(40));
    }
    text
}

fn set_window_text(hwnd: HWND, text: &str) {
    let text_wide = wide(text);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(text_wide.as_ptr()));
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn create_target(instance: HINSTANCE) -> Result<(HWND, HWND), Box<dyn Error>> {
    let class_name = w!("VibePhrasePadSmokeTarget");
    let window_class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(target_window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: Default::default(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }?,
        hbrBackground: unsafe { GetSysColorBrush(COLOR_WINDOW) },
        lpszMenuName: PCWSTR::null(),
        lpszClassName: class_name,
    };
    if unsafe { RegisterClassW(&window_class) } == 0 {
        return Err(Box::new(windows::core::Error::from_thread()));
    }

    let target = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("Vibe Phrase Pad Smoke Target"),
            WS_OVERLAPPEDWINDOW,
            80,
            80,
            540,
            230,
            None,
            None,
            Some(instance),
            None,
        )
    }?;

    let edit = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            PCWSTR::null(),
            WINDOW_STYLE(
                WS_CHILD.0
                    | WS_VISIBLE.0
                    | WS_BORDER.0
                    | ES_MULTILINE as u32
                    | ES_AUTOVSCROLL as u32,
            ),
            12,
            12,
            500,
            160,
            Some(target),
            Some(HMENU(std::ptr::without_provenance_mut::<c_void>(1))),
            Some(instance),
            None,
        )
    }?;

    unsafe {
        let _ = ShowWindow(target, SW_SHOWNORMAL);
    }
    Ok((target, edit))
}

unsafe extern "system" fn target_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_DESTROY {
        unsafe {
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn wait_for_pad_window(timeout: Duration) -> Option<HWND> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Ok(hwnd) = unsafe { FindWindowW(w!("VibePhrasePadWindow"), w!("Vibe Phrase Pad")) } {
            return Some(hwnd);
        }
        pump_messages();
        sleep(Duration::from_millis(50));
    }
    None
}

fn wait_for_button(parent: HWND, caption: &str, timeout: Duration) -> Option<HWND> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(button) = find_button(parent, caption) {
            return Some(button);
        }
        pump_messages();
        sleep(Duration::from_millis(50));
    }
    None
}

fn find_button(parent: HWND, caption: &str) -> Option<HWND> {
    let mut previous = None;
    loop {
        let button = unsafe { FindWindowExW(Some(parent), previous, w!("BUTTON"), PCWSTR::null()) };
        let Ok(button) = button else {
            return None;
        };
        if window_text(button) == caption {
            return Some(button);
        }
        previous = Some(button);
    }
}

fn window_text(hwnd: HWND) -> String {
    let mut buffer = [0u16; 1024];
    let length = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    if length <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..length as usize])
}

fn force_foreground(hwnd: HWND) -> bool {
    unsafe {
        if GetForegroundWindow() == hwnd {
            return true;
        }
        let foreground = GetForegroundWindow();
        let current_thread = GetCurrentThreadId();
        let foreground_thread = if foreground.is_invalid() {
            0
        } else {
            GetWindowThreadProcessId(foreground, None)
        };
        let attached = foreground_thread != 0 && foreground_thread != current_thread;
        if attached {
            let _ = AttachThreadInput(current_thread, foreground_thread, true);
        }
        let _ = BringWindowToTop(hwnd);
        let set_foreground = SetForegroundWindow(hwnd).as_bool();
        let _ = SetActiveWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(current_thread, foreground_thread, false);
        }
        set_foreground || GetForegroundWindow() == hwnd
    }
}

fn pump_messages() {
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn pad_exe_path() -> Result<PathBuf, Box<dyn Error>> {
    let example_exe = std::env::current_exe()?;
    let profile_dir = example_exe
        .parent()
        .and_then(|path| path.parent())
        .ok_or("could not derive cargo profile directory")?;
    Ok(profile_dir.join("vibe-phrase-pad.exe"))
}

fn temporary_store_dir() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time before epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "vibe-phrase-pad-smoke-{}-{stamp}",
        std::process::id()
    ))
}
