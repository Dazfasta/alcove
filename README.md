# Alcove

A private place for two: chat, voice and streaming on Linux, without a server. No embeds, no ads, no tracking, no account.

Early work. The window still shows a made-up friend; the connection in `core/` is real and tested, but not yet joined to it.

- `src/` – the window (Rust, GTK 4, libadwaita)
- `core/` – how two Alcoves find each other and talk
- `cargo test -p alcove-core` – the tests; `sudo core/tests/routers.sh normal normal` – two pretend homes with a router each

| Router A | Router B | Works |
|---|---|---|
| ordinary | ordinary | yes |
| a port let through | any | yes |
| ordinary | gives a new number to everybody | not yet |
| gives a new number to everybody | the same | only with a port let through |
