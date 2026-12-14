#!/usr/bin/env bash
set -euo pipefail
host="${1:?usage: run-bench-on-board.sh <host> <binary> [frame_bench args]}"
bin="${2:?usage: run-bench-on-board.sh <host> <binary> [frame_bench args]}"
shift 2
args=("$@")
[ ${#args[@]} -gt 0 ] || args=(--frames 60 --warm 10)
remote=/tmp/frame_bench_$$
scp -q "$bin" "$host:$remote"
ssh "$host" "chmod +x $remote"
snapshot() {
    ssh "$host" "echo '--- $1'"
    ssh "$host" '
        for f in /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor \
                 /sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq \
                 /sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq \
                 /sys/class/thermal/thermal_zone0/temp; do
            [ -r "$f" ] && echo "$f $(cat $f)"
        done
        command -v vcgencmd >/dev/null && { vcgencmd get_throttled; vcgencmd measure_temp; vcgencmd measure_clock arm; }
        true
    '
}
echo "=== cpuinfo"
ssh "$host" 'grep -E "model name|Model|Hardware|CPU part|Features|BogoMIPS" /proc/cpuinfo | sort -u; uname -a; nproc'
snapshot before
echo "=== bench"
ssh "$host" "$remote ${args[*]}"
snapshot after
ssh "$host" "rm -f $remote"
