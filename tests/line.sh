#!/bin/bash
# A line between the two like a real one, in networks of their own; nothing outside notices. No root needed.
# usage: LINE="delay 15ms rate 20mbit limit 60" [BACK="delay 15ms"] bash tests/line.sh OUT [TEST]
[ -n "$INSIDE" ] || { [ -n "$LINE" ] || exec env INSIDE=1 bash "$0" "$@"; INSIDE=1 exec unshare -Un --map-current-user --keep-caps bash "$0" "$@"; }
cd "$(dirname "$0")/.."; O=$1; T=${2:-delay}; mkdir -p "$O"; export GSETTINGS_BACKEND=memory ALCOVE_FAKE=1; ARGS=("$O")
if [ -n "$LINE" ]; then
  unshare -n sleep 900 & N=$!; unshare -n sleep 900 & A=$!; unshare -n sleep 900 & B=$!; sleep .4; at() { local p=$1; shift; nsenter -t $p -n "$@"; }; trap 'kill $N $A $B $D 2>/dev/null' EXIT
  at $N ip link set lo up; at $N ip link add name hub type bridge; at $N ip addr add 203.0.113.1/24 dev hub; at $N ip link set hub up; for i in $(seq 100 139); do at $N ip addr add 203.0.113.$i/24 dev hub; done
  for x in a:$A:10 b:$B:20; do IFS=: read r p n <<<$x; ip link add w$r type veth peer name h$r; ip link set w$r netns $p; ip link set h$r netns $N; at $N ip link set h$r master hub up; at $p ip link set lo up; at $p ip addr add 203.0.113.$n/24 dev w$r; at $p ip link set w$r up; at $p ip route add default via 203.0.113.1; done
  at $A tc qdisc add dev wa root netem $LINE || exit 9; at $B tc qdisc add dev wb root netem ${BACK:-$(grep -oE 'delay [0-9.]+ms( [0-9.]+ms)?' <<<"$LINE")} || exit 9
  at $N target/release/examples/net >"$O/net" & D=$!; for i in $(seq 40); do grep -q ig "$O/net" && break; sleep .5; done; export ALCOVE_BOOT=203.0.113.100:6881 LINE_A="nsenter -t $A -n tc qdisc change dev wa root netem"
  for r in a:$A b:$B; do printf '#!/bin/sh\nexec nsenter -t %s -n %s "$@"\n' ${r#*:} "${BIN:-$PWD/target/release/alcove}" >"$O/${r%:*}.sh"; chmod +x "$O/${r%:*}.sh"; ARGS+=("$O/${r%:*}.sh"); done
elif [ -n "$BIN" ]; then ARGS+=("$BIN" "$BIN"); fi
NAME=line-$$ SCREEN=${SCREEN:-1280x720@60} timeout ${LIMIT:-200} dbus-run-session -- sh hidden.sh python3 -B tests/$T.py "${ARGS[@]}"
