# Downloads

Builds handed out for testing and experimenting. None of these is an official Soar release.
Each archive unpacks to one folder (SoarLite or SoarRust) with its own README.txt.

| Version | Build | Linux x86-64 | Windows x86-64 | Notes |
|---|---|---|---|---|
| 0.0.7 | Soar-Rust | [tar.gz](soar-rust-0.0.7-linux-x86_64.tar.gz) | [zip](soar-rust-0.0.7-windows-x86_64.zip) | Peter Lindes's report on 0.0.5 (debugger hang and pauses): (cmd ...) as a value runs at the firing, no XML-invalid characters in SML messages, much faster print of linked identifiers. New `snapshot` command, so the Soar Debugger (0.2.0) can step back over SML and its Start Soar-Rust button can use this build. [soar-rust-0.0.7-README.txt](soar-rust-0.0.7-README.txt). |
| 0.0.6 | Soar-Rust | [tar.gz](soar-rust-0.0.6-linux-x86_64.tar.gz) | [zip](soar-rust-0.0.6-windows-x86_64.zip) | Fixes the second round of CIC reports (on 0.0.5): smem --add in later sourced files, output-link child order, one random generator per process, output log, output enabled off, in-process Python RunAllAgents running every agent, interrupt text, smaller 9.6.6 text matches. [soar-rust-0.0.6-README.txt](soar-rust-0.0.6-README.txt). |
| 0.0.5 | Soar-Rust | [tar.gz](soar-rust-0.0.5-linux-x86_64.tar.gz) | [zip](soar-rust-0.0.5-windows-x86_64.zip) | Fixes the bugs CIC found running THOR-Soar and DroneSoar on 0.0.4 (input updates, smem after a second source, source options, comments with braces, failed-source result, client output elements echoed, a plain run in soar-sml running one agent). [soar-rust-0.0.5-README.txt](soar-rust-0.0.5-README.txt). |
| 0.0.4 | Soar-Rust | [tar.gz](soar-rust-0.0.4-linux-x86_64.tar.gz) | [zip](soar-rust-0.0.4-windows-x86_64.zip) | Preview shared with CIC. README with how it connects to other programs and its differences from 9.6.6: [soar-rust-0.0.4-README.txt](soar-rust-0.0.4-README.txt). Debugger chart jars (jfree/) included. |
| 0.0.3 | Soar-Rust | [tar.gz](soar-rust-0.0.3-linux-x86_64.tar.gz) | [zip](soar-rust-0.0.3-windows-x86_64.zip) | Windows zip gains the Python module. |
| 0.0.3 | Soar-Lite | [tar.gz](soar-lite-0.0.3-linux-x86_64.tar.gz) | [zip](soar-lite-0.0.3-windows-x86_64.zip) | Last Soar-Lite build (Soar-Lite stays a compile-time option). |
| 0.0.2 | Soar-Rust | [tar.gz](soar-rust-0.0.2-linux-x86_64.tar.gz) | [zip](soar-rust-0.0.2-windows-x86_64.zip) | |
| 0.0.2 | Soar-Lite | [tar.gz](soar-lite-0.0.2-linux-x86_64.tar.gz) | [zip](soar-lite-0.0.2-windows-x86_64.zip) | |
| 0.0.1 | Soar-Lite | [tar.gz](soar-lite-0.0.1-linux-x86_64.tar.gz) | [zip](soar-lite-0.0.1-windows-x86_64.zip) | First debugger build. |

All builds use profile-guided optimization. They are made with `tools/release/build-linux.sh`
and `tools/release/build-win.sh` (`PRODUCT=rust` for Soar-Rust).
