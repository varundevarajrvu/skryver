# Third-party models and software

Skryver's own code is [MIT](LICENSE). It relies on the work below, and each part keeps its own licence. The licence texts are in [licenses](licenses).

## Models

`scripts/fetch-runtime.ps1` downloads these. They aren't stored in this repo.

| Model | Made by | Licence |
|---|---|---|
| [Parakeet TDT 0.6B v2](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) | NVIDIA. The sherpa-onnx project [converted it](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8) to int8 ONNX. | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| [Moonshine base, English](https://github.com/moonshine-ai/moonshine) | Useful Sensors. The sherpa-onnx project [converted it](https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8) to int8 ONNX. | [MIT](https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/blob/main/LICENSE), © 2024 Useful Sensors |
| [Qwen2.5-1.5B Instruct, Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF) | Alibaba's Qwen team | [Apache 2.0](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/blob/main/LICENSE) |

## Software

| Project | Used for | Licence |
|---|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Running the speech models | [Apache 2.0](https://github.com/k2-fsa/sherpa-onnx/blob/master/LICENSE) |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Used by sherpa-onnx | [MIT](https://github.com/microsoft/onnxruntime/blob/main/LICENSE), © Microsoft Corporation |
| [sherpa-rs](https://github.com/thewh1teagle/sherpa-rs) | Calling sherpa-onnx from Rust | [MIT](https://github.com/thewh1teagle/sherpa-rs/blob/main/LICENSE), © 2024 thewh1teagle |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | Running the cleanup model. A Windows build is in `tools/llama`. | [MIT](https://github.com/ggml-org/llama.cpp/blob/master/LICENSE), © 2023-2026 The ggml authors |
| [cpp-httplib](https://github.com/yhirose/cpp-httplib), [JSON for Modern C++](https://github.com/nlohmann/json) | Used by llama.cpp | MIT |
| [BoringSSL](https://github.com/google/boringssl) | Used by llama.cpp | Apache 2.0 |
| [LLVM OpenMP](https://github.com/llvm/llvm-project/tree/main/openmp) | Used by llama.cpp | Apache 2.0 with LLVM exceptions |
| Microsoft Visual C++ runtime | Only in the release zip, for the programs built with it | [Microsoft's redistributable terms](https://learn.microsoft.com/cpp/windows/redistributing-visual-cpp-files) |
| [Tauri](https://github.com/tauri-apps/tauri) | The tray app and its window | MIT or Apache 2.0, © 2017 to present, Tauri Apps Contributors |

The other Rust libraries are listed in [Cargo.lock](Cargo.lock). The release zip has their licence texts in `licenses/rust-libraries.txt`.

The release zip uses the official sherpa-onnx build without speech synthesis, which leaves out espeak-ng and its GPL licence.
