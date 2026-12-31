//! Text injection. M1 strategy: clipboard paste with snapshot/restore.
//! Snapshot clipboard text -> set transcript -> synthesize Ctrl+V -> restore.
//! Known limits (documented, by design): elevated targets need skryver elevated
//! too; terminals may prefer Shift+Insert (M4 adds per-target fallbacks).

use anyhow::{Context, Result};

#[cfg(windows)]
pub fn paste_text(text: &str) -> Result<()> {
    let mut clip = arboard::Clipboard::new().context("open clipboard")?;
    let saved = clip.get_text().ok(); // non-text clipboard contents: not restored in M1

    clip.set_text(text.to_string()).context("set clipboard")?;
    std::thread::sleep(std::time::Duration::from_millis(30));
    send_ctrl_v();
    // Give the target app time to read the clipboard before restoring.
    std::thread::sleep(std::time::Duration::from_millis(150));

    if let Some(old) = saved {
        let _ = clip.set_text(old);
    }
    Ok(())
}

/// A top-level window, remembered so a take can go back to where it started.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window(isize);

/// Where a take ended up.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landed {
    /// Pasted into the window in front.
    Pasted,
    /// Our own window was in front and there was no other one to go back to,
    /// so the text was left on the clipboard.
    Copied,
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

/// Paste `text` into the window in front. If that is one of our own windows,
/// where a paste would be lost, go back to `started_in` first, the window the
/// take was dictated in. Without one, leave the text on the clipboard.
#[cfg(windows)]
pub fn paste_or_copy(text: &str, started_in: Option<Window>) -> Result<Landed> {
    if other_window_in_front().is_none() && !started_in.is_some_and(bring_to_front) {
        arboard::Clipboard::new()
            .context("open clipboard")?
            .set_text(text.to_string())
            .context("set clipboard")?;
        return Ok(Landed::Copied);
    }
    paste_text(text)?;
    Ok(Landed::Pasted)
}

/// Windows allows this only while we own the window in front, which is the
/// only time it is needed.
#[cfg(windows)]
fn bring_to_front(window: Window) -> bool {
    unsafe { winapi::um::winuser::SetForegroundWindow(window.0 as _) };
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
fn send_ctrl_v() {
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
    unsafe {
        let mut seq = [
            key(VK_CONTROL as u16, false),
            key(VK_V, false),
            key(VK_V, true),
            key(VK_CONTROL as u16, true),
        ];
        SendInput(seq.len() as u32, seq.as_mut_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}
