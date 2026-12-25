<p align="center"><img src="docs/alcove.png" width="112" alt=""></p>
<h1 align="center">Alcove</h1>
<p align="center"><b>Peer-to-peer chat, voice and streaming. No server.</b><br>Write, talk, send files, stream your screen and listen together, straight from computer to computer.<br>Free &nbsp;·&nbsp; No server &nbsp;·&nbsp; No account &nbsp;·&nbsp; No link previews &nbsp;·&nbsp; No ads &nbsp;·&nbsp; No tracking</p>

<p align="center"><a href="docs/demo.mp4"><img src="docs/demo.webp" alt="Alcove: two friends write, sit down in the lounge, and one streams a landscape to the other"></a></p>

<p align="center">
<a href="https://github.com/Dazfasta/alcove/releases/latest/download/Alcove-Windows.zip"><img src="docs/get-windows.png" width="230" alt="Download for Windows 10 and 11"></a>
<a href="https://github.com/Dazfasta/alcove/releases/latest/download/alcove-linux.tar.gz"><img src="docs/get-linux.png" width="230" alt="Download for Linux"></a>
</p>

| | |
|---|---|
| ![Watching a friend's stream above the chat](docs/stream.jpg) | ![The conversation, with the lounge to the left](docs/chat.jpg) |

## What you do with it

1. One of you presses **Add a friend → Make a code** and sends the code to the other. You only need it once.
2. The other presses **I have a code** and pastes it. You find each other, wherever you are.
3. Compare the number you both see. If it is the same, nobody sits in between.

- **Write**: answers, reactions, changes, search. What was written while you were away arrives when you are back.
- **Talk** in the lounge, with noise and echo taken away.
- **Stream** a screen or a window with its sound. Nothing is sent until your friend watches.
- **Soundboard**, and **listen together** to a song or to a program that plays one.
- **Windows and Linux together**, in any mix.

## Good to know before you trust it

It is early. It is tested between Windows and Linux on test machines, hardly between real people yet, and **no outside expert has reviewed it**. The code is written with AI (Claude); the ideas and the choices are a person's.

- It does not hide your IP address. Your friend can see it; use a VPN if you don't want that.
- It does not protect a computer that already has malware.
- Both have to be online to find each other. There is no server that keeps anything for you.

## Install

**Windows 10 or 11:** download `Alcove-Windows.zip`, unzip it anywhere and open **Alcove.exe**. Windows may warn because the app is new and unsigned: **More info → Run anyway**. If the firewall asks, allow it, so that your friend can reach you.

**Linux:** download `alcove-linux.tar.gz`, unpack it and run `./install.sh`. It needs GTK 4.14, libadwaita 1.5 and GStreamer, and tells you if something is missing.

## Read the code

| File | What it does |
|---|---|
| `core/src/keys.rs` | your key, the code you send once, the number you compare |
| `core/src/place.rs` | the encrypted note in the BitTorrent DHT that says where you are |
| `core/src/wire.rs` | the one network socket, and asking what our address looks like from outside |
| `core/src/link.rs` | the encrypted connection: TLS 1.3, X25519 + ML-KEM-768, only your friend's key is accepted |
| `core/src/talk.rs` | messages, answers, edits, reactions |
| `core/src/store.rs` | what is kept on your computer, encrypted |
| `core/src/node.rs` | all of that together |
| `src/sound.rs` | microphone, soundboard, listening together. The microphone is only opened while you are in the lounge |
| `core/src/film.rs` | sends the pictures of a stream, each on an encrypted stream of its own |
| `src/screen.rs`, `src/stage.rs` | streaming a screen or a window. Your system asks what may be shown, and nothing is sent until your friend watches |
| `src/window.rs`, `src/chat.rs` | what you see on Linux |
| `win/app` | what you see on Windows: WinUI 3, in C# |
| `win/engine` | joins that window to the same core: voice, streams and the computer's sound |

## What it talks to

- your friend's Alcove, directly
- the public BitTorrent DHT, to find your friend. The note there is encrypted and moves every day
- your own router, to ask for an open port (UPnP, NAT-PMP, PCP)

Nothing else. A link you click opens in your browser.

## Build it yourself

Needs Rust 1.92 or newer, GTK 4.14, libadwaita 1.5 and GStreamer.

- Arch: `sudo pacman -S --needed rust gtk4 libadwaita gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugin-pipewire`
- Fedora: `sudo dnf install cargo gcc cmake gtk4-devel libadwaita-devel gstreamer1-devel gstreamer1-plugins-base-devel gstreamer1-plugins-good gstreamer1-plugins-bad-free pipewire-gstreamer`

```sh
cargo test -p alcove-core      # the tests, about half a minute
cargo run --release            # try it without installing
sh packaging/build.sh          # makes dist/alcove-linux.tar.gz with an installer in it
```

`sudo core/tests/routers.sh normal normal` tries it between two pretend homes with a router each.

On Windows the window is built with the .NET 10 SDK (`dotnet publish win/app/Alcove.csproj -c Release -p:Platform=x64`). The engine beside it is built on Linux with `win.sh build -p alcove-engine --release`, which needs mingw-w64 and the Rust sources, and copied to `win/app`.

License: GPL-3.0-or-later
