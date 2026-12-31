"""What macOS charges to a process, compressed memory included: the footprint, as the project's budgets count."""
import ctypes


class Usage(ctypes.Structure):  # rusage_info_v0, <sys/resource.h>
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(n, ctypes.c_uint64) for n in
                ("user", "system", "idle_wakeups", "interrupt_wakeups", "pageins", "wired", "resident", "footprint", "start", "exit")]


libproc = ctypes.CDLL("/usr/lib/libproc.dylib")


def footprint(pid):
    u = Usage()
    return round(u.footprint / 2 ** 20, 1) if libproc.proc_pid_rusage(pid, 0, ctypes.byref(u)) == 0 else None
