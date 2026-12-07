# SDD ledger — plan: docs/plans/2026-12-04-torrent-plus-rust.md

Task 1: complete (Rust base, config, paths, license gate; tests: cargo test → 35 passed)
Task 2: complete (aria2 process/RPC/state/persistence/worker; tests: cargo test → real download + pause/resume)
Ruling: disk cache fixed at 256M instead of RAM-adaptive — simpler and safe for 8GB+ — costs a little RAM on very low-end machines.
Ruling: direct HTTP URLs are accepted by the engine in addition to magnets/.torrent — lets the engine smoke-test without external trackers — costs support for non-torrent HTTP downloads.
Task 3: complete (UI Classic/Beta, table, inspector, add/pause/resume/remove, settings, create torrent, speedtest, trackers, updater check/download)
Ruling: media preview opens with the Windows player in v1 — avoids embedding libmpv before stable — costs in-app playback.
Ruling: updater currently checks and downloads with SHA-256 but does not self-replace the running exe — avoids a destructive update path without a release repo — costs one manual step until GitHub Releases exists.
Task 4: complete (icon generation, window icon, winresource embedding, portable package; RAM 94.6 MB with UI+aria2)
Pending: tray/background mode, full updater apply, GitHub repository, release signing.
