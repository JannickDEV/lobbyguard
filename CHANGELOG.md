# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-08

First public release.

### Added
- Session modes: Solo, Friends only, Lock lobby, Blacklist and Open, switchable
  with one click while filtering runs.
- Rockstar/Social Club ranges fetched from public BGP data (RIPEstat, AS46555 and
  AS202021) on start-up, cached, with a built-in fallback list.
- Friends by IP, CIDR range or hostname (dynamic DNS), re-resolved automatically.
- Live player table with Block / Allow / Unpin / Add friend per address.
- Activity log with filters.
- Settings page for ports, start-up mode, local network ranges, lock window,
  Rockstar range updates and extra ranges; saved to `config.toml`.
- WinDivert 2.2.2 embedded in the exe, so the release is a single file.
- UAC manifest: the exe asks for administrator rights by itself.

[0.1.0]: https://github.com/JannickDEV/lobbyguard/releases/tag/v0.1.0
