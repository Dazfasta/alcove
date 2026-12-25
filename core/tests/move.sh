#!/bin/bash
# Two pretend homes as in routers.sh, two whole Alcoves, and then one of them moves to another network. How long until they are
# together again? usage: unshare -Urnm core/tests/move.sh    (no root needed)
mount -t tmpfs tmpfs /run; D=${D:-$(cd "$(dirname "$0")/../.." && pwd)/target/release/examples}; T=$(mktemp -d)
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
home ra a 203.0.113.10 10.1.0 normal; home rb b 203.0.113.20 10.2.0 normal
for i in $(seq 100 139); do ip -n alc-net addr add 203.0.113.$i/24 dev hub; done
ip netns exec alc-net $D/net >$T/net & for i in $(seq 40); do grep -q ig "$T/net" && break; sleep .5; done
export ALCOVE_BOOT=203.0.113.100:6881
ip netns exec alc-a $D/stay $T/da >$T/a & for i in $(seq 100); do grep -q code $T/a && break; sleep .2; done
ip netns exec alc-b $D/stay $T/db join $(awk '/^code/{print $2;exit}' $T/a) >$T/b &
for i in $(seq 300); do grep -q ^got $T/a && grep -q ^got $T/b && break; sleep .2; done; grep -q ^got $T/a || { echo "WRONG never met"; exit 1; }; sleep 4
# how long until something written AFTER the change arrives, both ways
back() { local what=$1 t0; shift; "$@"; t0=$(date +%s%3N)
  after() { awk -v t=$t0 '$1=="got" && $3>t {print $2; exit}' $1; }
  for i in $(seq 450); do [ -n "$(after $T/a)" ] && [ -n "$(after $T/b)" ] && break; sleep .2; done
  local x=$(after $T/a) y=$(after $T/b); if [ -n "$x" ] && [ -n "$y" ]; then echo "OK  $what: messages both ways again after $(( x - t0 )) and $(( y - t0 )) ms"; else echo "WRONG $what: silent for 90 s"; for f in a b; do echo "-- $f"; awk -v t=$t0 '($1=="dot"||$1=="away"||$1=="seen") && $2>t-2000 {$2=($2-t)/1000; print}' $T/$f | uniq -f2 | head -14; done; fi; sleep 8; }
wifi() { ip -n alc-a addr del 10.1.0.2/24 dev la; ip -n alc-a addr add 10.1.0.3/24 dev la; ip -n alc-a route add default via 10.1.0.1; }
outside() { ip -n alc-ra addr del 203.0.113.10/24 dev wra; ip -n alc-ra addr add 203.0.113.11/24 dev wra; ip -n alc-ra route add default via 203.0.113.1; }
back "another network at home" wifi
back "the router got a new address" outside
