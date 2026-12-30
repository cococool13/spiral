"""Uses Spiral's band the way a person does, with the real pointer and keys, and looks at it only from
outside: its windows, its captures and the wallpaper macOS says is chosen. Run it through smoke.sh.

  visit.py <program> <folder>

It moves the pointer, so it starts only after two minutes without anyone at the Mac, and lets go the
moment someone is back. The desktop ends as it began.
"""
import ctypes, json, os, plistlib, re, signal, subprocess, sys, time

cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
cf = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
P, D, U = ctypes.c_void_p, ctypes.c_double, ctypes.c_uint32
class Point(ctypes.Structure): _fields_ = [("x", D), ("y", D)]
def c(lib, name, back, *takes):
    f = getattr(lib, name); f.restype = back; f.argtypes = takes; return f
mouse_event = c(cg, "CGEventCreateMouseEvent", P, P, U, Point, U)
key_event = c(cg, "CGEventCreateKeyboardEvent", P, P, ctypes.c_uint16, ctypes.c_bool)
wheel_event = c(cg, "CGEventCreateScrollWheelEvent2", P, P, U, U, ctypes.c_int32, ctypes.c_int32, ctypes.c_int32)
set_text = c(cg, "CGEventKeyboardSetUnicodeString", None, P, ctypes.c_ulong, P)
set_flags = c(cg, "CGEventSetFlags", None, P, ctypes.c_uint64)
post, post_to = c(cg, "CGEventPost", None, U, P), c(cg, "CGEventPostToPid", None, ctypes.c_int, P)
new_event, location = c(cg, "CGEventCreate", P, P), c(cg, "CGEventGetLocation", Point, P)
release = c(cf, "CFRelease", None, P)
windows_of = c(cg, "CGWindowListCopyWindowInfo", P, U, U)
count, at = c(cf, "CFArrayGetCount", ctypes.c_long, P), c(cf, "CFArrayGetValueAtIndex", P, P, ctypes.c_long)
value, number = c(cf, "CFDictionaryGetValue", P, P, P), c(cf, "CFNumberGetValue", ctypes.c_bool, P, ctypes.c_int, P)
rect_of = c(cg, "CGRectMakeWithDictionaryRepresentation", ctypes.c_bool, P, P)
main_display, bounds_of = c(cg, "CGMainDisplayID", U), None
KEYS = {n: P.in_dll(cg, "kCGWindow" + n) for n in ("OwnerPID", "Number", "Bounds", "Layer", "Alpha")}
LOCK = "/tmp/spiral-desktop.lock"
STORE = os.path.expanduser("~/Library/Application Support/com.apple.wallpaper/Store/Index.plist")
CMD, ESC, RETURN, LEFT, RIGHT, UP, Z, Q = 1 << 20, 53, 36, 123, 124, 126, 6, 12


class Back(Exception): "Someone is at the Mac."


def idle():
    return int(re.search(r'"HIDIdleTime" = (\d+)', subprocess.check_output(["ioreg", "-c", "IOHIDSystem"], text=True)).group(1)) / 1e9


def windows(pid):
    """What the app has on screen, front first."""
    out, all = [], windows_of(1, 0)
    for i in range(count(all)):
        d, r = at(all, i), (D * 4)()
        rect_of(value(d, KEYS["Bounds"]), r)
        n = {}
        for k in ("OwnerPID", "Number", "Layer"):
            v = ctypes.c_int64(); number(value(d, KEYS[k]), 4, ctypes.byref(v)); n[k] = v.value
        if n["OwnerPID"] == pid: out.append(dict(id=n["Number"], layer=n["Layer"], x=r[0], y=r[1], w=r[2], h=r[3]))
    release(all)
    return out


def chosen():
    """The wallpaper macOS keeps, without when it was last touched."""
    def plain(v):
        if isinstance(v, dict): return {k: plain(x) for k, x in v.items() if k not in ("LastSet", "LastUse")}
        if isinstance(v, list): return [plain(x) for x in v]
        if isinstance(v, bytes) and v[:6] == b"bplist": return plain(plistlib.loads(v))
        return v
    with open(STORE, "rb") as f: return plain(plistlib.load(f))


class Hand:
    def __init__(self, program, folder, env={}):
        if idle() < 120: raise Back()
        os.mkdir(LOCK)
        self.folder, self.last, self.sent, self.wrong = folder, None, time.time(), []
        self.home, self.before = self.pointer(), chosen()
        self.log = open(os.path.join(folder, "app.log"), "a")
        self.began = time.time()
        self.app = subprocess.Popen([program], env={**os.environ, "TRIAL": folder, **env}, stdout=self.log, stderr=self.log)

    def pointer(self):
        e = new_event(None); p = location(e); release(e); return p.x, p.y

    def mine(self):
        """Stops at the first sign of the person."""
        if self.last:
            p = self.pointer()
            if max(abs(p[0] - self.last[0]), abs(p[1] - self.last[1])) > 3: raise Back()
        if time.time() - self.began > 58: raise TimeoutError("a minute is up")

    def send(self, e):
        post(1, e); release(e); self.sent = time.time()

    def move(self, x, y, steps=1, pause=.008):
        self.mine()
        a = self.pointer()
        for i in range(1, steps + 1):
            p = Point(a[0] + (x - a[0]) * i / steps, a[1] + (y - a[1]) * i / steps)
            self.send(mouse_event(None, 5, p, 0)); self.last = (p.x, p.y)
            if steps > 1: time.sleep(pause)

    def click(self):
        self.mine()
        for kind in (1, 2): self.send(mouse_event(None, kind, Point(*self.last), 0)); time.sleep(.03)

    def wheel(self, by, exact=True):
        self.mine(); self.send(wheel_event(None, 0 if exact else 1, 2, 0 if exact else by, by if exact else 0, 0))

    def key(self, code, flags=0, text=None):
        self.mine()
        for down in (True, False):
            e = key_event(None, code, down); set_flags(e, flags)
            if text: b = text.encode("utf-16-le"); set_text(e, len(b) // 2, b)
            self.send(e); time.sleep(.004)

    def type(self, text, gap=.09):
        for ch in text: self.key(0, text=ch); time.sleep(gap)

    def band(self): return next((w for w in windows(self.app.pid) if w["layer"] == 3), None)
    def desk(self): return next((w for w in windows(self.app.pid) if w["layer"] < 0), None)
    def big(self): return next((w for w in windows(self.app.pid) if w["layer"] == 0 and w["h"] >= 300), None)

    def until(self, what, seconds=5):
        t = time.time()
        while time.time() - t < seconds:
            if (got := what()): return got, (time.time() - t) * 1000
            self.mine(); time.sleep(.004)
        return None, (time.time() - t) * 1000

    def check(self, line, ok):
        print(("ok    " if ok else "WRONG ") + line, flush=True)
        if not ok: self.wrong.append(line)
        return ok

    def shoot(self, name, w=None):
        """One of its windows alone, or with none the screen under the band."""
        path = os.path.join(self.folder, name + ".png")
        if w: subprocess.run(["screencapture", "-x", "-o", f"-l{w['id']}", path])
        else:
            b = self.band() or self.where
            subprocess.run(["screencapture", "-x", f"-R{b['x']},{b['y']},{b['w']},{b['h']}", path])
        return path

    def end(self):
        """Puts back whatever a visit cut short left, with keys only the app gets."""
        try:
            if chosen() != self.before:
                self.quietly(Z); self.wait_plain()
            if self.app.poll() is None: self.quietly(Q)
            try: self.app.wait(14)
            except subprocess.TimeoutExpired: self.app.send_signal(signal.SIGKILL); self.check("it quit when told", False)
            if self.last and max(abs(a - b) for a, b in zip(self.pointer(), self.last)) <= 3:
                e = mouse_event(None, 5, Point(*self.home), 0); post(1, e); release(e)
            self.check("the wallpaper is as it was", chosen() == self.before)
        finally: os.rmdir(LOCK)

    def quietly(self, code):
        for down in (True, False):
            e = key_event(None, code, down); set_flags(e, CMD); post_to(self.app.pid, e); release(e)

    def wait_plain(self):
        t = time.time()
        while chosen() != self.before and time.time() - t < 8: time.sleep(.1)


def visit(h):
    band, ms = h.until(h.band, 10)
    if not h.check(f"the band came {(time.time() - h.began) * 1000:.0f} ms after launch, picker and all", band): return
    h.where = band
    mid, low = band["x"] + band["w"] / 2, band["y"] + band["h"] - 14 - 84
    time.sleep(1.5)
    h.move(mid, band["y"] - 200)
    h.shoot("1-opened")
    h.type("a bird about to take off"); time.sleep(1.2)
    h.shoot("2-search")
    h.move(mid - 300, low - 60, 12); h.move(mid - 260, low, 4)
    look, ms = h.until(h.desk)
    h.check(f"resting showed a picture on the desktop after {ms:.0f} ms", look)
    h.check("only looking changed nothing macOS keeps", chosen() == h.before)
    time.sleep(1.5)
    h.shoot("3-looking")
    if look: h.shoot("3-desktop", look)
    h.move(mid, band["y"] - 300, 10)
    gone, ms = h.until(lambda: not h.desk())
    h.check(f"moving off brought the old desktop back after {ms:.0f} ms", gone)
    h.move(mid - 260, low, 10); h.until(h.desk); time.sleep(.3)
    h.click()
    gone, ms = h.until(lambda: not h.band())
    h.check(f"a click sent the band away in {ms:.0f} ms", gone)
    kept, ms = h.until(lambda: "data/wallpapers" in json.dumps(chosen(), default=str) or chosen() != h.before, 12)
    h.check(f"macOS keeps the clicked picture after {ms:.0f} ms", kept)
    time.sleep(1)
    h.move(mid - 400, band["y"] + band["h"] - 100, 6)
    h.move(mid - 900, band["y"] + band["h"] + 400, 8)
    back, ms = h.until(h.band)
    h.check(f"resting on the bottom edge brought the band back after {ms:.0f} ms", back)
    time.sleep(.5)
    h.move(mid, band["y"] - 200, 8); time.sleep(.4)
    h.shoot("4-back")
    h.key(Z, CMD)
    same, ms = h.until(lambda: chosen() == h.before, 8)
    h.check(f"Command+Z put the old desktop back after {ms:.0f} ms", same)


if __name__ == "__main__":
    try: h = Hand(sys.argv[1], sys.argv[2])
    except Back: sys.exit("someone is at this Mac; try again when it has been left alone for two minutes")
    try: visit(h)
    except (Back, TimeoutError) as why: h.check(f"stopped: {why or 'someone is back'}", False)
    finally: h.end()
    sys.exit(1 if h.wrong else 0)
