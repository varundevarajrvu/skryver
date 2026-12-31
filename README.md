<h1 align="center">Skryver</h1>

<p align="center"><b>Dictation that never leaves the room.</b></p>

<p align="center">
Hold a key, speak, and your words land in whatever Windows app you're using.<br>
Speech recognition and grammar cleanup both run on your own CPU.
</p>

<p align="center">
<a href="#build-it-yourself"><b>Build it yourself</b></a>
&nbsp;·&nbsp; <a href="#what-it-does">What it does</a>
&nbsp;·&nbsp; <a href="#how-fast-it-is">How fast it is</a>
&nbsp;·&nbsp; <a href="#known-limits">Known limits</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/window-dark.png">
  <img src="docs/images/window-light.png" alt="Skryver's window: a dictation switch, a choice of two speech engines, the hotkey row with F9 selected, and the AI cleanup setting">
</picture>

<p align="center"><sub>Interface preview</sub></p>

## Build it yourself

There is no ready-made download yet. You need:

- Windows 10 or 11 (64-bit) and a microphone
- [Git](https://git-scm.com) and [Rust](https://rustup.rs). Install Rust with rustup, because the build needs the older version named in `rust-toolchain.toml` and rustup fetches it for you.
- The Visual Studio C++ Build Tools, and [LLVM](https://github.com/llvm/llvm-project/releases) for its `libclang`
- About 2.1 GB of disk for the AI models, plus room for the build

In PowerShell:

```powershell
git clone https://github.com/varundevarajrvu/skryver
cd skryver
powershell -ExecutionPolicy Bypass -File scripts\fetch-runtime.ps1
cargo build --release -p skryver-app
.\target\release\skryver.exe
```

The third line downloads the models and checks them. Run the app from the `skryver` folder, because it looks for the models from there.

Then:

1. Wait for the status in the window to say `READY`. The models take a while to load.
2. Click into any text box.
3. Hold `F9`, speak, and let go.

If the text doesn't show up, open Skryver's window and choose **Copy** beside the take.

`scripts\package.ps1` turns that build into a zip that runs without the repo.

## What it does

- **Works where you type.** Browser, email, chat or editor. There is no window to switch to.
- **Fixes what you meant to say.** Optional cleanup handles grammar, filler words and mid-sentence corrections.
- **Keeps your words if cleanup fails.** If the model fails, times out or seems to answer you like a chatbot, Skryver pastes what you said instead.
- **Learns your words.** Add names and jargon it keeps mishearing to a personal dictionary.
- **Stays on your PC.** No account and no telemetry. The only address in Skryver's code is `127.0.0.1`, your own machine.

## How fast it is

Time from letting go of the key until the text is pasted:

| Mode | July 2026 |
|---|---|
| Raw dictation (cleanup off) | about 350 to 700 ms |
| With AI cleanup | 2 to 10 seconds |

These are ranges noted in live use on an Intel i5-1334U laptop with 16 GB of memory and no GPU, using the Parakeet engine and the High Performance power plan. After each launch the cleanup model warms up, which took about a minute on that laptop. Until then, Skryver pastes your words without cleanup and says so. The details are in [bench/results.md](bench/results.md).

The app shows the time for every take, so you can check it on your own PC.

**What it took to get there**

- **Whisper was ruled out.** It always processes a 30-second window, so a 5-second sentence took 2.3 to 5.1 seconds on this CPU.
- **Fewer threads were faster.** Moonshine took 568 ms on 4 threads and 1,027 ms on 8.
- **The laptop was holding itself back.** Recognition ran 10 to 50 times slower until the power plan was changed and a busy background app was closed.

## How it works

```mermaid
flowchart LR
  A[Hold F9] --> B[Microphone]
  B --> C[Speech to text<br/>Parakeet or Moonshine]
  C --> D[Your dictionary]
  D --> E{AI cleanup on?}
  E -- yes --> F[Qwen2.5-1.5B<br/>on llama.cpp]
  E -- no --> G[List formatting rules]
  F --> H[Paste into your app]
  G --> H
```

| Folder | What's in it |
|---|---|
| [`crates/skryver-core`](crates/skryver-core) | Audio, speech recognition, hotkey, cleanup, dictionary, pasting |
| [`crates/skryver-app`](crates/skryver-app) | The Tauri tray app and its window |
| [`crates/skryver-cli`](crates/skryver-cli) | The same engine from the command line |
| [`bench`](bench) | The benchmark and its results |
| [`notes`](notes) | Research and planning notes from the build |

## Known limits

- English only, Windows only.
- The cleanup model is small (1.5 billion parameters) and sometimes changes more than it should. Turn it off for exact words.
- It can't paste into an app that runs as administrator unless Skryver does too.
- It pastes through the clipboard. Copied text is put back afterwards, but a copied image isn't.
- The app you're in also receives the hotkey, so pick one it doesn't use.

## Licence

Skryver is [MIT](LICENSE), © 2026 Varun Devaraj. The models and libraries it uses have their own licences, listed in [THIRD_PARTY.md](THIRD_PARTY.md).
