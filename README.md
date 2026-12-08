# CueSheet Companion 1.5.0

Native Rust desktop application (egui/eframe), no Python or browser needed. Open this app and scan its QR code from CueSheet 1.5.0 → Companion → Pair laptop. Alternatively copy the CS1 pairing code and enter it on the iPad. Both devices must be on the same trusted private Wi-Fi. The code contains the private IPv4 address, port and random 128-bit pairing key; it is not encryption. Do not share it or expose port 8765 publicly. Older iPad versions can still use the address and key from the previous setup.

Build with cargo run --release (Linux needs OpenGL/X11/Wayland development libraries; see CI). Native binaries are built by GitHub Actions for Windows, Linux and Intel/Apple Silicon macOS. Unsigned macOS binaries may require approval. Existing Python companion library at ~/.cuesheet/library.json is reused; stop the Python server before starting Rust. Keep a backup.

Create or edit shows, positions, acts/scenes, notes; publish a revision. Imported iPad shows appear automatically in the library. Inherited actions use preceding cues; trigger and notes start empty. Publish conflicts do not overwrite newer versions. Reload or duplicate to resolve. Auto-refresh on iPad only while the library is open. No internet sync, no live GO control. HTTP is unencrypted for iOS 9 compatibility; trusted network only.

Tests: cargo test. Physical testing pending.
