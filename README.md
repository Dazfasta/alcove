<p align="center"><img src="docs/alcove.png" width="112" alt=""></p>
<h1 align="center">Alcove</h1>
<p align="center"><b>Peer-to-peer chat, voice and streaming. No server.</b><br>Write, talk, send files, stream your screen and listen together, straight from computer to computer.<br>Free &nbsp;·&nbsp; No server &nbsp;·&nbsp; No account &nbsp;·&nbsp; No link previews &nbsp;·&nbsp; No ads &nbsp;·&nbsp; No tracking</p>

<p align="center"><a href="docs/demo.mp4"><img src="docs/demo.webp" alt="Alcove: friends write, let a third one in, sit down in the lounge, and one streams a landscape to the others"></a></p>

<p align="center">
<a href="https://github.com/Dazfasta/alcove/releases/latest/download/Alcove-Setup.exe"><img src="docs/get-windows.png" width="230" alt="Download for Windows 10 and 11"></a>
<a href="https://github.com/Dazfasta/alcove/releases/latest/download/alcove-linux.tar.gz"><img src="docs/get-linux.png" width="230" alt="Download for Linux"></a>
</p>

| | |
|---|---|
| ![Alcove on Windows: watching a friend's stream above the chat, with everybody in the lounge to the left](docs/stream.jpg) | ![Alcove on Linux: the same, in the style of GNOME](docs/linux.jpg) |
| Windows | Linux |

## What you do with it

1. One of you presses **Add a friend → Make a code** and sends the code to the other. You only need it once.
2. The other presses **I have a code** and pastes it. You find each other, wherever you are.
3. Compare the number you both see. If it is the same, nobody sits in between.
4. Want more friends in the room? Anybody in it presses **+** and makes a new code. Up to eight fit.

- **Write**: answers, reactions, changes, search. What was written while you were away arrives when you are back. Right-click somebody to write to them alone.
- **Talk** in the lounge, with noise and echo taken away, and with push to talk or a mute key if you want them. Ring those who are not there yet, with a ringtone of your own if you like.
- **Stream** a screen or a window with its sound. Nothing is sent until somebody watches, and several can stream at once. Rest the mouse on a friend's **LIVE** for a small picture of it first.
- **One press to stream your game.** A game that runs shows up with a button: the game's window, the game's sound, the quality from last time.
- **Soundboard**, and **listen together** to a song or to a program that plays one.
- **Windows and Linux together**, in any mix. Each looks like the system it is on.
- **Stays by the clock** when you close the window, so that messages arrive. **Quit** there ends it completely.

## A room with more than two

Everybody has a connection of their own to everybody else, with its own keys. There is no computer in the middle, not even that of the one who started the room, so the others go on when somebody leaves.

- Whoever makes the code introduces the new one to the rest. A dishonest introducer could sit in between, so there is **a number to compare for each person**: press the name to see it.
- The new one sees only what is written from then on, never what was said before.
- You can remove somebody, and let them in again. That is only for you: the others decide for themselves.
- A stream is sent once to each one who watches. With five watching, it needs five times the upload.

## Good to know before you trust it

It is early. It is tested with three at a time, Windows and Linux together, on test machines, and hardly between real people yet, and **no outside expert has reviewed it**. Windows 10 should work but has not been tried yet. The code is written with AI (Claude); the ideas and the choices are a person's.

- It does not hide your IP address. **Everybody in the room can see it**; use a VPN if you don't want that.
- Your friends in the lounge see **which game you are playing**, while you are in the lounge with them.
- On GNOME, the game button uses a tiny extension that comes with Alcove. It only says which window belongs to the game. Log out and in once after installing. On other desktops the system asks which window, the first time for each game.
- It does not protect a computer that already has malware.
- Two people have to be online at the same time for a message to pass between them. There is no server that keeps anything for you.
- New versions are offered inside the app, and put in place when you press **Update**. Only a file signed with Alcove's own key is accepted. What is new is in the [changelog](CHANGELOG.md).

## Install

**Windows 10 or 11:** download `Alcove-Setup.exe`, open it and press **Install**. It needs no administrator, and you remove it like any other app under Settings → Apps. Windows may warn because the app is new and unsigned: **More info → Run anyway**. If the firewall asks, allow it: that makes it easier for your friends to reach you.

**Linux:** download `alcove-linux.tar.gz`, unpack it and run `./install.sh`. It needs GTK 4.14, libadwaita 1.5 and GStreamer, and tells you if something is missing.

## Read the code

| File | What it does |
|---|---|
| `core/src/keys.rs` | your key, the code you send once, the number you compare |
| `core/src/place.rs` | the encrypted note in the BitTorrent DHT that says where you are |
| `core/src/wire.rs` | the one network socket, and asking what our address looks like from outside |
| `core/src/link.rs` | the encrypted connection: TLS 1.3, X25519 + ML-KEM-768, only the key of that friend is accepted |
| `core/src/talk.rs` | messages, answers, edits, reactions |
| `core/src/store.rs` | what is kept on your computer, encrypted |
| `core/src/node.rs` | all of that together: one line to each friend, and how a new one is introduced |
| `src/games.rs`, `packaging/gnome` | is a game running, and which window is it |
| `src/sound.rs` | microphone, soundboard, listening together. The microphone is only opened while you are in the lounge |
| `src/tray.rs` | the symbol in the top bar on Linux |
| `core/src/update.rs` | asks for a new version, and accepts it only if it is signed |
| `core/src/film.rs` | sends the pictures of a stream, each on an encrypted stream of its own |
| `src/screen.rs`, `src/stage.rs` | streaming a screen or a window. Your system asks what may be shown, and nothing is sent until somebody watches |
| `src/window.rs`, `src/chat.rs` | what you see on Linux |
| `win/app` | what you see on Windows: WinUI 3, in C#. `Setup.cs` is the window that installs it |
| `win/setup` | the small file that carries Alcove and opens that window |
| `win/engine` | joins that window to the same core: voice, streams and the computer's sound |

## What it talks to

- the Alcove of each friend, directly
- the public BitTorrent DHT, to find your friends. The notes there are encrypted and move every day
- your own router, to ask for an open port (UPnP, NAT-PMP, PCP)
- GitHub, twice a day, to ask if there is a new version. It sees your address and nothing else about you. You can turn this off in the settings

Nothing else. A link you click opens in your browser.

## Build it yourself

Needs Rust 1.92 or newer, GTK 4.14, libadwaita 1.5 and GStreamer.

- Arch: `sudo pacman -S --needed rust gtk4 libadwaita gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugin-pipewire`
- Fedora: `sudo dnf install cargo gcc cmake gtk4-devel libadwaita-devel gstreamer1-devel gstreamer1-plugins-base-devel gstreamer1-plugins-good gstreamer1-plugins-bad-free pipewire-gstreamer`

```sh
cargo test -p alcove-core      # the tests, about a minute
cargo run --release            # try it without installing
sh packaging/build.sh          # makes dist/alcove-linux.tar.gz with an installer in it
```

`sudo core/tests/routers.sh normal normal` tries it between two pretend homes with a router each.

On Windows the window is built with the .NET 10 SDK (`dotnet publish win/app/Alcove.csproj -c Release -p:Platform=x64`). The engine beside it is built on Linux with `win.sh build -p alcove-engine --release`, which needs mingw-w64 and the Rust sources, and copied to `win/app`.

## Support

Alcove is free, without ads or tracking. If you like it:

<a href="https://ko-fi.com/dazfasta"><img src="https://img.shields.io/badge/Donate-%E2%9D%A4-db61a2?style=for-the-badge&logo=kofi&logoColor=white" alt="Donate on Ko-fi"></a>

License: GPL-3.0-or-later
