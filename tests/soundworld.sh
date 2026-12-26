#!/bin/bash
# A private sound server without any hardware: nothing in here can reach the real speakers or the real microphone.
# usage: dbus-run-session -- bash tests/soundworld.sh CMD...
L=$(mktemp -d); mkdir -p $L/run $L/config/easyeffects/db $L/config/pipewire/pipewire.conf.d $L/config/wireplumber/wireplumber.conf.d $L/state $L/data $L/cache; chmod 700 $L/run
unset PIPEWIRE_REMOTE PULSE_SERVER PULSE_COOKIE WAYLAND_DISPLAY DISPLAY PIPEWIRE_RUNTIME_DIR PULSE_RUNTIME_PATH
export LAB=$L XDG_RUNTIME_DIR=$L/run XDG_CONFIG_HOME=$L/config XDG_STATE_HOME=$L/state XDG_DATA_HOME=$L/data XDG_CACHE_HOME=$L/cache
cat > $L/config/pipewire/pipewire.conf.d/fake.conf <<'C'
context.objects = [
  { factory = adapter args = { factory.name = support.null-audio-sink node.name = fake-speakers node.description = "Fake speakers" media.class = Audio/Sink audio.position = [ FL FR ] object.linger = true } }
  { factory = adapter args = { factory.name = support.null-audio-sink node.name = fake-mic node.description = "Fake microphone" media.class = Audio/Source/Virtual audio.position = [ FL FR ] object.linger = true } }
]
C
cat > $L/config/wireplumber/wireplumber.conf.d/lab.conf <<'C'
wireplumber.profiles = { main = { monitor.alsa = disabled, monitor.alsa-midi = disabled, monitor.bluez = disabled, monitor.bluez-midi = disabled, monitor.v4l2 = disabled, monitor.libcamera = disabled, support.reserve-device = disabled, support.portal-permissionstore = disabled, script.client.access-portal = disabled } }
C
printf '[StreamInputs]\ninputDevice=fake-mic\n\n[StreamOutputs]\noutputDevice=fake-speakers\nplugins=limiter#0\n' > $L/config/easyeffects/db/easyeffectsrc
pipewire >$L/pipewire.log 2>&1 & A=$!; for i in $(seq 50); do [ -S $L/run/pipewire-0 ] && break; sleep .1; done
wireplumber >$L/wireplumber.log 2>&1 & B=$!; pipewire-pulse >$L/pulse.log 2>&1 & C=$!; for i in $(seq 50); do [ -S $L/run/pulse/native ] && break; sleep .1; done; sleep 1.5
trap 'kill $C $B $A 2>/dev/null; wait 2>/dev/null; for m in gvfs doc; do fusermount3 -uq $L/run/$m; done 2>/dev/null; rm -rf $L' EXIT
# never go on if anything real is in here
if pw-dump | grep -qE 'alsa_(output|input)|api\.alsa|bluez'; then echo "STOP: real hardware is visible"; exit 9; fi
ffmpeg -v error -f lavfi -i "sine=frequency=300:sample_rate=48000:duration=300" -af volume=0.7 -ac 2 -f wav $L/300.wav; pactl set-default-sink fake-speakers; pactl set-default-source fake-mic; sleep .5
"$@"
