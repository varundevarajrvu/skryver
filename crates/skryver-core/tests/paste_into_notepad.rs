//! Pastes into a real Notepad window. Needs a desktop and takes over the
//! keyboard and clipboard, so it only runs when asked for:
//! `cargo test -p skryver-core --test paste_into_notepad -- --ignored --nocapture`
#![cfg(windows)]

use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use skryver_core::inject::{other_window_in_front, paste_or_copy, paste_text, Landed};
use winapi::um::winuser::{
    keybd_event, CreateWindowExW, DestroyWindow, GetForegroundWindow, GetWindowTextW,
    SetForegroundWindow, KEYEVENTF_KEYUP, VK_CONTROL, VK_MENU, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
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

fn set_clipboard(text: &str) {
    arboard::Clipboard::new().unwrap().set_text(text).unwrap();
}

/// Select and copy everything in the window in front.
fn contents() -> String {
    ctrl(b'A');
    ctrl(b'C');
    clipboard()
}

/// One test, in order, because every step shares the keyboard and clipboard.
#[test]
#[ignore]
fn text_lands_in_notepad() {
    let mut notepad = Command::new("notepad.exe").spawn().unwrap();
    let mut title = String::new();
    for _ in 0..40 {
        sleep(Duration::from_millis(500));
        title = front_window_title();
        if title.contains("Notepad") {
            break;
        }
    }
    assert!(title.contains("Notepad"), "Notepad never came to the front: {title:?}");
    sleep(Duration::from_secs(2));
    let started_in = other_window_in_front();
    let window = started_in.unwrap();
    assert_eq!(window.program(), "notepad");
    assert!(window.takes_text());

    // Notepad in front: pasted, and the clipboard is put back.
    set_clipboard("copied before");
    paste_text("testing one two three").unwrap();
    sleep(Duration::from_secs(1));
    assert_eq!(clipboard(), "copied before");
    assert_eq!(contents().trim(), "testing one two three");

    // Our own window in front, as when someone watches Skryver while it works.
    // The Alt tap is what lets a background test process take the front.
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let own = unsafe {
        let own = CreateWindowExW(
            0, class.as_ptr(), class.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            50, 50, 400, 300,
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(),
        );
        keybd_event(VK_MENU as u8, 0, 0, 0);
        SetForegroundWindow(own);
        keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
        own
    };
    sleep(Duration::from_millis(500));
    assert_eq!(unsafe { GetForegroundWindow() }, own, "our window never came to the front");

    // The take started in our window too: the text waits on the clipboard.
    assert_eq!(paste_or_copy("nowhere to go", None).unwrap(), Landed::Copied);
    assert_eq!(clipboard(), "nowhere to go");

    // The take started in Notepad: go back there and paste.
    assert_eq!(paste_or_copy("back in notepad", started_in).unwrap(), Landed::Pasted("notepad".into()));
    sleep(Duration::from_secs(1));
    assert_eq!(other_window_in_front(), started_in);
    let end = contents();
    println!("notepad ends up with {end:?}");
    assert!(end.contains("back in notepad"));

    unsafe { DestroyWindow(own) };
    let _ = notepad.kill();
}
