#![windows_subsystem = "windows"]

mod inject;
mod phrases;

use std::error::Error;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use inject::inject_text;
use phrases::PhraseStore;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DeleteObject, FF_SWISS, FW_NORMAL, GetSysColorBrush, HFONT, HGDIOBJ,
    OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
    GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CLIENT_WIDTH: i32 = 640;
const GRID_COLUMNS: usize = 3;
const ID_EDIT: usize = 10;
const ID_RELOAD: usize = 11;
const ID_UNDO: usize = 12;
const ID_STATUS: usize = 13;
const ID_PHRASE_BASE: usize = 1000;
const WM_REBUILD: u32 = WM_APP + 1;

struct AppState {
    instance: HINSTANCE,
    store: PhraseStore,
    phrases: Vec<String>,
    controls: Vec<HWND>,
    status_hwnd: HWND,
    status_text: String,
    font: HFONT,
}

impl AppState {
    fn new(instance: HINSTANCE, store: PhraseStore, phrases: Vec<String>) -> Self {
        let status_text = format!(
            "Ready: {} phrases loaded. Click a target text box first.",
            phrases.len()
        );
        Self {
            instance,
            store,
            phrases,
            controls: Vec::new(),
            status_hwnd: HWND(ptr::null_mut()),
            status_text,
            font: HFONT(ptr::null_mut()),
        }
    }
}

fn main() {
    if let Err(error) = run() {
        let text = wide(&format!("Vibe Phrase Pad failed to start:\n{error}"));
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(text.as_ptr()),
                w!("Vibe Phrase Pad"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let module = unsafe { GetModuleHandleW(None) }?;
    let instance = HINSTANCE(module.0);
    let store = PhraseStore::open()?;
    let phrases = store.load()?;
    let initial_dpi = unsafe { GetDpiForSystem() }.max(96);
    let initial_layout = compute_layout(phrases.len(), initial_dpi);
    let (width, height) = window_size_for_client(
        initial_layout.client_width,
        initial_layout.client_height,
        initial_dpi,
    )?;
    let state = Box::new(AppState::new(instance, store, phrases));
    let state_ptr = Box::into_raw(state);

    let class_name = w!("VibePhrasePadWindow");
    let window_class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: Default::default(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }?,
        hbrBackground: unsafe { GetSysColorBrush(COLOR_BTNFACE) },
        lpszMenuName: PCWSTR::null(),
        lpszClassName: class_name,
    };

    if unsafe { RegisterClassW(&window_class) } == 0 {
        unsafe {
            drop(Box::from_raw(state_ptr));
        }
        return Err(Box::new(windows::core::Error::from_thread()));
    }

    let hwnd_result = unsafe {
        CreateWindowExW(
            main_ex_style(),
            class_name,
            w!("Vibe Phrase Pad"),
            main_style(),
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width,
            height,
            None,
            None,
            Some(instance),
            Some(state_ptr as *const c_void),
        )
    };

    let hwnd = match hwnd_result {
        Ok(hwnd) => hwnd,
        Err(error) => return Err(Box::new(error)),
    };

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    Ok(())
}

fn main_style() -> WINDOW_STYLE {
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_CLIPCHILDREN.0)
}

fn main_ex_style() -> WINDOW_EX_STYLE {
    WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            let create_struct = lparam.0 as *const CREATESTRUCTW;
            if create_struct.is_null() {
                return LRESULT(-1);
            }
            let state = unsafe { (*create_struct).lpCreateParams as *mut AppState };
            if state.is_null() {
                return LRESULT(-1);
            }
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
                (*state).font = create_font(window_dpi(hwnd));
                rebuild_controls(hwnd, &mut *state);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
            if state.is_null() {
                return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
            }
            let control_id = wparam.0 & 0xffff;
            let notification = ((wparam.0 >> 16) & 0xffff) as u32;
            if notification == BN_CLICKED {
                unsafe {
                    handle_command(hwnd, &mut *state, control_id);
                }
            }
            LRESULT(0)
        }
        WM_REBUILD => {
            let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
            if !state.is_null() {
                unsafe {
                    rebuild_controls(hwnd, &mut *state);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_DPICHANGED => {
            let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
            if !state.is_null() {
                let dpi = (wparam.0 & 0xffff) as u32;
                unsafe {
                    let old_font = (*state).font;
                    (*state).font = create_font(if dpi == 0 { window_dpi(hwnd) } else { dpi });
                    rebuild_controls(hwnd, &mut *state);
                    if !old_font.is_invalid() {
                        let _ = DeleteObject(HGDIOBJ(old_font.0));
                    }
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
            if !state.is_null() {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    let state = Box::from_raw(state);
                    if !state.font.is_invalid() {
                        let _ = DeleteObject(HGDIOBJ(state.font.0));
                    }
                }
            }
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn handle_command(hwnd: HWND, state: &mut AppState, control_id: usize) {
    if control_id >= ID_PHRASE_BASE {
        let phrase_index = control_id - ID_PHRASE_BASE;
        let Some(phrase) = state.phrases.get(phrase_index).cloned() else {
            return;
        };
        match inject_text(&phrase) {
            Ok(()) => set_status(
                state,
                &format!(
                    "Injected {} characters: {}",
                    phrase.chars().count(),
                    one_line(&phrase)
                ),
            ),
            Err(error) => set_status(
                state,
                &format!(
                    "Injection failed: {error}. If the target runs as administrator, run this pad as administrator too."
                ),
            ),
        }
        return;
    }

    match control_id {
        ID_EDIT => match open_config_file(state.store.working_path()) {
            Ok(()) => set_status(
                state,
                "Phrase file opened. Save it, then click Reload phrases.",
            ),
            Err(error) => set_status(state, &format!("Could not open phrase file: {error}")),
        },
        ID_RELOAD => match state.store.load() {
            Ok(phrases) => {
                let count = phrases.len();
                state.phrases = phrases;
                set_status(state, &format!("Reloaded {count} phrases."));
                queue_rebuild(hwnd);
            }
            Err(error) => set_status(state, &format!("Reload failed: {error}")),
        },
        ID_UNDO => match state.store.undo() {
            Ok(true) => match state.store.load() {
                Ok(phrases) => {
                    let count = phrases.len();
                    state.phrases = phrases;
                    set_status(
                        state,
                        &format!("Restored the previous phrase revision ({count} phrases)."),
                    );
                    queue_rebuild(hwnd);
                }
                Err(error) => set_status(state, &format!("Undo reload failed: {error}")),
            },
            Ok(false) => set_status(state, "No earlier phrase revision is available."),
            Err(error) => set_status(state, &format!("Undo failed: {error}")),
        },
        _ => {}
    }
}

fn queue_rebuild(hwnd: HWND) {
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_REBUILD, WPARAM(0), LPARAM(0));
    }
}

fn rebuild_controls(hwnd: HWND, state: &mut AppState) {
    clear_controls(state);

    let dpi = window_dpi(hwnd);
    let layout = compute_layout(state.phrases.len(), dpi);
    resize_client(hwnd, layout.client_width, layout.client_height);

    if let Ok(control) = create_control(
        hwnd,
        state.instance,
        w!("STATIC"),
        "Click target input, then click a phrase. Topmost pad; clicks do not steal focus.",
        0,
        layout.margin,
        layout.margin,
        layout.client_width - layout.margin * 2,
        layout.header_height,
        ID_STATUS + 100,
        state.font,
    ) {
        state.controls.push(control);
    }

    for (index, phrase) in state.phrases.iter().enumerate() {
        let row = index / GRID_COLUMNS;
        let column = index % GRID_COLUMNS;
        let x = layout.margin + column as i32 * (layout.button_width + layout.gap);
        let y = layout.grid_top + row as i32 * (layout.button_height + layout.gap);
        if let Ok(control) = create_control(
            hwnd,
            state.instance,
            w!("BUTTON"),
            phrase,
            BS_MULTILINE as u32,
            x,
            y,
            layout.button_width,
            layout.button_height,
            ID_PHRASE_BASE + index,
            state.font,
        ) {
            state.controls.push(control);
        }
    }

    let action_width = scale(88, dpi);
    let action_height = layout.footer_height;
    let mut x = layout.margin;
    for (id, text) in [
        (ID_EDIT, "Edit phrases"),
        (ID_RELOAD, "Reload phrases"),
        (ID_UNDO, "Undo edit"),
    ] {
        if let Ok(control) = create_control(
            hwnd,
            state.instance,
            w!("BUTTON"),
            text,
            0,
            x,
            layout.footer_y,
            action_width,
            action_height,
            id,
            state.font,
        ) {
            state.controls.push(control);
        }
        x += action_width + layout.gap;
    }

    let status_x = x;
    let status_width = (layout.client_width - layout.margin - status_x).max(scale(120, dpi));
    if let Ok(control) = create_control(
        hwnd,
        state.instance,
        w!("STATIC"),
        &state.status_text,
        0,
        status_x,
        layout.footer_y,
        status_width,
        action_height,
        ID_STATUS,
        state.font,
    ) {
        state.status_hwnd = control;
        state.controls.push(control);
    }
}

fn clear_controls(state: &mut AppState) {
    for control in state.controls.drain(..) {
        unsafe {
            let _ = DestroyWindow(control);
        }
    }
    state.status_hwnd = HWND(ptr::null_mut());
}

#[allow(clippy::too_many_arguments)]
fn create_control(
    parent: HWND,
    instance: HINSTANCE,
    class_name: PCWSTR,
    text: &str,
    extra_style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    control_id: usize,
    font: HFONT,
) -> windows::core::Result<HWND> {
    let text_wide = wide(text);
    let control = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            PCWSTR(text_wide.as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | extra_style),
            x,
            y,
            width,
            height,
            Some(parent),
            Some(HMENU(std::ptr::without_provenance_mut::<c_void>(
                control_id,
            ))),
            Some(instance),
            None,
        )
    }?;
    if !font.is_invalid() {
        unsafe {
            SendMessageW(
                control,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
    }
    Ok(control)
}

fn resize_client(hwnd: HWND, width: i32, height: i32) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    if adjust_window_rect(&mut rect, window_dpi(hwnd)).is_ok() {
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

fn window_size_for_client(width: i32, height: i32, dpi: u32) -> windows::core::Result<(i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    adjust_window_rect(&mut rect, dpi)?;
    Ok((rect.right - rect.left, rect.bottom - rect.top))
}

fn adjust_window_rect(rect: &mut RECT, dpi: u32) -> windows::core::Result<()> {
    unsafe {
        AdjustWindowRectExForDpi(rect, main_style(), false, main_ex_style(), dpi)
            .or_else(|_| AdjustWindowRectEx(rect, main_style(), false, main_ex_style()))
    }
}

#[derive(Clone, Copy)]
struct Layout {
    client_width: i32,
    client_height: i32,
    margin: i32,
    gap: i32,
    header_height: i32,
    grid_top: i32,
    button_width: i32,
    button_height: i32,
    footer_y: i32,
    footer_height: i32,
}

fn compute_layout(phrase_count: usize, dpi: u32) -> Layout {
    let margin = scale(12, dpi);
    let gap = scale(8, dpi);
    let header_height = scale(22, dpi);
    let client_width = scale(CLIENT_WIDTH, dpi);
    let content_width = client_width - margin * 2;
    let button_width = (content_width - gap * (GRID_COLUMNS as i32 - 1)) / GRID_COLUMNS as i32;
    let button_height = scale(42, dpi);
    let rows = phrase_count.div_ceil(GRID_COLUMNS) as i32;
    let grid_top = margin + header_height + gap;
    let footer_y = grid_top
        + if rows == 0 {
            0
        } else {
            rows * (button_height + gap)
        };
    let footer_height = scale(32, dpi);
    let client_height = footer_y + footer_height + margin;

    Layout {
        client_width,
        client_height,
        margin,
        gap,
        header_height,
        grid_top,
        button_width,
        button_height,
        footer_y,
        footer_height,
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    ((value as i64 * dpi as i64 + 48) / 96) as i32
}

fn window_dpi(hwnd: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 96 } else { dpi }
}

fn create_font(dpi: u32) -> HFONT {
    let face = wide("Segoe UI");
    let height = -scale(12, dpi);
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

fn set_status(state: &mut AppState, text: &str) {
    state.status_text = text.to_string();
    if !state.status_hwnd.is_invalid() {
        let text_wide = wide(text);
        unsafe {
            let _ = SetWindowTextW(state.status_hwnd, PCWSTR(text_wide.as_ptr()));
        }
    }
}

fn open_config_file(path: &Path) -> Result<(), String> {
    let operation = wide("open");
    let file = wide(&path.as_os_str().to_string_lossy());
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        return Ok(());
    }

    let notepad = wide("notepad.exe");
    let quoted_file = wide(&format!("\"{}\"", path.display()));
    let fallback = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(notepad.as_ptr()),
            PCWSTR(quoted_file.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if fallback.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!(
            "ShellExecute returned {} then {}",
            result.0 as isize, fallback.0 as isize
        ))
    }
}

fn one_line(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    const LIMIT: usize = 42;
    if joined.chars().count() <= LIMIT {
        joined
    } else {
        let mut shortened: String = joined.chars().take(LIMIT - 1).collect();
        shortened.push('…');
        shortened
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
