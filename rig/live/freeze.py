"""Holds the sound service of a GitHub-hosted Mac for a moment, which breaks all of its sound (issue 1630).

    sudo python3 -I rig/live/freeze.py SECONDS

NEVER on a person's Mac: it refuses any that is not GitHub's virtual one, asked of the system itself, since sudo
hands over none of GitHub's variables; scripts/rig-live-meetings.sh (live_freeze) asks for those just before.
Prints when it began and ended, by the clock of `streams.py now`. A second at most, and let go whatever happens.
"""
import os
import signal
import subprocess
import sys
import time

MOST_S = 1


def allowed(model, user):
    """GitHub's Macs are virtual, and their user is `runner`."""
    return model.startswith("VirtualMac") and user == "runner"


def main(seconds):
    model = subprocess.run(["/usr/sbin/sysctl", "-n", "hw.model"], capture_output=True, text=True, check=False).stdout
    if not allowed(model.strip(), os.environ.get("SUDO_USER", "")):
        sys.exit("REFUSED: the sound is held only on a GitHub-hosted Mac")
    if not 0 < seconds <= MOST_S:
        sys.exit(f"REFUSED: over 0 and up to {MOST_S} s")
    found = subprocess.run(["/usr/bin/pgrep", "-x", "coreaudiod"], capture_output=True, text=True, check=False).stdout.split()
    if len(found) != 1:
        sys.exit(f"there are {len(found)} sound services, not 1")
    service = int(found[0])
    # A signal to end it still lets the service go.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("ended while the sound was held"))
    began = time.clock_gettime(time.CLOCK_UPTIME_RAW)
    try:
        os.kill(service, signal.SIGSTOP)
        time.sleep(seconds)
    finally:
        os.kill(service, signal.SIGCONT)
    print(round(began, 3), round(time.clock_gettime(time.CLOCK_UPTIME_RAW), 3))


if __name__ == "__main__":
    main(float(sys.argv[1]))
