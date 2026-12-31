//! Text injection. M1 strategy: clipboard paste with snapshot/restore.
//! Snapshot clipboard text -> set transcript -> synthesize Ctrl+V -> restore.
//! Known limits (documented, by design): elevated targets need skryver elevated
//! too; terminals may prefer Shift+Insert (M4 adds per-target fallbacks).

use anyhow::{Context, Result};

/// How long the text stays on the clipboard after Ctrl+V. The target app reads
/// it in its own time; put the old contents back too early and it pastes those.
pub const CLIPBOARD_HOLD: std::time::Duration = std::time::Duration::from_millis(600);

#[cfg(windows)]
pub fn paste_text(text: &str) -> Result<()> {
    let mut clip = arboard::Clipboard::new().context("open clipboard")?;
    let saved = clip.get_text().ok(); // non-text clipboard contents: not restored in M1

    clip.set_text(text.to_string()).context("set clipboard")?;
    std::thread::sleep(std::time::Duration::from_millis(30));
    send_ctrl_v()?;
    std::thread::sleep(CLIPBOARD_HOLD);

    if let Some(old) = saved {
        let _ = clip.set_text(old);
    }
    Ok(())
}

/// A top-level window, remembered so a take can go back to where it started.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window(isize);

/// What was done with a take.
#[cfg(windows)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed {
    /// Ctrl+V was sent to this program, named like "notepad". Windows doesn't
    /// say whether the program did anything with it.
    Sent(String),
    /// Our own window was in front and there was no other one to go back to,
    /// so the text was left on the clipboard.
    Copied,
}

#[cfg(windows)]
impl Window {
    /// The program that owns the window, in lower case without ".exe".
    pub fn program(self) -> String {
        use winapi::um::handleapi::CloseHandle;
        use winapi::um::processthreadsapi::OpenProcess;
        use winapi::um::winbase::QueryFullProcessImageNameW;
        use winapi::um::winnt::PROCESS_QUERY_LIMITED_INFORMATION;
        use winapi::um::winuser::GetWindowThreadProcessId;
        let mut buf = [0u16; 1024];
        let mut len = 0;
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(self.0 as _, &mut pid);
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !process.is_null() {
                len = buf.len() as u32;
                if QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) == 0 {
                    len = 0;
                }
                CloseHandle(process);
            }
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
        let file = path.rsplit('\\').next().unwrap_or_default();
        match file.trim_end_matches(".exe") {
            "" => "an unknown app".into(),
            name => name.into(),
        }
    }

    /// Whether a take may be sent here when the user is looking at our window
    /// instead. Not the taskbar or desktop, which can't take text, and not a
    /// terminal, which could run it.
    pub fn takes_text(self) -> bool {
        let mut buf = [0u16; 128];
        let len = unsafe {
            winapi::um::winuser::GetClassNameW(self.0 as _, buf.as_mut_ptr(), buf.len() as i32)
        };
        let class = String::from_utf16_lossy(&buf[..len.max(0) as usize]);
        self.program() != "explorer"
            && class != "ConsoleWindowClass"
            && class != "CASCADIA_HOSTING_WINDOW_CLASS"
    }
}

/// The window in front right now, unless it belongs to this process.
#[cfg(windows)]
pub fn other_window_in_front() -> Option<Window> {
    use winapi::um::winuser::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        (pid != 0 && pid != std::process::id()).then_some(Window(hwnd as isize))
    }
}

/// Put `text` on the clipboard and leave it there.
#[cfg(windows)]
pub fn copy_text(text: &str) -> Result<()> {
    arboard::Clipboard::new()
        .context("open clipboard")?
        .set_text(text.to_string())
        .context("set clipboard")
}

/// Paste `text` into the window in front. If that is one of our own windows,
/// where a paste would be lost, go back to `started_in` first, the window the
/// take was dictated in or the last one used. Without one, leave the text on the clipboard.
#[cfg(windows)]
pub fn paste_or_copy(text: &str, started_in: Option<Window>) -> Result<Landed> {
    if other_window_in_front().is_none() && !started_in.is_some_and(bring_to_front) {
        copy_text(text)?;
        return Ok(Landed::Copied);
    }
    let app = other_window_in_front().map(Window::program).unwrap_or_default();
    paste_text(text)?;
    Ok(Landed::Sent(app))
}

/// Windows allows this only while we own the window in front, which is the
/// only time it is needed.
#[cfg(windows)]
fn bring_to_front(window: Window) -> bool {
    use winapi::um::winuser::{IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE};
    unsafe {
        if IsIconic(window.0 as _) != 0 {
            ShowWindow(window.0 as _, SW_RESTORE);
        }
        SetForegroundWindow(window.0 as _);
    }
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        if other_window_in_front() == Some(window) {
            // Let the app put the cursor back in its text box.
            std::thread::sleep(std::time::Duration::from_millis(100));
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn send_ctrl_v() -> Result<()> {
    use winapi::um::winuser::{
        SendInput, INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL,
    };

    unsafe fn key(vk: u16, up: bool) -> INPUT {
        let mut input: INPUT = unsafe { std::mem::zeroed() };
        input.type_ = INPUT_KEYBOARD;
        let ki = unsafe { input.u.ki_mut() };
        *ki = KEYBDINPUT {
            wVk: vk,
            wScan: 0,
            dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
            time: 0,
            dwExtraInfo: 0,
        };
        input
    }

    const VK_V: u16 = 0x56;
    let sent = unsafe {
        let mut seq = [
            key(VK_CONTROL as u16, false),
            key(VK_V, false),
            key(VK_V, true),
            key(VK_CONTROL as u16, true),
        ];
        SendInput(seq.len() as u32, seq.as_mut_ptr(), std::mem::size_of::<INPUT>() as i32)
    };
    anyhow::ensure!(sent == 4, "Windows blocked the paste keystroke");
    Ok(())
}
