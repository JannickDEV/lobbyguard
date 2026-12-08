<h1 align="center">lobbyguard</h1>

<p align="center">
  <b>A modern session firewall for GTA Online (Legacy, PC).</b><br>
  Play public sessions alone, with friends only, or lock the lobby you're in.
</p>

<p align="center">
  <a href="https://github.com/JannickDEV/lobbyguard/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/JannickDEV/lobbyguard?color=ff3d81"></a>
  <a href="https://github.com/JannickDEV/lobbyguard/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/JannickDEV/lobbyguard/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-ff9a3d"></a>
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011%20x64-555">
</p>

lobbyguard filters GTA Online's peer-to-peer UDP traffic, so other players can't
join or stay in your session, while Rockstar's servers and Social Club keep working.
It's a native Rust replacement for the old Python *Guardian*, with a real
desktop window, live player list and up-to-date Rockstar server ranges.

It works only at the network level through the [WinDivert](https://github.com/basil00/WinDivert)
driver. It **never opens, reads or modifies the GTA process**.

> [!NOTE]
> lobbyguard is an independent project. It is not affiliated with, endorsed by or
> connected to Rockstar Games, Take-Two Interactive or BattlEye.

## Features

- **Five modes, one click:** Solo, Friends only, Lock lobby, Blacklist and Open,
  switchable while filtering runs. No restart.
- **Rockstar stays reachable:** server ranges come from public BGP data (RIPEstat)
  on every start, cached, with a built-in fallback. Social Club, matchmaking and
  cloud saves keep working in every mode.
- **Friends by name:** add friends by IP, CIDR range or hostname (dynamic DNS);
  hostnames are re-resolved automatically.
- **See who you're connected to:** live player table with status, type, packets
  and sizes, plus Block / Allow / Add friend per row.
- **Activity log** of every allow/block change, mode switch and warning.
- **Single file:** one `lobbyguard.exe` with the WinDivert driver built in. Asks
  for administrator rights by itself.
- **Fails open:** if lobbyguard closes or crashes, traffic goes straight back to
  normal. Nothing stays blocked.

## Download

1. Download `lobbyguard.exe` from the [latest release](https://github.com/JannickDEV/lobbyguard/releases/latest).
2. Put it in its own folder, e.g. `C:\Tools\lobbyguard\`. lobbyguard keeps its
   settings and the driver files next to the exe.
3. Optional: compare the SHA-256 with the one on the release page:
   ```powershell
   Get-FileHash .\lobbyguard.exe -Algorithm SHA256
   ```

Requirements: Windows 10 or 11 (x64) and administrator rights.

> [!IMPORTANT]
> **Antivirus:** WinDivert is often flagged as "potentially unwanted" because malware
> uses it too (Defender calls it `Misleading:Win32/Malgent`). If the driver keeps
> disappearing, add an exclusion for **lobbyguard's folder only**. The embedded files
> are the unmodified official WinDivert 2.2.2 binaries; their hashes are listed in
> [`vendor/windivert`](vendor/windivert/README.md) and checked by the test suite.

## Quick start

1. **Close GTA V**, then run `lobbyguard.exe` and accept the UAC prompt.
2. Filtering starts right away in your start-up mode (Solo by default). Pick another
   mode on the left at any time; *Stop filtering* (top right) lets everything through.
3. **Start GTA V** and go online. Start lobbyguard *before* the game, so the driver
   is already loaded when BattlEye starts.

On first start lobbyguard unpacks `WinDivert.dll` and `WinDivert64.sys` into a
`windivert` folder next to itself (Windows can only load a driver from a file) and
creates `config.toml`. Every setting can be changed in the app.

### Getting a solo public session

1. Select **Solo**.
2. In GTA: *Online → Find New Session* (or start Online from story mode).
3. You end up hosting a public session that nobody can join.

Switching to Solo while you're already in a full lobby cuts you off from the others.
GTA then usually drops you into an empty copy of the session or back to story mode.
Changing mode **before** finding a new session works best.

### Playing with friends

Have your friend join you while you're in **Open** mode, then press **Add friend** next
to their address in the Players tab (rename them in the Friends tab). Or add them by IP
or hostname in the Friends tab. Then select **Friends only** and find a new session;
whoever is already alone hosts.

## The window

| Mode | Effect |
|---|---|
| **Solo** | Blocks every player. Rockstar services and your LAN stay allowed. |
| **Friends only** | Solo, plus the people on your friends list. |
| **Lock lobby** | Keeps everyone you exchanged traffic with in the last 60 s and blocks newcomers. *Re-lock* takes a new snapshot. |
| **Blacklist** | Allows everyone except blacklisted addresses. |
| **Open** | No filtering. Use it to see who you're connected to. |

* **Sidebar:** the mode cards, plus players and blocked players in the last two
  minutes and packet counters.
* **Top right:** filter status and *Start/Stop filtering*. Stopping lets all traffic through.
* **Players:** everyone GTA exchanged player traffic with in the last 10 minutes. Per
  row: *Block* or *Allow* (pins that address until restart), *Unpin* and *Add friend*.
* **Friends / Blacklist:** permanent lists, saved to `config.toml`. Friends show which
  IP their hostname currently resolves to.
* **Activity:** every allow/block decision change, mode change and warning, filterable.
* **Settings:** ports, start-up mode, your local network, lock window, Rockstar range
  updates, extra ranges and more. *Save changes* applies them immediately.
  *Local network* lists the address ranges that count as your LAN and are never
  blocked. The default is all private ranges; most home networks only need one,
  e.g. `192.168.0.0/16`. *Use this PC's network* fills it in from your PC's address.

Command-line options (optional): `--mode solo|whitelist|lock|blacklist|open` and
`--config <path>`.

## How it works

GTA Online sends player-to-player traffic over UDP port 6672. lobbyguard asks the
WinDivert driver for exactly those packets (`udp.SrcPort == 6672 or udp.DstPort == 6672`),
decides per remote address and passes or drops each packet. Every other connection on
your PC is never touched.

For each address the decision is, in order: manual Block/Allow pins, Rockstar
ranges, your local network, the blacklist, then the active mode. Rockstar's ranges
are the prefixes announced by its networks AS46555 and AS202021, refreshed from
[RIPEstat](https://stat.ripe.net/) on start-up.

### Compared with Guardian

| | Guardian (Python) | lobbyguard |
|---|---|---|
| Runtime | Python + pydivert, frozen exe | Single native Rust exe with a GUI |
| Rockstar server ranges | Hardcoded, went stale | Updated from public BGP data on start-up, cached, with a fallback |
| Switching modes | Restart, menu | One click while it runs |
| Friends | IPs only | IPs, CIDR ranges **or hostnames/dynamic DNS**, re-resolved automatically |
| Visibility | Little | Live player table and activity log |
| Per-IP control | Via lists | Block / Allow / Add friend straight from the player table |
| Elevation | Manual | Asks for admin by itself (UAC manifest) |

## Troubleshooting

The red notice at the top of the window explains driver errors. The common ones:

* **"os error 654":** another tool still holds an older WinDivert driver (the old Guardian, some
  VPN or lag-switch tools). Close it, then run `sc stop WinDivert` as admin, or reboot.
* **"os error 1275" (driver was blocked):** antivirus, Windows' driver blocklist, or an anti-cheat
  that's already running. Start lobbyguard before the game.
* **"os error 2" (file not found):** the driver files were removed, usually by antivirus. See the
  antivirus note above.
* **Kicked to story mode or endless loading in Solo:** Rockstar may be using a server
  that isn't in the known ranges yet. Switch to Open, find an address in the Players tab
  that shows up even when you're alone, and add it under *Settings → Extra ranges*.
* **Friends can't join in Friends only:** their IP may have changed (check the Friends
  tab), or they connect through a Rockstar relay.

## Caveats

* **BattlEye:** lobbyguard doesn't touch the game, but BattlEye runs in the kernel and
  decides on its own which drivers it tolerates. WinDivert is a widely used, signed
  driver, but there is **no guarantee** that BattlEye or Rockstar won't block or flag it
  in a future update.
* **Rockstar ToS:** filtering your own network traffic is a grey area. **Use at your own
  risk.**
* **Relay traffic:** when a direct connection isn't possible, GTA routes player traffic
  through Rockstar relay servers. That traffic comes from allowed Rockstar addresses and
  can't be filtered per player, so Solo isn't always 100 % solo.
* **IPv4 only** (GTA Online's P2P traffic is IPv4).

## Building from source

Requires Windows, the [Rust toolchain](https://rustup.rs) (stable, MSVC) and the
Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/JannickDEV/lobbyguard.git
cd lobbyguard
cargo build --release   # target\release\lobbyguard.exe
cargo test
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the code layout and how to run the UI
without a UAC prompt.

## License

lobbyguard is released under the [MIT License](LICENSE).

The executable embeds [WinDivert](https://github.com/basil00/WinDivert) 2.2.2 by
basil00, used under the GNU LGPL v3. You can replace it with your own build by
placing `WinDivert.dll` and `WinDivert64.sys` next to `lobbyguard.exe`. See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
