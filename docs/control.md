# Control from an agent

A running Bragi can be an [MCP](https://modelcontextprotocol.io/) server, so an
agent on the same computer searches the library, plays music and keeps
playlists. The window, media keys and scrobbles follow, as for a click.

Turn on **Settings → Services → MCP server**. It is off by default.

## Connecting

While it is on, Bragi listens on loopback only and writes a ready-made client
entry (`type`, `url`, `headers` with a token) to `client.json`, which you alone
can read:

| System  | File                                                        |
| ------- | ----------------------------------------------------------- |
| macOS   | `~/Library/Caches/com.poodle64.bragi/mcp-server/client.json` |
| Linux   | `~/.cache/com.poodle64.bragi/mcp-server/client.json`        |
| Windows | `%LOCALAPPDATA%\com.poodle64.bragi\mcp-server\client.json`  |

A request from a web page, or without the token, is refused.

From another computer, forward the port over SSH and use the same entry:

```bash
ssh -L <port>:127.0.0.1:<port> you@the-computer-running-bragi
```

## Tools

| Tool               | Does                                                                |
| ------------------ | ------------------------------------------------------------------- |
| `search`           | Tracks by text, title, artist, album, genre, length or tempo        |
| `now_playing`      | Track, position, volume, ducking and the next 20                    |
| `queue`            | The whole queue                                                     |
| `play`             | Plays tracks now, in the order given                                |
| `enqueue`          | Plays tracks next, or adds them to the end                          |
| `pause`, `resume`  | Pause and resume                                                    |
| `next`, `previous` | Skip and go back                                                    |
| `seek`             | Moves within the track                                              |
| `set_volume`       | Sets the volume, 0 to 1                                             |
| `duck`, `unduck`   | Lowers the music under a voice; it comes back by itself             |
| `playlists`        | The playlists on your server                                        |
| `create_playlist`  | Makes one on the server                                             |
| `add_to_playlist`  | Appends tracks                                                      |
| `replace_playlist` | Makes it hold exactly the tracks given                              |

The playlist tools refuse, before writing, a track your server no longer has.

Every playback tool answers with the state after it. `play` keeps what you
queued with Play Next, after the first track, as a click does, and leaves your
shuffle and repeat settings alone.

A tempo search matches a track whose tempo, half or double falls in the range.
Tempo comes from your server (OpenSubsonic's `bpm`); without it, a tempo search
finds nothing.
