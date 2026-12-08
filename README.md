<p align="center">
  <img src="docs/images/banner.png" alt="lobbyguard: session firewall for GTA Online, Legacy PC" width="100%">
</p>

<p align="center">
  <a href="https://github.com/JannickDEV/lobbyguard/releases/latest"><b>Download</b></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#modes">Modes</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="https://github.com/JannickDEV/lobbyguard/issues/new/choose">Report a bug</a>
</p>

<p align="center">
  <a href="https://github.com/JannickDEV/lobbyguard/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/JannickDEV/lobbyguard?style=flat-square&labelColor=17131d&color=ff3d81&label=release"></a>
  <a href="https://github.com/JannickDEV/lobbyguard/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/JannickDEV/lobbyguard/total?style=flat-square&labelColor=17131d&color=ff6a5f&label=downloads"></a>
  <a href="https://github.com/JannickDEV/lobbyguard/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/JannickDEV/lobbyguard/ci.yml?branch=main&style=flat-square&labelColor=17131d&label=CI"></a>
  <img alt="Windows 10 and 11, x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-ff9a3d?style=flat-square&labelColor=17131d&logo=windows11&logoColor=white">
  <br>
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-stable-ff9a3d?style=flat-square&labelColor=17131d&logo=rust&logoColor=white">
  <img alt="WinDivert 2.2.2" src="https://img.shields.io/badge/WinDivert-2.2.2-ff6a5f?style=flat-square&labelColor=17131d">
  <img alt="GTA Online Legacy" src="https://img.shields.io/badge/GTA%20Online-Legacy%20PC-ff3d81?style=flat-square&labelColor=17131d">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-a097ae?style=flat-square&labelColor=17131d"></a>
</p>

<br>

<p align="center">
  <img src="docs/images/hero.png" alt="The lobbyguard window in Friends only mode: friends are allowed, every other player is blocked" width="100%">
  <br>
  <sub>Friends only mode: your friends get through, everyone else is dropped. Screenshots use sample addresses from the documentation ranges.</sub>
</p>

**lobbyguard** filters GTA Online's peer-to-peer traffic so other players can't join
or stay in your session, while Rockstar's servers and Social Club keep working. It's a
native Rust successor to the old Python *Guardian*, with a real desktop window, a live
player list and Rockstar server ranges that stay up to date.

It works purely at the network level through the [WinDivert](https://github.com/basil00/WinDivert)
driver and **never opens, reads or modifies the GTA process**.

> [!NOTE]
> lobbyguard is an independent project. It is not affiliated with, endorsed by or
> connected to Rockstar Games, Take-Two Interactive or BattlEye.

## Highlights

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>One-click modes</h3>
      Solo, Friends only, Lock lobby, Blacklist and Open. Switch while filtering runs, no restart.
    </td>
    <td width="50%" valign="top">
      <h3>Rockstar stays reachable</h3>
      Server ranges come from public BGP data (RIPEstat) on every start, cached, with a built-in fallback. Social Club, matchmaking and saves keep working.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>Friends by name</h3>
      Add friends by IP, CIDR range or hostname. Dynamic DNS names are looked up again automatically.
    </td>
    <td valign="top">
      <h3>See who's connected</h3>
      Live player table with status, packets and sizes. Block, Allow or Add friend straight from a row.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>One file</h3>
      A single <code>lobbyguard.exe</code> with the WinDivert driver built in. Asks for administrator rights by itself.
    </td>
    <td valign="top">
      <h3>Fails open</h3>
      If lobbyguard closes or crashes, traffic goes straight back to normal. Nothing stays blocked.
    </td>
  </tr>
</table>

## Download

1. Download `lobbyguard.exe` from the **[latest release](https://github.com/JannickDEV/lobbyguard/releases/latest)**.
2. Put it in its own folder, e.g. `C:\Tools\lobbyguard\`. lobbyguard keeps its
   settings and the driver files next to the exe.
3. Optional: compare the SHA-256 with the one on the release page:
   ```powershell
   Get-FileHash .\lobbyguard.exe -Algorithm SHA256
   ```

Requirements: Windows 10 or 11 (x64) and administrator rights.

> [!TIP]
> **GTA V Enhanced testers wanted!** lobbyguard is built and tested for GTA V Legacy.
> It may well work on Enhanced too, but nobody has confirmed that yet. If you play
> Enhanced, give it a try and share how it went in a
> [test report](https://github.com/JannickDEV/lobbyguard/issues/new?template=enhanced_test_report.yml),
> whether it worked or not.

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

<details>
<summary><b>Getting a solo public session</b></summary>
<br>

1. Select **Solo**.
2. In GTA: *Online → Find New Session* (or start Online from story mode).
3. You end up hosting a public session that nobody can join.

Switching to Solo while you're already in a full lobby cuts you off from the others.
GTA then usually drops you into an empty copy of the session or back to story mode.
Changing mode **before** finding a new session works best.
</details>

<details>
<summary><b>Playing with friends</b></summary>
<br>

Have your friend join you while you're in **Open** mode, then press **Add friend** next
to their address in the Players tab (rename them in the Friends tab). Or add them by IP
or hostname in the Friends tab. Then select **Friends only** and find a new session;
whoever is already alone hosts.
</details>

## Modes

| Mode | Effect |
|---|---|
| **Solo** | Blocks every player. Rockstar services and your LAN stay allowed. |
| **Friends only** | Solo, plus the people on your friends list. |
| **Lock lobby** | Keeps everyone you exchanged traffic with in the last 60 s and blocks newcomers. *Re-lock* takes a new snapshot. |
| **Blacklist** | Allows everyone except blacklisted addresses. |
| **Open** | No filtering. Use it to see who you're connected to. |

## A look around

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/friends.png" alt="Friends tab">
      <p><b>Friends:</b> permanent list by IP, range or hostname, with the address each name currently resolves to.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/activity.png" alt="Activity tab">
      <p><b>Activity:</b> every allow/block change, mode switch and warning, filterable.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/images/settings.png" alt="Settings tab">
      <p><b>Settings:</b> ports, start-up mode, your local network ranges, lock window and Rockstar range updates. Changes apply immediately.</p>
    </td>
    <td valign="top">
      <img src="docs/images/blacklist.png" alt="Blacklist tab">
      <p><b>Blacklist:</b> addresses that are always blocked, in every mode except Open.</p>
    </td>
  </tr>
</table>

* **Players** shows everyone GTA exchanged player traffic with in the last 10 minutes.
  *Block* or *Allow* pins an address until restart; *Unpin* releases it.
* **Local network** (Settings) lists the ranges that count as your LAN and are never
  blocked. Most home networks need only one, e.g. `192.168.0.0/16`; *Use this PC's
  network* fills it in for you.
* Command-line options (optional): `--mode solo|whitelist|lock|blacklist|open` and
  `--config <path>`.

## How it works

<p align="center">
  <img src="docs/images/how-it-works.png" alt="GTA V traffic goes through lobbyguard; Rockstar, friends and LAN are allowed, everyone else is blocked" width="100%">
</p>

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
* **GTA V Enhanced** is untested so far. [Test reports](https://github.com/JannickDEV/lobbyguard/issues/new?template=enhanced_test_report.yml) are very welcome.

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
