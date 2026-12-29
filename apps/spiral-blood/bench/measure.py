"""Launches one app from outside and prints a line of JSON. Run it through run.sh, which gives the
app an empty home folder.

  measure.py <program> <launches>

window_ms     from posix_spawn to the first on-screen window of at least 400 x 300, asked of the
              window server every millisecond, for each launch after one that only warms the disk
              cache. It says the window is up, not that everything inside it is painted.
The last launch then idles for 10 s before the rest is read, over the app, its children and the
WebKit helpers it started:
processes     how many there are
rss_mb        resident memory added up. Pages they share count once for each process
footprint_mb  private memory added up, the number Activity Monitor shows
cpu           percent of one core over 3 more idle seconds
sockets       open network sockets, which must be none
"""
import ctypes, json, os, subprocess, sys, time

cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
cf = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
lib = ctypes.CDLL("/usr/lib/libSystem.B.dylib")
P = ctypes.c_void_p
cg.CGWindowListCopyWindowInfo.restype = P
cg.CGWindowListCopyWindowInfo.argtypes = [ctypes.c_uint32, ctypes.c_uint32]
cg.CGRectMakeWithDictionaryRepresentation.argtypes = [P, P]
cf.CFArrayGetCount.argtypes = cf.CFRelease.argtypes = [P]
cf.CFArrayGetValueAtIndex.restype = cf.CFDictionaryGetValue.restype = P
cf.CFArrayGetValueAtIndex.argtypes = [P, ctypes.c_long]
cf.CFDictionaryGetValue.argtypes = [P, P]
cf.CFNumberGetValue.argtypes = [P, ctypes.c_int, P]
key = lambda name: P.in_dll(cg, name)
PID, NUMBER, BOUNDS = key("kCGWindowOwnerPID"), key("kCGWindowNumber"), key("kCGWindowBounds")


def integer(d, k):
    out = ctypes.c_int64()
    cf.CFNumberGetValue(cf.CFDictionaryGetValue(d, k), 4, ctypes.byref(out))
    return out.value


def window_of(pid):
    """The app's window on screen, or None. 1 | 16: on screen, without the desktop."""
    found, windows = None, cg.CGWindowListCopyWindowInfo(1 | 16, 0)
    for i in range(cf.CFArrayGetCount(windows)):
        d = cf.CFArrayGetValueAtIndex(windows, i)
        rect = (ctypes.c_double * 4)()
        cg.CGRectMakeWithDictionaryRepresentation(cf.CFDictionaryGetValue(d, BOUNDS), rect)
        if integer(d, PID) == pid and rect[2] >= 400 and rect[3] >= 300:
            found = integer(d, NUMBER)
    cf.CFRelease(windows)
    return found


def processes():
    rows = (line.split(None, 2) for line in subprocess.check_output(["ps", "-axo", "pid=,ppid=,comm="], text=True).splitlines())
    return {int(pid): (int(parent), name) for pid, parent, name in rows}


def family(app, before):
    """launchd starts WebKit's helpers, so they are known by appearing after the app did and by
    answering to the same process it does."""
    owner = lib.responsibility_get_pid_responsible_for_pid
    return {p: name for p, (parent, name) in processes().items() if p == app or parent == app
            or ("/WebKit.framework/" in name and p not in before and owner(p) == owner(app))}


def footprint(pid):
    """`ri_phys_footprint` from proc_pid_rusage."""
    info = (ctypes.c_uint64 * 40)()
    return info[9] // 1024 if lib.proc_pid_rusage(pid, 2, info) == 0 else 0


def cpu_ns(pid):
    info = (ctypes.c_uint64 * 40)()
    lib.proc_pid_rusage(pid, 2, info)
    return (info[2] + info[3]) * TICK


base = (ctypes.c_uint32 * 2)()
lib.mach_timebase_info(base)
TICK = base[0] / base[1]


def launch(program):
    before, start = processes(), time.monotonic()
    app = subprocess.Popen(["sandbox-exec", "-f", os.path.join(os.path.dirname(os.path.abspath(__file__)), "quiet.sb"), program],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    while not window_of(app.pid):
        if app.poll() is not None or time.monotonic() - start > 20:
            app.kill()
            raise SystemExit(f"{program}: no window (exit {app.poll()})")
        time.sleep(0.001)
    return app, before, round((time.monotonic() - start) * 1000, 1)


def quit(app):
    app.terminate()
    try:
        app.wait(5)
    except subprocess.TimeoutExpired:
        app.kill()
    time.sleep(0.5)


def main():
    program, launches = sys.argv[1], int(sys.argv[2])
    quit(launch(program)[0])
    windows = []
    for left in reversed(range(launches)):
        app, before, ms = launch(program)
        windows.append(ms)
        if left:
            quit(app)
    try:
        time.sleep(10)
        pids = family(app.pid, before)
        listed = ",".join(map(str, pids))
        rss = sum(map(int, subprocess.check_output(["ps", "-o", "rss=", "-p", listed]).split()))
        private = sum(map(footprint, pids))
        spent, since = sum(map(cpu_ns, pids)), time.monotonic()
        time.sleep(3)
        cpu = (sum(map(cpu_ns, pids)) - spent) / ((time.monotonic() - since) * 1e9) * 100
        sockets = subprocess.run(["lsof", "-nP", "-i", "-a", "-p", listed], capture_output=True, text=True).stdout.count("\n")
        print(json.dumps({"window_ms": windows, "processes": len(pids), "rss_mb": round(rss / 1024, 1), "footprint_mb": round(private / 1024, 1),
                          "cpu": round(cpu, 2), "sockets": sockets, "names": [os.path.basename(n) for n in pids.values()]}))
    finally:
        quit(app)


main()
