# CueSheet Companion 1.19.0

Optional default choice per crew variable. New cues snapshot each position's configured defaults; existing cues and explicit unassignment remain unchanged. Changing or removing definitions clears invalid defaults. Protocol 5 requires matching iPad version. Includes default snapshot and validation tests.

# CueSheet Companion 1.18.0

Crew positions, optional named people, per-position configurable choice variables and explicit per-cue assignment. Show mode filters to the selected position for configured crew sheets; preserves act boundaries. Follow spot defaults include edge and shot size. Role selection is a display filter, not access control. Protocol 4 requires matching iPad app. Tests cover role navigation, serialization and independent crew/scene merge. Physical UI and LAN testing pending.

# CueSheet Companion 1.17.0

Optional entrance locations and audience-view stage maps in cue details and show mode. Six directional locations; stage left is audience right. Auditorium arrows originate at the front. Entrance metadata is included in scene-level sync/merge; protocol 3 requires the matching iPad app. Existing cues remain valid without an entrance. Geometry, serialization and merge tests included.

# CueSheet Companion 1.16.0

Two-way sync protocol 2: stable sheet IDs, per-sheet live sync, common-revision three-way merge by scene and independent show metadata fields, explicit per-conflict choices. Concurrent changes within one scene are treated as one conflict (including cue ordering). Drafts persisted locally; unresolved conflicts never write to the shared library. While show mode is active incoming edits wait until editor returns. Sync now is direction-independent. Local HTTP on trusted Wi-Fi, no background service. Update both native apps; legacy Python companion is not compatible with protocol 2.

# CueSheet Companion 1.15.0

Desktop administration workspace with full-width act, scene and cue rows (no cumulative disclosure indentation), right-side reorder grips, separate Cues / Show settings / Acts & scenes workspaces, and the exact iPad semantic colours and shared 16/12/8 spacing, 44pt controls and 48pt fields. Empty acts and scenes are visible. Existing pairing, sync format, draft editing, undo/redo and playback behaviour are retained. Headless UI tests check the shared palette and row geometry. Physical desktop rendering still needs visual review. Minimum viewport 1000 × 650 logical points.

# CueSheet Companion 1.14.0

Supports explicit act count, including acts with no scenes. Select an act in the planner to create its scenes. Numeric/alpha scenes and existing show records remain compatible; legacy publishes preserve a stored act count. The count cannot be smaller than the highest planned act. Update iPad and desktop for full synchronisation.

# CueSheet Companion 1.12.0

Supports alphanumeric scene IDs and independent scene planning. Manage acts & scenes creates, labels and removes empty scenes; choose a scene before adding a cue. Move to scene also accepts empty scenes. Numeric JSON remains compatible and scenePlan is optional; older companions cannot read alpha IDs. Update both devices for full wireless sync. Pairing and revision handling unchanged. The cue tree shows occupied scenes; planned empty scenes appear in the planner. Tests cover natural ordering and serialization.

# CueSheet Companion 1.9.1

Uses the Phosphor Regular icon pack across editor tools, navigation, pairing, appearance, and cue drag handles. Text labels are retained. Pairing help explains private-network reachability and work/guest Wi-Fi isolation. Existing local sync API, data format, and pairing details are unchanged. Icon font is bundled by egui-phosphor (Phosphor Icons MIT; wrapper MIT/Apache-2.0).

# CueSheet Companion 1.9.0

Simplified desktop editor: show library, collapsible cue list and selected-cue details, hidden show settings and filters, separate QR pairing dialog, Save & publish and show mode. Existing local API unchanged. End-of-act screen requires explicit Start Act; saved locally across launches. Final show complete screen. The new intermission state is tested by Rust unit tests. Physical UI testing pending.

# CueSheet Companion 1.8.0

Adds named scenes, cross-act/scene drag handles and arrows, undo/redo for draft edits, library sorting and filtering, saved light/dark appearance and local show mode with saved progress and next cue preview. Scene names sync via optional sceneNames map; older clients can omit it without deleting existing names. QR pairing and revision conflict protection unchanged. Use CueSheet iPad 1.8.0 for scene name sync. Desktop show progress is local, not remotely controlled. Undo history is scoped to the current draft; publishing does not roll back remote revisions. Existing files remain readable.

# CueSheet Companion 1.5.0

Native Rust desktop application (egui/eframe), no Python or browser needed. Open this app and scan its QR code from CueSheet 1.5.0 → Companion → Pair laptop. Alternatively copy the CS1 pairing code and enter it on the iPad. Both devices must be on the same trusted private Wi-Fi. The code contains the private IPv4 address, port and random 128-bit pairing key; it is not encryption. Do not share it or expose port 8765 publicly. Older iPad versions can still use the address and key from the previous setup.

Build with cargo run --release (Linux needs OpenGL/X11/Wayland development libraries; see CI). Native binaries are built by GitHub Actions for Windows, Linux and Intel/Apple Silicon macOS. Unsigned macOS binaries may require approval. Existing Python companion library at ~/.cuesheet/library.json is reused; stop the Python server before starting Rust. Keep a backup.

Create or edit shows, positions, acts/scenes, notes; publish a revision. Imported iPad shows appear automatically in the library. Inherited actions use preceding cues; trigger and notes start empty. Publish conflicts do not overwrite newer versions. Reload or duplicate to resolve. Auto-refresh on iPad only while the library is open. No internet sync, no live GO control. HTTP is unencrypted for iOS 9 compatibility; trusted network only.

Tests: cargo test. Physical testing pending.
