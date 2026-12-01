//! Everything else that talks to Windows: the hidden window that owns the
//! tray icon and the global hotkey, showing and hiding the main window, the
//! clipboard (kept out of clipboard history and cleared after a while), and
//! Windows Hello.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFY_ICON_MESSAGE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::keys::Hotkey;

pub const WINDOW_TITLE: &str = "Authenticator - 2FA Codes for PC";

/// What the hidden window tells the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Hotkey,
    TrayShow,
    TrayLock,
    TrayQuit,
}

enum Cmd {
    Hotkey(Option<Hotkey>),
    Tray(bool),
}

const WM_CMD: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const MENU_SHOW: usize = 1;
const MENU_LOCK: usize = 2;
const MENU_QUIT: usize = 3;
const HOTKEY_ID: i32 = 1;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static QUEUE: Mutex<Vec<Cmd>> = Mutex::new(Vec::new());
static HOTKEY_FAILED: Mutex<bool> = Mutex::new(false);
static HANDLER: OnceLock<Box<dyn Fn(Event) + Send + Sync>> = OnceLock::new();

#[derive(Default)]
struct HostState {
    hotkey: bool,
    tray: bool,
    taskbar_created: u32,
}

thread_local! {
    static STATE: std::cell::RefCell<HostState> = std::cell::RefCell::new(HostState::default());
}

fn emit(ev: Event) {
    if let Some(h) = HANDLER.get() {
        h(ev);
    }
}

/// Starts the hidden window thread. `handler` runs on that thread.
pub fn start(handler: impl Fn(Event) + Send + Sync + 'static) {
    let _ = HANDLER.set(Box::new(handler));
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe { host_thread(ready_tx) });
    let _ = ready_rx.recv_timeout(std::time::Duration::from_secs(5));
}

unsafe fn host_thread(ready: std::sync::mpsc::Sender<()>) {
    unsafe {
        let hinstance = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
        let class = w!("DeskAuthenticatorHost");
        let wc = WNDCLASSW { lpfnWndProc: Some(host_proc), hInstance: hinstance, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Authenticator host"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance),
            None,
        ) else {
            let _ = ready.send(());
            return;
        };
        WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);
        STATE.with(|s| s.borrow_mut().taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated")));
        let _ = ready.send(());
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn host_hwnd() -> Option<HWND> {
    match WINDOW.load(Ordering::SeqCst) {
        0 => None,
        v => Some(HWND(v as *mut _)),
    }
}

fn post(cmd: Cmd) {
    QUEUE.lock().unwrap().push(cmd);
    if let Some(hwnd) = host_hwnd() {
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CMD, WPARAM(0), LPARAM(0));
        }
    }
}

/// Registers (or with `None` removes) the global hotkey. Whether Windows
/// refused it (another app owns the combination) shows in `hotkey_failed`.
pub fn set_hotkey(hotkey: Option<Hotkey>) {
    post(Cmd::Hotkey(hotkey));
}

pub fn hotkey_failed() -> bool {
    *HOTKEY_FAILED.lock().unwrap()
}

/// Shows or removes the tray icon.
pub fn set_tray(visible: bool) {
    post(Cmd::Tray(visible));
}

/// The tray icon, 32x32 BGRA: a white shield on the accent colour, drawn
/// here so it needs no resource file.
pub fn tray_pixels() -> Vec<u8> {
    let (r, g, b) = (0x7E, 0x22, 0xCE);
    let mut px = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = (y * 32 + x) * 4;
            // Rounded square tile.
            let (dx, dy) = ((fx - 16.0).abs() - 10.0, (fy - 16.0).abs() - 10.0);
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            if outside > 6.0 {
                continue;
            }
            px[i..i + 4].copy_from_slice(&[b, g, r, 255]);
            // Shield: flat top, sides narrowing to a point at the bottom.
            let half = if fy < 17.0 { 8.0 } else { 8.0 * (1.0 - (fy - 17.0) / 10.0) };
            if (7.0..27.0).contains(&fy) && (fx - 16.0).abs() <= half {
                px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    px
}

unsafe fn tray(hwnd: HWND, op: NOTIFY_ICON_MESSAGE) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        ..Default::default()
    };
    let xor = tray_pixels();
    let and = vec![0u8; 32 * 4];
    if let Ok(icon) = unsafe { CreateIcon(None, 32, 32, 1, 32, and.as_ptr(), xor.as_ptr()) } {
        nid.hIcon = icon;
    }
    for (i, c) in "Authenticator".encode_utf16().enumerate() {
        nid.szTip[i] = c;
    }
    unsafe {
        let _ = Shell_NotifyIconW(op, &nid);
        if !nid.hIcon.is_invalid() {
            let _ = DestroyIcon(nid.hIcon);
        }
    }
}

unsafe fn apply_hotkey(hwnd: HWND, hotkey: Option<Hotkey>) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.hotkey {
            unsafe {
                let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
            }
            s.hotkey = false;
        }
        let mut failed = false;
        if let Some(hk) = hotkey {
            let ok = unsafe { RegisterHotKey(Some(hwnd), HOTKEY_ID, HOT_KEY_MODIFIERS(hk.mods) | MOD_NOREPEAT, hk.vk) }.is_ok();
            s.hotkey = ok;
            failed = !ok;
        }
        *HOTKEY_FAILED.lock().unwrap() = failed;
    });
}

unsafe fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let t = crate::i18n::t();
        let _ = AppendMenuW(menu, MF_STRING, MENU_SHOW, &windows::core::HSTRING::from(t.tray_show));
        let _ = AppendMenuW(menu, MF_STRING, MENU_LOCK, &windows::core::HSTRING::from(t.tray_lock));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, &windows::core::HSTRING::from(t.tray_quit));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match picked.0 as usize {
            MENU_SHOW => emit(Event::TrayShow),
            MENU_LOCK => emit(Event::TrayLock),
            MENU_QUIT => {
                tray(hwnd, NIM_DELETE);
                emit(Event::TrayQuit);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CMD => {
                let cmds: Vec<Cmd> = std::mem::take(&mut *QUEUE.lock().unwrap());
                for cmd in cmds {
                    match cmd {
                        Cmd::Hotkey(hk) => apply_hotkey(hwnd, hk),
                        Cmd::Tray(on) => {
                            let was = STATE.with(|s| std::mem::replace(&mut s.borrow_mut().tray, on));
                            if on && !was {
                                tray(hwnd, NIM_ADD);
                            } else if !on && was {
                                tray(hwnd, NIM_DELETE);
                            }
                        }
                    }
                }
                LRESULT(0)
            }
            WM_HOTKEY => {
                emit(Event::Hotkey);
                LRESULT(0)
            }
            WM_TRAY => {
                match (lparam.0 & 0xFFFF) as u32 {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => emit(Event::TrayShow),
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                tray(hwnd, NIM_DELETE);
                LRESULT(0)
            }
            _ => {
                let created = STATE.with(|s| s.borrow().taskbar_created);
                if created != 0 && msg == created && STATE.with(|s| s.borrow().tray) {
                    tray(hwnd, NIM_ADD);
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
    }
}

// ------------------------------------------------------- main window

pub fn main_window() -> Option<HWND> {
    let title: Vec<u16> = WINDOW_TITLE.encode_utf16().chain([0]).collect();
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok() }
}

/// Hides the main window (close to tray). Hidden, it gets no frames until
/// shown again, which is why showing goes through Windows directly.
pub fn hide_main_window() {
    if let Some(hwnd) = main_window() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn show_main_window() {
    if let Some(hwnd) = main_window() {
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn main_window_visible() -> bool {
    main_window().is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() })
}

/// True if another copy of the app is already running in this session;
/// that copy's window is then brought to the front. Keeps one tray icon,
/// one hotkey and one writer of the accounts file.
pub fn already_running() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        // Leaked on purpose: held until the process ends.
        let Ok(_mutex) = CreateMutexW(None, true, w!("Local\\HighboughDeskAuthenticator")) else { return false };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            show_main_window();
            return true;
        }
    }
    false
}

// --------------------------------------------------------- clipboard

/// Puts `text` on the clipboard, marked so Windows keeps it out of
/// clipboard history and cloud clipboard. Returns the clipboard sequence
/// number after the copy, for `clear_clipboard_if_unchanged`.
pub fn copy_text(text: &str) -> Option<u32> {
    let owner = host_hwnd();
    unsafe {
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(owner).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        if !opened {
            return None;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let ok = set_data(13 /* CF_UNICODETEXT */, bytes_of(&wide));
        // Keep the code out of Win+V history and the cloud clipboard.
        let zero = 0u32.to_le_bytes();
        for (name, data) in [
            (w!("ExcludeClipboardContentFromMonitorProcessing"), &zero[..]),
            (w!("CanIncludeInClipboardHistory"), &zero[..]),
            (w!("CanUploadToCloudClipboard"), &zero[..]),
        ] {
            let format = RegisterClipboardFormatW(name);
            if format != 0 {
                set_data(format, data);
            }
        }
        let _ = CloseClipboard();
        ok.then(|| GetClipboardSequenceNumber())
    }
}

fn bytes_of(wide: &[u16]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(wide.as_ptr().cast(), wide.len() * 2) }
}

unsafe fn set_data(format: u32, data: &[u8]) -> bool {
    unsafe {
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)) else { return false };
        let ptr = GlobalLock(mem) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(mem);
        if SetClipboardData(format, Some(HANDLE(mem.0))).is_ok() {
            true
        } else {
            let _ = GlobalFree(Some(HGLOBAL(mem.0)));
            false
        }
    }
}

/// Empties the clipboard if nothing has been copied since `sequence`.
pub fn clear_clipboard_if_unchanged(sequence: u32) -> bool {
    unsafe {
        if GetClipboardSequenceNumber() != sequence {
            return false;
        }
        if OpenClipboard(host_hwnd()).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let _ = CloseClipboard();
        true
    }
}

/// Clears the clipboard `after` from now on a background thread, unless the
/// user has copied something else meanwhile.
pub fn clear_clipboard_later(sequence: u32, after: std::time::Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(after);
        clear_clipboard_if_unchanged(sequence);
    });
}

// ------------------------------------------------------ Windows Hello

pub mod hello {
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
    use windows::core::HSTRING;
    use windows_future::IAsyncOperation;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Outcome {
        Verified,
        Canceled,
        /// Hello is not set up or not usable now; use the PIN.
        Unavailable,
        Failed,
    }

    /// Whether Windows Hello can be used. Blocks; call off the UI thread.
    pub fn available() -> bool {
        UserConsentVerifier::CheckAvailabilityAsync()
            .and_then(|op| op.join())
            .is_ok_and(|a| a == UserConsentVerifierAvailability::Available)
    }

    /// Shows the Windows Hello prompt over `hwnd`. Blocks until the user
    /// answers; call off the UI thread.
    pub fn verify(hwnd: Option<windows::Win32::Foundation::HWND>, message: &str) -> Outcome {
        let message = HSTRING::from(message);
        let op: windows::core::Result<IAsyncOperation<UserConsentVerificationResult>> = match hwnd {
            Some(hwnd) => windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
                .and_then(|interop| unsafe { interop.RequestVerificationForWindowAsync(hwnd, &message) }),
            None => UserConsentVerifier::RequestVerificationAsync(&message),
        };
        match op.and_then(|op| op.join()) {
            Ok(r) if r == UserConsentVerificationResult::Verified => Outcome::Verified,
            Ok(r) if r == UserConsentVerificationResult::Canceled => Outcome::Canceled,
            Ok(r) if r == UserConsentVerificationResult::RetriesExhausted => Outcome::Failed,
            Ok(_) => Outcome::Unavailable,
            Err(_) => Outcome::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks Windows whether Hello is usable; either answer is fine, it
    /// must just come back. (The prompt itself needs a person.)
    #[test]
    fn hello_availability_answers() {
        let available = hello::available();
        eprintln!("Windows Hello available here: {available}");
    }

    /// A copied code is on the clipboard, then cleared when nothing else
    /// was copied since.
    #[test]
    #[ignore = "replaces what is on the clipboard; run with --ignored"]
    fn clipboard_copy_and_clear() {
        start(|_| {});
        let Some(sequence) = copy_text("123456") else { return };
        assert!(clear_clipboard_if_unchanged(sequence));
        // Something copied later is left alone.
        let Some(old) = copy_text("654321") else { return };
        let _ = copy_text("something else");
        assert!(!clear_clipboard_if_unchanged(old));
    }

    #[test]
    fn tray_icon_is_a_white_shield_on_the_accent() {
        let px = tray_pixels();
        assert_eq!(px.len(), 32 * 32 * 4);
        assert_eq!(px[3], 0, "corners stay transparent");
        let at = |x: usize, y: usize| &px[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
        assert_eq!(at(16, 12), &[255, 255, 255, 255]);
        assert_eq!(at(16, 4), &[0xCE, 0x22, 0x7E, 255]);
    }
}
