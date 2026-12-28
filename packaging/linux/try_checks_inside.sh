#!/usr/bin/env bash
# Runs inside a clean container for try_checks.sh. Never run it on a real computer.
set -euo pipefail
[[ -f /download.tar.xz && -f /.dockerenv ]] || exit 1
if [[ $EUID == 0 ]]; then
  for _ in $(seq 60); do
    state=$(systemctl is-system-running 2>/dev/null || true)
    [[ $state == running || $state == degraded ]] && break
    sleep 1
  done
  loginctl enable-linger someone
  user=$(id -u someone)
  for _ in $(seq 60); do [[ -S /run/user/$user/systemd/private ]] && break; sleep 1; done
  systemctl --version | head -1
  systemctl show "user@$user" -p DelegateControllers
  exec su - someone -c "XDG_RUNTIME_DIR=/run/user/$user bash /try.sh"
fi
export PATH=$HOME/.local/bin:/usr/bin:/bin
# The limits this session can set, for the log. Formation confirms its own.
# shellcheck disable=SC2016
systemd-run --user --scope --quiet -p MemoryMax=1G -p MemorySwapMax=0 -p TasksMax=99 -p CPUQuota=200% bash -c '
  cat /proc/self/cgroup
  cd "/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)" && grep . cpu.max memory.max memory.swap.max pids.max' || true
tar xf /download.tar.xz
./formation-*-x86_64-linux/install.sh | tee install.log
grep -q '^Installed' install.log
python3 /check.py --need "Python,Python failure,Rust,Rust crates,Node.js,Go,pytest"
