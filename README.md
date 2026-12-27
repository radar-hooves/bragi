<div align="center">

<img src="src-tauri/icons/icon.png" width="180" alt="Bragi app icon" />

# Bragi

### The desktop player for your own music server

**Your Jellyfin or OpenSubsonic library on macOS, Linux and Windows, browsable even offline.**

**[Download for macOS, Linux and Windows](https://github.com/radar-hooves/bragi/releases/latest)**

[![Tauri](https://img.shields.io/badge/Tauri-2-24C8D8?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-DEA584?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Svelte](https://img.shields.io/badge/Svelte-5-FF3E00?style=flat-square&logo=svelte&logoColor=white)](https://svelte.dev/)
[![Licence](https://img.shields.io/badge/Licence-MIT-blue?style=flat-square)](LICENSE)

[Installation](#installation) · [Features](#features) · [Documentation](#documentation) · [Contributing](#contributing)

</div>

<div align="center">
<img src="docs/design/screenshot-albums-grid.png" alt="Bragi's album grid, with the album that is playing shown in the sidebar" width="900" />
</div>

You keep your music on your own server, tagged the way you like it. Bragi is the
player on your desk. It copies the library's details and artwork to your machine,
so browsing and search are instant and keep working when the server is asleep or
you are on a plane. Offline, it plays the albums and songs you have downloaded.
Every play goes to the scrobble service you choose: queued on disk, and retried
until the service accepts it.

---

## Features

<table>
<tr>
<td width="50%" valign="top">

**Your server, your history**

- Jellyfin, or any OpenSubsonic server: Navidrome, Gonic, Airsonic
- Scrobbles to ListenBrainz, Maloja or any ListenBrainz-compatible service, or nowhere
- Every play is queued on disk and retried until the service accepts it
- Leaves your play counts and ratings on the server alone; playlists sync both ways

</td>
<td width="50%" valign="top">

**Works offline**

- Browse and search the whole library offline: its details and artwork are kept locally
- Play offline what you have downloaded, in the format and bitrate you pick, under a cache size you set
- Offline Mode from the toolbar; plays made offline are sent when you reconnect

</td>
</tr>
<tr>
<td width="50%" valign="top">

**Plays it properly**

- mpv underneath: FLAC, Opus, AAC, MP3 and the rest
- Gapless playback, fade on pause and an equaliser
- Choose the output device, and keep playing when headphones come and go
- On macOS, media keys, Control Centre and the lock screen

</td>
<td width="50%" valign="top">

**Browse it your way**

- Albums, artists, songs and genres, as a grid or a list
- A column browser: genre, then artist, then album
- Recently added and recently played
- MusicBrainz IDs as every track's identity

</td>
</tr>
<tr>
<td width="50%" valign="top">

**While it plays**

- Synced lyrics and a full-screen player
- A mini player that can stay on top
- Tray controls, song-change notifications and launch on login
- [An MCP server](docs/control.md) for an agent to play, search and edit playlists, off until you switch it on

</td>
<td width="50%" valign="top">

**Private by default**

- Talks only to your server, your scrobble service and, if you turn it on, your LLM for playlists from a sentence
- No telemetry unless you point it at your own OpenTelemetry collector
- Share a playlist as a code that another Bragi imports into its own library

</td>
</tr>
</table>

<div align="center">
<img src="docs/design/screenshot-column-browser.png" width="900" alt="The column browser: an artist and album chosen, with that album's songs listed below" />
</div>

---

## Installation

> On macOS and Windows, Bragi checks for new versions and installs them in the app.

### macOS

Bragi is not notarised by Apple, so macOS refuses to open it the first time.
You allow it once; after that it opens like any other app.

1. Install [mpv](https://mpv.io/), which Bragi plays through: `brew install mpv` with [Homebrew](https://brew.sh/)
2. Open the `.dmg` for your Mac (`aarch64` for Apple Silicon, `x64` for Intel) and drag Bragi to **Applications**
3. Open Bragi from **Applications**. macOS says it cannot open it; close that message
4. Allow it:
   - **macOS 15 Sequoia and later:** open **System Settings > Privacy & Security**, scroll to **Security**, click **Open Anyway** (offered for about an hour after step 3), and enter your login password
   - **macOS 13 and 14:** Control-click Bragi in **Applications**, choose **Open**, then click **Open**
   - **macOS 11 and 12:** the same Control-click and **Open**, or **Open Anyway** in **System Preferences > Security & Privacy > General**

<details>
<summary>Alternative: remove the block from Terminal</summary>

```bash
xattr -dr com.apple.quarantine /Applications/Bragi.app
```

</details>

### Linux

1. Download the `.deb` (Debian, Ubuntu) or `.rpm` (Fedora) from the [latest release](https://github.com/radar-hooves/bragi/releases/latest)
2. Install it: `sudo apt install ./Bragi_*.deb` or `sudo dnf install ./Bragi-*.rpm`

Bragi plays through [mpv](https://mpv.io/). The `.deb` installs it for you; with the `.rpm`, install `mpv` first.

### Windows 11 x64

1. Download the installer ending in `x64-setup.exe` from [Releases](https://github.com/radar-hooves/bragi/releases/latest).
2. Open it. If SmartScreen appears, choose **More info**, then **Run anyway**.
3. Open Bragi from the Start menu. The installer includes mpv and installs for your account without administrator access.

To remove Bragi, open **Settings → Apps → Installed apps** and choose **Uninstall** for Bragi.

### NixOS

```bash
nix profile install github:radar-hooves/bragi
```

Once it is running, the [Getting Started guide](docs/getting-started.md) walks you
through connecting your server, scrobbling and offline listening.

---

## Tech Stack

| Layer    | Choice         | Why                                                    |
| -------- | -------------- | ------------------------------------------------------ |
| Shell    | Tauri 2        | A native window and small binaries on every desktop    |
| Backend  | Rust           | The sync, the cache, the scrobble queue and the player |
| Frontend | Svelte 5       | A reactive interface over a large library              |
| Audio    | mpv            | Every codec, gapless playback and device control       |
| Storage  | SQLite (FTS5)  | The offline library and instant search                 |

---

## Documentation

| Guide                                              | What it covers                                                     |
| -------------------------------------------------- | ------------------------------------------------------------------ |
| [Getting Started](docs/getting-started.md)         | Connecting a server, scrobbling, downloads, Offline Mode, updates |
| [Control](docs/control.md)                         | Driving and searching Bragi from an agent                          |
| [Changelog](CHANGELOG.md)                          | What changed in each release                                       |
| [Screenshot credits](docs/design/showcase/credits.md) | The freely licensed albums the screenshots show               |

---

## Contributing

Open an issue first to talk through a change.

```bash
pnpm install
pnpm tauri dev    # Development build
pnpm tauri build  # Production build
```

Before your first commit, run `pre-commit install` so the hooks run. The household-only hooks print a line and pass on your machine. Without write access, you cannot open a pull request from a fork: ask for access, then push a branch to `radar-hooves/bragi` and open the pull request from it, so CI checks it.

<details>
<summary><strong>Requirements</strong></summary>

- macOS 11 or later, or Linux
- Rust (via [rustup](https://rustup.rs/)), Node.js 24 and pnpm (the frontend tests fail on Node 22)
- On Debian or Ubuntu, the system libraries Tauri needs for `cargo clippy` and `cargo test`, as its [prerequisites](https://v2.tauri.app/start/prerequisites/#linux) list them, plus Bragi's keyring and audio libraries:
  `sudo apt install build-essential pkg-config cmake curl wget file libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libsecret-1-dev libasound2-dev`
- `git commit` needs `user.name` and `user.email` set
- mpv on your `PATH`
- Or [Nix](https://nixos.org/) with flakes: `nix develop` gives the whole toolchain, and `direnv allow` loads it on entering the folder

</details>

<details>
<summary><strong>Checks before a pull request</strong></summary>

```bash
pnpm check                                                  # svelte-check
pnpm test                                                   # vitest
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

</details>

---

<div align="center">

_Named after Bragi, the Norse god of poetry and song. Its emblem is the Tónlist rune; *tónlist* is Icelandic for "music"._

Built on [Tauri](https://tauri.app/), [mpv](https://mpv.io/), [Svelte](https://svelte.dev/) and [SQLite](https://sqlite.org/). The albums in the screenshots are by independent artists who release their music freely: [see who](docs/design/showcase/credits.md).

<sub><a href="LICENSE">MIT Licence</a> · <a href="https://github.com/radar-hooves/bragi/issues">Report a bug</a> · <a href="CHANGELOG.md">Changelog</a></sub>

</div>
