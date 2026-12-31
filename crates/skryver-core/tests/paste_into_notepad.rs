//! Pastes into a real Notepad window. Needs a desktop and takes over the
//! keyboard and clipboard, so it only runs when asked for:
//! `cargo test -p skryver-core --test paste_into_notepad -- --ignored --nocapture`
#![cfg(windows)]

use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use winapi::um::winuser::{
    keybd_event, GetForegroundWindow, GetWindowTextW, KEYEVENTF_KEYUP, VK_CONTROL,
};

fn front_window_title() -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn ctrl(letter: u8) {
    unsafe {
        keybd_event(VK_CONTROL as u8, 0, 0, 0);
        keybd_event(letter, 0, 0, 0);
        keybd_event(letter, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
    }
    sleep(Duration::from_millis(500));
}

fn clipboard() -> String {
    arboard::Clipboard::new().unwrap().get_text().unwrap_or_default()
}

#[test]
#[ignore]
fn text_lands_in_notepad_and_the_clipboard_is_put_back() {
    let mut notepad = Command::new("notepad.exe").spawn().unwrap();
    let mut title = String::new();
    for _ in 0..40 {
        sleep(Duration::from_millis(500));
        title = front_window_title();
        if title.contains("Notepad") {
            break;
        }
    }
    println!("front window: {title:?}");
    assert!(title.contains("Notepad"), "Notepad never came to the front");
    sleep(Duration::from_secs(2));

    arboard::Clipboard::new().unwrap().set_text("what was copied before").unwrap();
    skryver_core::inject::paste_text("testing one two three").unwrap();
    sleep(Duration::from_secs(2));
    let restored = clipboard();

    ctrl(b'A');
    ctrl(b'C');
    let typed = clipboard();
    let _ = notepad.kill();
    println!("notepad holds {typed:?}, clipboard was put back to {restored:?}");
    assert_eq!(typed.trim(), "testing one two three");
    assert_eq!(restored, "what was copied before");
}
