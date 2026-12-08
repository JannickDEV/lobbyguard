# Contributing

Bug reports, ideas and pull requests are welcome.

## Building

You need Windows 10/11 x64, the [Rust toolchain](https://rustup.rs) (stable, MSVC)
and the Visual Studio C++ Build Tools.

```powershell
cargo build --release   # target\release\lobbyguard.exe
cargo test              # runs unelevated, no driver needed
```

The release exe asks for administrator rights (UAC). To try the UI without the
prompt, build an unelevated copy into a separate folder; filtering then shows an
"administrator rights required" notice:

```powershell
$env:LOBBYGUARD_NO_MANIFEST = 1; $env:CARGO_TARGET_DIR = "target\preview"; cargo run
```

Add `--features demo` to that command to fill the window with a made-up session
instead of opening the driver. That's how the README screenshots are made; all
addresses come from the documentation ranges (RFC 5737). Never ship a demo build.

## Code layout

| File | Purpose |
|---|---|
| `policy.rs` | The allow/block decision for one remote address |
| `state.rs` | Peers, counters, activity log, mode switching |
| `engine.rs` | Starts/stops the WinDivert packet loop and background tasks |
| `windivert.rs` | Minimal WinDivert bindings, loaded at runtime |
| `bundled.rs` | Embedded WinDivert files and their extraction |
| `packet.rs`, `cidr.rs` | IPv4/UDP parsing, CIDR ranges |
| `ranges.rs` | Rockstar range refresh from RIPEstat |
| `config.rs` | `config.toml` load/save |
| `demo.rs` | Sample session for screenshots (`demo` feature only) |
| `gui.rs`, `theme.rs` | The egui window and its theme |

## Before opening a pull request

```powershell
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs the same checks. Keep the filtering logic in the library so it stays
testable without the driver, and describe in the pull request how you tested a
change that affects real traffic.
