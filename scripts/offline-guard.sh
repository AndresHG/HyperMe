#!/bin/sh
# Offline tests touch nothing of the Mac they run on. A test that runs the rig's functions or its
# helper programs sources this first (scripts/test-offline-guard.sh holds each one to it):
#
#   . "$(dirname "$0")/offline-guard.sh"
#
# 1. The programs that open, click, type, paste, take a picture or make a sound are stand-ins, first
#    in PATH. A test may put its own over one, as a function or in a folder before it.
# 2. On a Mac the test starts again under a sandbox that everything it starts stays in. There the
#    real programs do not run, whatever path they are called by, and nothing reaches the windows,
#    the sound devices, the clipboard, the keys and pointer, another app, or a process the test did not start. A Mac
#    where the sandbox does not hold is red: the test ends before its first case.
# 3. offline_calls is the file where the stand-ins write what they were asked, a line a call.
#
# On 28 December 2026 these tests opened Finder windows, wrote the clipboard and took pictures of
# the screen of the Mac they ran on.

OFFLINE_PROGRAMS="open osascript pbcopy pbpaste screencapture say afplay cliclick shortcuts automator launchctl tccutil security pmset killall pkill SwitchAudioSource"
OFFLINE_REAL="/usr/bin/open /usr/bin/osascript /usr/bin/pbcopy /usr/bin/pbpaste /usr/sbin/screencapture /usr/bin/say /usr/bin/afplay /usr/bin/shortcuts /usr/bin/automator /bin/launchctl /usr/bin/tccutil /usr/bin/security /usr/bin/pmset /usr/bin/killall /usr/bin/pkill"

offline_profile() {
  echo '(version 1)(allow default)'
  for offline_p in $OFFLINE_REAL; do echo "(deny process-exec (literal \"$offline_p\"))"; done
  # Homebrew's names are links; a sandbox looks at the file they lead to.
  echo '(deny process-exec (regex #"^/(opt/homebrew|usr/local)/Cellar/(cliclick|switchaudio-osx)/"))'
  # ps is set-uid root, which a sandbox refuses unless it is let out of it; it only reads.
  echo '(allow process-exec (literal "/bin/ps") (with no-sandbox))'
  echo '(deny lsopen)(deny appleevent-send)(deny hid-control)'
  echo '(deny mach-lookup (global-name "com.apple.pasteboard.1") (global-name "com.apple.windowserver") (global-name "com.apple.windowserver.active") (global-name "com.apple.audio.audiohald") (global-name "com.apple.audio.coreaudiod"))'
  echo '(deny signal)(allow signal (target same-sandbox))'
}

# The system is asked: 126 is "not permitted". `killall -l` only lists the names of the signals and
# `pkill` alone prints its usage, so they are the ones to try. And only after this file has started
# its own sandbox: another one around the test may forbid these two and not the rest. Inside another
# one macOS refuses to start ours, which ends the test.
offline_sealed() {
  # Without -e, under which macOS's bash gives 1 for a program it may not run.
  offline_got=$(set +e; /usr/bin/killall -l > /dev/null 2>&1; printf '%s ' $?; /usr/bin/pkill > /dev/null 2>&1; echo $?)
  [ -n "${OFFLINE_TRIED:-}" ] && [ "$offline_got" = "126 126" ]
}

# A file of the system's own, not uname, which PATH could answer.
if [ -e /System/Library/CoreServices/SystemVersion.plist ] && ! offline_sealed; then
  if [ -z "${OFFLINE_TRIED:-}" ]; then
    OFFLINE_TRIED=1
    export OFFLINE_TRIED
    # shellcheck disable=SC3028 # read only where bash runs it
    if [ -n "${BASH_VERSION:-}" ]; then offline_shell=${BASH:-/bin/bash}; else offline_shell=/bin/sh; fi
    exec sandbox-exec -p "$(offline_profile)" "$offline_shell" "$0" "$@"
  fi
  echo "not ok the offline guard: this Mac's real programs can be reached"
  exit 1
fi

offline_dir=$(mktemp -d)
offline_calls="$offline_dir/calls"
offline_clip="$offline_dir/clipboard"
: > "$offline_calls"
: > "$offline_clip"
mkdir "$offline_dir/bin"
for offline_p in $OFFLINE_PROGRAMS; do
  case $offline_p in
    pbcopy) offline_does="cat > '$offline_clip'" ;;
    pbpaste) offline_does="cat '$offline_clip'" ;;
    open) offline_does="exit 0" ;;
    *) offline_does="exit 1" ;;
  esac
  printf '#!/bin/sh\necho "%s $*" >> "%s"\n%s\n' "$offline_p" "$offline_calls" "$offline_does" > "$offline_dir/bin/$offline_p"
  chmod +x "$offline_dir/bin/$offline_p"
done
PATH="$offline_dir/bin:$PATH"
export PATH
