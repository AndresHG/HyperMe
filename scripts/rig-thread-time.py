#!/usr/bin/env python3
"""When one thread of another process did any work (spec 1291, live::call_sense_delays_no_dictation).

    python3 scripts/rig-thread-time.py <pid> <thread name>
    python3 scripts/rig-thread-time.py <pid> --main

Asks macOS every 5 ms how long that thread has run. A thread that waits runs for no time at all, so
each growth is work it did in the 5 ms before. Prints `thread<TAB><ms>` when it first finds the
thread, then `<ms><TAB><microseconds run so far>` for each growth, in milliseconds since 1970, until
the process ends. With `--main` it watches the process's main thread, at the same pace, and its first
line is `main<TAB><ms>`: the same load on the Mac where the named thread does not exist. It reads process
information only (libproc, `sys/proc_info.h`). macOS only.
"""
import ctypes
import os
import sys
import time

PROC_PIDTHREADINFO = 5
PROC_PIDLISTTHREADS = 6


class ThreadInfo(ctypes.Structure):
    _fields_ = [
        ("user_ns", ctypes.c_uint64),
        ("system_ns", ctypes.c_uint64),
        ("other", ctypes.c_int32 * 8),
        ("name", ctypes.c_char * 64),
    ]


libproc = ctypes.CDLL("/usr/lib/libproc.dylib")
libproc.proc_pidinfo.argtypes = [
    ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int,
]
pid, name = int(sys.argv[1]), sys.argv[2].encode()
main = sys.argv[2] == "--main"


def read(thread):
    info = ThreadInfo()
    size = ctypes.sizeof(info)
    got = libproc.proc_pidinfo(pid, PROC_PIDTHREADINFO, thread, ctypes.byref(info), size)
    return info if got == size else None


def find():
    threads = (ctypes.c_uint64 * 1024)()
    size = libproc.proc_pidinfo(pid, PROC_PIDLISTTHREADS, 0, threads, ctypes.sizeof(threads))
    for thread in threads[: max(size, 0) // 8]:
        info = read(thread)
        # The main thread is the first of the list: it is the process's oldest.
        if info and (main or info.name == name):
            return thread, info.user_ns + info.system_ns
    return None, 0


def alive():
    try:
        os.kill(pid, 0)
    except OSError:
        return False
    return True


def say(*words):
    print(*words, sep="\t", flush=True)


thread, before = None, 0
while thread is not None or alive():
    if thread is None:
        thread, before = find()
        if thread is None:
            time.sleep(0.5)
            continue
        say("main" if main else "thread", int(time.time() * 1000))
    info = read(thread)
    if info is None:
        thread = None
        continue
    ran = info.user_ns + info.system_ns
    if ran > before:
        say(int(time.time() * 1000), ran // 1000)
    before = ran
    time.sleep(0.005)
