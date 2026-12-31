//! The dictation pipeline thread: hotkey → capture → ASR → route → paste.
//! Mirrors skryver-cli but settings-aware and reloadable: hotkey/dict changes
//! apply instantly; engine/LLM-mode changes arrive as a reload signal.

use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use chrono::Timelike;
use tauri::{AppHandle, Emitter};
use skryver_core::{asr, audio, hotkey, inject, llm, postproc};

use crate::{HistoryEntry, Shared};

const HISTORY_CAP: usize = 100;

pub fn run(app: AppHandle, shared: Arc<Shared>, ctl_rx: mpsc::Receiver<()>) {
    loop {
        if let Err(e) = run_once(&app, &shared, &ctl_rx) {
            set_status(&app, &shared, &format!("error: {e:#}"));
            // Wait for a settings change (reload signal) before retrying.
            if ctl_rx.recv().is_err() {
                return;
            }
        }
    }
}

/// One pipeline "generation": loads engine per current settings, serves takes
/// until a reload signal arrives, then returns Ok to be restarted.
fn run_once(app: &AppHandle, shared: &Arc<Shared>, ctl_rx: &mpsc::Receiver<()>) -> anyhow::Result<()> {
    let (engine_kind, llm_mode) = {
        let s = shared.settings.read().unwrap();
        (s.engine.parse::<asr::EngineKind>()?, s.llm_mode.clone())
    };

    set_status(app, shared, "loading model…");
    let root = asr::default_models_root()?;
    let mut engine = asr::Engine::load(engine_kind, &root, 4)?;

    let formatter = if llm_mode != "off" {
        set_status(app, shared, "starting AI cleanup…");
        let server = llm::find_server_exe(&root);
        let gguf = root.join("qwen2.5-1.5b-instruct-q4_k_m.gguf");
        match server {
            Some(server) if gguf.exists() => Some(llm::Formatter::spawn(&server, &gguf, 8)?),
            _ => {
                set_status(app, shared, "AI cleanup unavailable (model/runtime missing)");
                None
            }
        }
    } else {
        None
    };

    eprintln!(
        "[pipe] engine={:?} llm_mode={} formatter={}",
        engine_kind,
        llm_mode,
        formatter.is_some()
    );

    let rec = audio::Recorder::open()?;
    let mut warmup = formatter.as_ref().map(llm::Formatter::warmup);
    set_status(app, shared, ready_status(&llm_mode, warmup));
    let mut last_app: Option<inject::Window> = None;

    loop {
        // Reload requested?
        if ctl_rx.try_recv().is_ok() {
            return Ok(());
        }
        let now = formatter.as_ref().map(llm::Formatter::warmup);
        if now != warmup {
            warmup = now;
            set_status(app, shared, ready_status(&llm_mode, warmup));
        }
        let vk = shared.settings.read().unwrap().hotkey_vk;
        let key = hotkey::HoldKey::new(vk);
        if !shared.enabled.load(Ordering::Relaxed) || !key.is_down() {
            // Remember the app the user was last in, so a take dictated while
            // looking at our own window still has somewhere to go.
            if let Some(w) = inject::other_window_in_front() {
                if last_app != Some(w) && w.takes_text() {
                    last_app = Some(w);
                }
            }
            std::thread::sleep(Duration::from_millis(8));
            continue;
        }

        let started_in = inject::other_window_in_front().or(last_app);
        rec.start();
        set_status(app, shared, "recording…");
        key.wait_up();
        let t_release = Instant::now();
        let samples = rec.stop();
        if (samples.len() as f32 / asr::SAMPLE_RATE as f32) < 0.3 {
            set_status(app, shared, "ready · hold the key while you speak");
            continue;
        }

        set_status(app, shared, "transcribing…");
        let (dict_rules, llm_mode) = {
            let s = shared.settings.read().unwrap();
            (s.dict.clone(), s.llm_mode.clone())
        };
        let dict = postproc::Dictionary::from_rules(dict_rules);
        let text = dict.apply(&engine.transcribe(&samples));
        eprintln!("[take] asr: {:?} (len={})", text, text.len());
        if text.is_empty() {
            set_status(app, shared, "ready · no speech heard");
            continue;
        }

        let nr = postproc::needs_rephrase(&text);
        let wants_ai = llm_mode == "always" || (llm_mode == "auto" && nr);
        // Checked again here: the warm-up may have ended while the key was held.
        let warmup_now = formatter.as_ref().map(llm::Formatter::warmup);
        eprintln!("[take] llm_mode={llm_mode} needs_rephrase={nr} warmup={warmup_now:?}");
        let (text, path, note) = match (&formatter, cleanup_skipped(wants_ai, warmup_now)) {
            (Some(formatter), None) if wants_ai => {
                set_status(app, shared, "polishing…");
                let post = formatter.format(&text);
                eprintln!("[take] llm in={:?} out={:?}", text, post);
                (post, "ai", "")
            }
            (_, skipped) => (postproc::bulletize(&text), "fast", skipped.unwrap_or_default()),
        };
        eprintln!("[take] FINAL path={} text={:?}", path, text);

        let landed = inject::paste_or_copy(&text, started_in);
        eprintln!("[take] started_in={started_in:?} landed={landed:?}");
        let mut ms = t_release.elapsed();
        match landed {
            Ok(inject::Landed::Sent(target)) => {
                ms = ms.saturating_sub(inject::CLIPBOARD_HOLD);
                set_status(app, shared, &format!("ready · sent to {target}{note}"));
            }
            Ok(inject::Landed::Copied) => {
                set_status(app, shared, "ready · copied, press ctrl+v in your app")
            }
            Err(e) => set_status(app, shared, &format!("paste failed: {e}")),
        }

        let entry = HistoryEntry {
            time: clock_hms(),
            path: path.into(),
            text,
            ms: ms.as_millis() as u64,
        };
        {
            let mut h = shared.history.lock().unwrap();
            h.push_front(entry.clone());
            h.truncate(HISTORY_CAP);
        }
        let _ = app.emit("take", &entry);
    }
}

/// The status between takes. Cleanup can still be warming up, or missing, while
/// dictation itself already works.
fn ready_status(llm_mode: &str, warmup: Option<llm::Warmup>) -> &'static str {
    match warmup {
        _ if llm_mode == "off" => "ready",
        Some(llm::Warmup::Done) => "ready",
        Some(llm::Warmup::Running) => "ready · AI cleanup is warming up",
        Some(llm::Warmup::Failed) | None => "ready · AI cleanup unavailable",
    }
}

/// Why a take that should be cleaned up can't be, to add to the status. Until
/// the warm-up ends, cleanup would hold the text back for most of a minute.
fn cleanup_skipped(wants_ai: bool, warmup: Option<llm::Warmup>) -> Option<&'static str> {
    match warmup {
        _ if !wants_ai => None,
        Some(llm::Warmup::Done) => None,
        Some(llm::Warmup::Running) => Some(" · not cleaned, AI is warming up"),
        Some(llm::Warmup::Failed) | None => Some(" · not cleaned, AI cleanup unavailable"),
    }
}

fn set_status(app: &AppHandle, shared: &Arc<Shared>, status: &str) {
    *shared.status.lock().unwrap() = status.to_string();
    let _ = app.emit("status", status);
}

/// Wall-clock time in the user's own time zone, for the history list.
fn clock_hms() -> String {
    hms(&chrono::Local::now())
}

fn hms<Tz: chrono::TimeZone>(t: &chrono::DateTime<Tz>) -> String {
    let t = t.naive_local();
    format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone, Utc};
    use llm::Warmup::{Done, Failed, Running};

    #[test]
    fn takes_skip_cleanup_until_it_is_warm() {
        assert!(cleanup_skipped(true, Some(Running)).unwrap().contains("warming up"));
        assert!(cleanup_skipped(true, Some(Failed)).unwrap().contains("unavailable"));
        assert!(cleanup_skipped(true, None).unwrap().contains("unavailable"));
        assert_eq!(cleanup_skipped(true, Some(Done)), None);
        // Nothing to explain when the take needed no cleanup.
        assert_eq!(cleanup_skipped(false, Some(Running)), None);
        assert_eq!(cleanup_skipped(false, None), None);
    }

    #[test]
    fn ready_status_says_when_cleanup_is_not_there_yet() {
        assert_eq!(ready_status("always", Some(Running)), "ready · AI cleanup is warming up");
        assert_eq!(ready_status("auto", Some(Done)), "ready");
        assert_eq!(ready_status("always", None), "ready · AI cleanup unavailable");
        assert_eq!(ready_status("off", None), "ready");
    }

    #[test]
    fn history_time_is_local_not_utc() {
        let ist = FixedOffset::east_opt(5 * 3600 + 30 * 60).unwrap();
        let t = Utc.with_ymd_and_hms(2026, 7, 4, 20, 15, 9).unwrap();
        assert_eq!(hms(&t.with_timezone(&ist)), "01:45:09");
    }
}
