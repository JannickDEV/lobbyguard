# Third-party notices

lobbyguard's own code is MIT-licensed (see [LICENSE](LICENSE)). The release
executable also contains the following third-party components.

## WinDivert 2.2.2

* Files: `WinDivert.dll`, `WinDivert64.sys` (x64), unmodified, from the official
  release <https://github.com/basil00/WinDivert/releases/tag/v2.2.2>
* Copyright (C) basil00 (Basil Neil)
* License: dual-licensed under the GNU Lesser General Public License v3 and the GNU
  General Public License v2. lobbyguard uses it under the **LGPL v3**.
* Source code: <https://github.com/basil00/WinDivert>
* License texts: [`licenses/LGPL-3.0.txt`](licenses/LGPL-3.0.txt) and the GNU GPL
  v3 it builds on, [`licenses/GPL-3.0.txt`](licenses/GPL-3.0.txt). Both are also
  in the release zip.

The two files are stored in [`vendor/windivert/`](vendor/windivert/) and embedded
in `lobbyguard.exe`. At start-up they are written unchanged to a `windivert`
folder next to the exe and loaded from there as a separate library.

**Replacing WinDivert** (LGPL section 4): put your own `WinDivert.dll` and
`WinDivert64.sys` next to `lobbyguard.exe`. lobbyguard then loads those instead
of the embedded copy. It only uses WinDivert's public C API (`WinDivertOpen`,
`WinDivertRecv`, `WinDivertSend`, `WinDivertShutdown`, `WinDivertClose`), so any
compatible 2.x build works.

## Rust crates

The executable statically links Rust crates from crates.io, among them
[egui/eframe](https://github.com/emilk/egui) (MIT OR Apache-2.0),
[clap](https://github.com/clap-rs/clap) (MIT OR Apache-2.0),
[serde](https://github.com/serde-rs/serde) (MIT OR Apache-2.0),
[ureq](https://github.com/algesten/ureq) (MIT OR Apache-2.0) and
[libloading](https://github.com/nagisa/rust_libloading) (ISC). The full list with
versions is in [`Cargo.lock`](Cargo.lock); every crate's license is on its
crates.io page.
