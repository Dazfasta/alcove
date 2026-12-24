# Alcove

A private place for two: chat, pictures, files, voice, streaming, a soundboard and listening together. For Linux. Peer to peer, no server, no account, no link previews, no ads, no tracking.

Early work, tested between two windows and two pretend homes, hardly between real people yet. It has not been reviewed by any outside expert. The code is written with AI (Claude), the ideas and the choices are Dazfasta's.

## Read it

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
| `src/window.rs`, `src/chat.rs` | what you see |

## What it talks to

- your friend's Alcove, directly
- the public BitTorrent DHT, to find your friend. The note there is encrypted and moves every day
- your own router, to ask for an open port (UPnP, NAT-PMP, PCP)

Nothing else. A link you click opens in your browser.

## What it does not do

- hide your IP address. Your friend can see it; use a VPN if you don't want that
- protect a computer that already has malware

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

License: GPL-3.0-or-later
