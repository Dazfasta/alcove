#!/bin/bash
# Two pretend homes, each behind its own router, and a pretend internet. Needs root. usage: routers.sh KIND-A KIND-B [seconds]
# kinds: normal (like most home routers), hard (a new number for everybody), open (one port let through)
A=$1 B=$2 W=${3:-60} D=$(cd "$(dirname "$0")/../.." && pwd)/target/release/examples; T=$(mktemp -d)
clean() { for p in $(ip netns pids alc-net 2>/dev/null; ip netns pids alc-a 2>/dev/null; ip netns pids alc-b 2>/dev/null); do kill $p; done; for n in net ra rb a b; do ip netns del alc-$n 2>/dev/null; done; rm -r "$T"; }; trap clean EXIT
for n in net ra rb a b; do ip netns add alc-$n; ip -n alc-$n link set lo up; done
ip -n alc-net link add name hub type bridge; ip -n alc-net addr add 203.0.113.1/24 dev hub; ip -n alc-net link set hub up
home() { local r=$1 h=$2 wan=$3 lan=$4 kind=$5
  ip link add w$r type veth peer name p$r; ip link set w$r netns alc-$r; ip link set p$r netns alc-net; ip -n alc-net link set p$r master hub up; ip -n alc-$r addr add $wan/24 dev w$r; ip -n alc-$r link set w$r up; ip -n alc-$r route add default via 203.0.113.1
  ip link add l$r type veth peer name l$h; ip link set l$r netns alc-$r; ip link set l$h netns alc-$h; ip -n alc-$r addr add $lan.1/24 dev l$r; ip -n alc-$r link set l$r up; ip -n alc-$h addr add $lan.2/24 dev l$h; ip -n alc-$h link set l$h up; ip -n alc-$h route add default via $lan.1
  ip netns exec alc-$r sysctl -qw net.ipv4.ip_forward=1; local extra=; [ $kind = hard ] && extra=fully-random
  ip netns exec alc-$r nft -f - <<N || exit 9
table ip nat {
 chain post {
  type nat hook postrouting priority 100;
  oifname "w$r" masquerade $extra
 }
 chain pre {
  type nat hook prerouting priority -100;
  $([ $kind = open ] && echo "iifname \"w$r\" udp dport 47001 dnat to $lan.2:47001")
 }
}
table ip filter {
 chain through {
  type filter hook forward priority 0; policy drop;
  ct state established,related accept
  iifname "l$r" accept
  ct status dnat accept
 }
 chain self {
  type filter hook input priority 0; policy drop;
  ct state established,related accept
  iifname "l$r" accept
 }
}
N
}
home ra a 203.0.113.10 10.1.0 $A; home rb b 203.0.113.20 10.2.0 $B
for i in $(seq 100 139); do ip -n alc-net addr add 203.0.113.$i/24 dev hub; done
ip netns exec alc-net $D/net >$T/net & for i in $(seq 40); do grep -q ig "$T/net" && break; sleep .5; done
# LINE="rate 10mbit delay 15ms loss 0.5%" makes A's way out worse; HOLD=seconds only builds the network, for tests with real windows
[ -z "$LINE" ] || ip netns exec alc-ra tc qdisc add dev wra root netem $LINE limit 400; [ -z "$HOLD" ] || { echo ready; sleep $HOLD; exit 0; }
port() { [ $1 = open ] && echo --port 47001; }
ip netns exec alc-a $D/probe make --boot 203.0.113.100:6881 --no-router --wait $W $(port $A) >$T/a 2>&1 & P=$!; sleep 1; C=$(head -1 $T/a); sleep 3
ip netns exec alc-b $D/probe join $C --boot 203.0.113.100:6881 --no-router --wait $W $(port $B) >$T/b 2>&1; R=$?; wait $P
echo "$A <-> $B: $(grep -h 'KONTAKT' $T/b)"; [ $R = 0 ] || { tail -4 $T/a; tail -4 $T/b; }; exit $R
