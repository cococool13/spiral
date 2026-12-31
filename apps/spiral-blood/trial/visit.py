"""Uses Spiral's band the way a person does, with the real pointer and keys, and looks at it only from
outside: its windows, its captures and the wallpaper macOS says is chosen. Run it through smoke.sh.

  visit.py <program> <folder> [visit | motion | states | flashes | keys | weight | launches | parting | slow | edge | words | over | painting | undo | focus]

It moves the pointer, so it starts only after two minutes without anyone at the Mac, and lets go the
moment someone is back. The desktop ends as it began.
"""
import ctypes, json, os, plistlib, re, shutil, signal, subprocess, sys, threading, time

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
class Rect(ctypes.Structure): _fields_ = [(k, D) for k in "xywh"]
image_of = c(cg, "CGWindowListCreateImage", P, Rect, U, U, U)
source, copy_data = c(cg, "CGImageGetDataProvider", P, P), c(cg, "CGDataProviderCopyData", P, P)
bytes_at, length = c(cf, "CFDataGetBytePtr", P, P), c(cf, "CFDataGetLength", ctypes.c_long, P)
row, tall = c(cg, "CGImageGetBytesPerRow", ctypes.c_size_t, P), c(cg, "CGImageGetHeight", ctypes.c_size_t, P)
lib = ctypes.CDLL("/usr/lib/libSystem.B.dylib")
KEYS = {n: P.in_dll(cg, "kCGWindow" + n) for n in ("OwnerPID", "Number", "Bounds", "Layer", "Alpha")}
LOCK = "/tmp/spiral-desktop.lock"
STORE = os.path.expanduser("~/Library/Application Support/com.apple.wallpaper/Store/Index.plist")
CMD, ESC, RETURN, LEFT, RIGHT, UP, Z, Q = 1 << 20, 53, 36, 123, 124, 126, 6, 12


class Back(Exception): "Someone is at the Mac."


def front():
    name = subprocess.run(["lsappinfo", "front"], capture_output=True, text=True).stdout.strip()
    said = subprocess.run(["lsappinfo", "info", "-only", "pid", name], capture_output=True, text=True).stdout
    return int((re.findall(r"\d+", said) or [0])[-1])


ax = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices")
everyone, ask, whose = c(ax, "AXUIElementCreateSystemWide", P), c(ax, "AXUIElementCopyAttributeValue", ctypes.c_int, P, P, P), c(ax, "AXUIElementGetPid", ctypes.c_int, P, P)
name_of = c(cf, "CFStringCreateWithCString", P, P, ctypes.c_char_p, U)


def typing():
    """The app that gets what is typed. The band can have the keyboard while another app stays in front."""
    all, what, got, pid = everyone(), name_of(None, b"AXFocusedUIElement", 0x08000100), P(), ctypes.c_int()
    if ask(all, what, ctypes.byref(got)) == 0 and got.value: whose(got.value, ctypes.byref(pid)); release(got.value)
    release(what); release(all)
    return pid.value


def idle():
    return int(re.search(r'"HIDIdleTime" = (\d+)', subprocess.check_output(["ioreg", "-c", "IOHIDSystem"], text=True)).group(1)) / 1e9


def locked():
    """Behind the login window there is no desktop to try anything on."""
    return plistlib.loads(subprocess.check_output(["ioreg", "-n", "Root", "-d1", "-a"])).get("IOConsoleLocked", False)


def windows(pid=None):
    """What the app, or every app, has on screen, front first."""
    out, all = [], windows_of(1, 0)
    for i in range(count(all)):
        d, r = at(all, i), (D * 4)()
        rect_of(value(d, KEYS["Bounds"]), r)
        n = {}
        for k in ("OwnerPID", "Number", "Layer"):
            v = ctypes.c_int64(); number(value(d, KEYS[k]), 4, ctypes.byref(v)); n[k] = v.value
        if pid in (None, n["OwnerPID"]): out.append(dict(id=n["Number"], layer=n["Layer"], x=r[0], y=r[1], w=r[2], h=r[3]))
    release(all)
    return out


def pixels(x, y, w, h, window=0):
    """What is on screen there, or in one window alone, as BGRA. About 10 ms."""
    image = image_of(Rect(x, y, w, h), 8 if window else 1, window, 16)
    if not image: return b""
    data = copy_data(source(image)); out = ctypes.string_at(bytes_at(data), length(data)); wide = row(image)
    release(data); release(image)
    return b"".join(out[i * wide:i * wide + int(w) * 4] for i in range(int(h)))


def chosen():
    """The wallpaper macOS keeps, without when it was last touched."""
    def plain(v):
        if isinstance(v, dict): return {k: plain(x) for k, x in v.items() if k not in ("LastSet", "LastUse")}
        if isinstance(v, list): return [plain(x) for x in v]
        if isinstance(v, bytes) and v[:6] == b"bplist": return plain(plistlib.loads(v))
        return v
    with open(STORE, "rb") as f: return plain(plistlib.load(f))


def picture():
    """The picture in front as macOS names it."""
    return subprocess.run(["osascript", "-l", "JavaScript", "-e", "ObjC.import('AppKit'); $.NSWorkspace.sharedWorkspace.desktopImageURLForScreen($.NSScreen.mainScreen).path.js"], capture_output=True, text=True).stdout.strip()



class Hand:
    def __init__(self, program, folder, env={}):
        if idle() < 120: raise Back()
        if locked(): sys.exit("this Mac is locked")
        self.theirs = front()
        os.mkdir(LOCK)
        self.folder, self.last, self.sent, self.wrong = folder, None, time.time(), []
        self.painted = False
        self.home, self.before, self.plain = self.pointer(), chosen(), picture()
        subprocess.run(["cp", STORE, os.path.join(folder, "before.plist")])
        if "/spiral-blood/" in self.plain: os.rmdir(LOCK); sys.exit("the desktop still shows a test picture")
        self.log = open(os.path.join(folder, "app.log"), "a")
        self.began = time.time()
        self.app = subprocess.Popen([program], env={**os.environ, "TRIAL": folder, **env}, stdout=self.log, stderr=self.log)

    def pointer(self):
        e = new_event(None); p = location(e); release(e); return p.x, p.y

    def mine(self):
        """Stops at the first sign of the person."""
        if self.last:
            # A move just sent takes a moment to arrive.
            for _ in range(20):
                p = self.pointer(); off = max(abs(a - b) for a, b in zip(p, self.last))
                if off <= 3: break
                time.sleep(.005)
            else: raise Back()
        if self.app.poll() is not None: raise RuntimeError("Spiral ended by itself; see app.log")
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

    def ours(self):
        """Keys go to whoever has the keyboard, so the band has to."""
        self.mine()
        if not self.band() or typing() != self.app.pid: raise RuntimeError(f"the band has no keyboard, {typing()} has it")

    def click(self, on=None):
        """On the band, or on another window of Spiral's that lies on top there."""
        self.mine(); on = on or self.band(); x, y = self.pointer()
        top = next(w for w in windows() if w["x"] <= x < w["x"] + w["w"] and w["y"] <= y < w["y"] + w["h"] and w["layer"] < 1000)
        if not on: raise RuntimeError(f"the band has gone, {front()} is in front")
        if top["id"] != on["id"]: raise RuntimeError(f"{'its own window' if top in windows(self.app.pid) else 'another app'} lies over it: {top}")
        for kind in (1, 2): self.send(mouse_event(None, kind, Point(*self.last), 0)); time.sleep(.03)

    def wheel(self, by, exact=True):
        self.mine(); self.send(wheel_event(None, 0 if exact else 1, 2, 0 if exact else by, by if exact else 0, 0))

    def key(self, code, flags=0, text=None):
        self.ours()
        for down in (True, False):
            e = key_event(None, code, down); set_flags(e, flags)
            if text: b = text.encode("utf-16-le"); set_text(e, len(b) // 2, b)
            self.send(e); time.sleep(.004)

    def type(self, text, gap=.09):
        for ch in text: self.key(0, text=ch); time.sleep(gap)

    def band(self): return next((w for w in windows(self.app.pid) if w["layer"] == 3 and w["h"] > 100), None)
    def parting(self): return next((w for w in windows(self.app.pid) if w["layer"] == 3 and w["h"] < 100), None)
    def desk(self):
        """The window the desktop is drawn on, when it shows anything."""
        w = next((w for w in windows(self.app.pid) if w["layer"] < 0), None)
        return w if w and any(pixels(w["x"] + w["w"] // 2, w["y"] + w["h"] // 2, 8, 8, w["id"])[3::4]) else None
    def big(self): return next((w for w in windows(self.app.pid) if w["layer"] == 0 and w["h"] >= 300), None)

    def rest(self, x, y, band):
        """How long resting on the picture at x, or just right of it, takes to change the desktop, and in how many looks."""
        d = next(w for w in windows(self.app.pid) if w["layer"] < 0)
        spot = (d["x"] + 200, d["y"] + 200, 64, 1, d["id"])
        # Not on the gap between two, and not while the last one still fades in.
        while not all(a > 200 for a in pixels(x - 12, y, 24, 1, band["id"])[3::4]): x += 12
        still = pixels(*spot)
        while time.sleep(.2) or still != (still := pixels(*spot)): self.mine()
        self.move(x, y, 6, .004); began = time.time(); n = 1
        while pixels(*spot) == still and time.time() - began < 1: n += 1
        return (time.time() - began) * 1000, n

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
            if not self.same() and self.app.poll() is None: self.quietly(Z); self.wait_plain()
            if self.app.poll() is None: self.quietly(Q)
            try: self.app.wait(14)
            except subprocess.TimeoutExpired: self.app.send_signal(signal.SIGKILL); self.check("it quit when told", False)
            if self.last and max(abs(a - b) for a, b in zip(self.pointer(), self.last)) <= 3:
                e = mouse_event(None, 5, Point(*self.home), 0); post(1, e); release(e)
            if not self.check("the wallpaper is as it was", self.same()):
                # Whatever went wrong, the person's own choice comes back as macOS kept it, read by an
                # agent that is held still first so that it cannot write over it.
                shutil.copy(os.path.join(self.folder, "before.plist"), STORE + ".new")
                subprocess.run(["killall", "-STOP", "WallpaperAgent"])
                try: os.rename(STORE + ".new", STORE)
                finally: subprocess.run(["killall", "-KILL", "WallpaperAgent"])
                time.sleep(3); self.check(f"the visit put back {self.plain} itself", self.same())
            if self.painted: self.check("no painting is left", no_painting(self.folder))
        finally: os.rmdir(LOCK)

    def same(self): return chosen() == self.before

    def quietly(self, code):
        for down in (True, False):
            e = key_event(None, code, down); set_flags(e, CMD); post_to(self.app.pid, e); release(e)

    def wait_plain(self):
        t = time.time()
        while not self.same() and time.time() - t < 8: time.sleep(.1)


def visit(h):
    band, ms = h.until(h.band, 10)
    if not h.check(f"the band came {(time.time() - h.began) * 1000:.0f} ms after launch", band): return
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
    kept, ms = h.until(lambda: f"{h.folder}/data/wallpapers/" in str(chosen()), 12)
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
    h.key(19, CMD, "2")
    try: h.check("Resume opened, read a resume, and Settings after it", h.app.wait(20) == 0)
    except subprocess.TimeoutExpired: h.check("Resume opened", False)


def film(h, seconds, *box):
    """What is on screen in a box, as often as it can be read, with the moment of each."""
    out, t = [], time.time()
    while time.time() - t < seconds: out.append((time.time(), pixels(*box)))
    return out


def shift(a, b, most):
    """How many points row `b` has moved left of row `a`, and how unlike they are there."""
    n = len(a) // 4; at = range(most, n - most, max((n - 2 * most) // 160, 1))
    return min((sum(abs(a[4 * (x + s) + 1] - b[4 * x + 1]) for x in at) / len(at), abs(s), s) for s in range(-most, most + 1))


def motion(h):
    """The band while a wheel, then its end, moves it: how evenly, and whether a frame is lost."""
    band, _ = h.until(h.band, 10); h.where = band; time.sleep(1.5)
    mid, y = band["x"] + band["w"] / 2, band["y"] + band["h"] - 14 - 84
    h.move(mid, band["y"] - 200); h.move(mid, y, 10); time.sleep(1.2)
    end = band["x"] + band["w"] - 40
    h.move(end, y, 20, .004); time.sleep(.6)
    rows = film(h, 3, band["x"] + 400, y - 40, 1600, 1)
    moved = [(b[0] - a[0], *shift(a[1], b[1], 60)) for a, b in zip(rows, rows[1:])]
    speeds = [m[3] / m[0] for m in moved if m[1] < 12]
    typical = sorted(speeds)[len(speeds) // 2]
    still = max((sum(m[0] for m in moved[i:j]) for i in range(len(moved)) for j in range(i, min(i + 9, len(moved))) if all(m[3] == 0 for m in moved[i:j])), default=0)
    h.check(f"gliding at {typical:.0f} points a second over {len(rows)} looks; longest it stood still {still * 1000:.0f} ms", typical > 300 and still < .03)
    h.move(mid, y, 10); time.sleep(1)
    print("memory", subprocess.run(["footprint", str(h.app.pid)], capture_output=True, text=True).stdout.split("Footprint: ")[-1][:24])
    h.move(mid, band["y"] - 300, 6); h.until(lambda: not h.desk()); time.sleep(.3)
    box = (band["x"], y - 30, band["w"], 1)
    for word in ("bird", "sea", "snow"):
        for ch in word:
            was = pixels(*box); t = time.time(); h.key(0, text=ch)
            while pixels(*box) == was and time.time() - t < 1: pass
            print(f"letter {ch}: new pictures after {(time.time() - t) * 1000:.0f} ms"); time.sleep(.5)
        h.key(ESC); time.sleep(.5)
    times = []
    for i in range(6):
        times.append(h.rest(mid - 1300 + i * 430, y, band)[0]); time.sleep(.5)
    print("rest to a new desktop, ms:", *(f"{x:.0f}" for x in times))
    with open(os.path.join(h.folder, "memory.txt"), "w") as f: subprocess.run(["vmmap", "-summary", str(h.app.pid)], stdout=f, stderr=f)


def states(h):
    """Captures of what a person may meet."""
    band, _ = h.until(h.band, 10); h.where = band; time.sleep(1.5)
    mid, y = band["x"] + band["w"] / 2, band["y"] + band["h"] - 14 - 84
    h.shoot("opened")
    h.move(mid, band["y"] - 200); h.move(mid - 200, y, 12); time.sleep(1.2)
    h.shoot("browsing"); h.move(mid, band["y"] - 300, 6); time.sleep(.4)
    for name, words in (("search", "calm sea"), ("nothing", "zxcv qwpo"), ("light", "white snow"), ("dark", "night sky")):
        h.type(words, .05); time.sleep(1.8)
        if name in ("light", "dark"): h.move(mid - 500, y, 8); time.sleep(1.5)
        h.shoot(name)
        h.move(mid, band["y"] - 300, 6); h.key(ESC); time.sleep(.6)
    h.key(ESC); time.sleep(.8)
    h.check("Escape on an empty search hides the band", not h.band())


def flashes(h):
    """The desktop frame by frame: look, click, and the band leaving."""
    band, _ = h.until(h.band, 10); h.where = band; time.sleep(1.5)
    mid, y = band["x"] + band["w"] / 2, band["y"] + band["h"] - 14 - 84
    h.move(mid, band["y"] - 200); time.sleep(.3)
    d = next(w for w in windows(h.app.pid) if w["layer"] < 0)
    box = (d["x"] + 40, d["y"] + d["h"] - 200, 240, 150)
    h.move(mid - 200, y, 8, .004)
    frames = film(h, 1.6, *box); h.click(); frames += film(h, 6, *box)
    light = [sum(f[1::4]) / (len(f) // 4) for _, f in frames]
    jumps = [(round(frames[i][0] - frames[0][0], 2), round(light[i - 1]), round(light[i]), round(light[i + 1])) for i in range(1, len(light) - 1)
             if abs(light[i] - light[i - 1]) > 6 and abs(light[i] - light[i + 1]) > 6 and (light[i] - light[i - 1]) * (light[i] - light[i + 1]) > 0]
    h.check(f"no flash in {len(frames)} frames from look to kept {jumps}", not jumps)
    step = max(len(frames) // 48, 1)
    raw = b"".join(f for _, f in frames[::step][:48])
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", "240x150", "-i", "-", "-vf", "tile=8x6", "-frames:v", "1", os.path.join(h.folder, "frames.png")], input=raw)
    h.where = band
    h.shoot("after-click"); h.check("macOS keeps the clicked picture", f"{h.folder}/data/wallpapers/" in str(chosen()))
    h.move(mid - 900, band["y"] + band["h"] - 40, 6); h.move(mid - 900, band["y"] + band["h"] + 400, 6)
    back, ms = h.until(h.band); h.check(f"the edge brought the band back after {ms:.0f} ms", back)
    h.move(mid, band["y"] - 200, 8); h.key(Z, CMD); same, ms = h.until(h.same, 8)
    h.check(f"Command+Z put the old desktop back after {ms:.0f} ms", same)
    print("memory now %.0f MB, at most ever %.0f, a click and all" % footprint(h.app.pid))


def low(h):
    """The band, its middle and the height of its pictures."""
    band, _ = h.until(h.band, 10); h.where = band; time.sleep(1.5)
    return band, band["x"] + band["w"] / 2, band["y"] + band["h"] - 14 - 84


def pick(h, x, y, band):
    """Rests on a picture and clicks it."""
    h.move(x, band["y"] - 200); time.sleep(.3)
    while not all(a > 200 for a in pixels(x - 12, y, 24, 1, band["id"])[3::4]): x += 12
    h.move(x, y, 8, .004); h.until(h.desk); time.sleep(.2); h.click()


def kept(h): return sorted(set(re.findall(re.escape(h.folder) + r"/data/wallpapers/[^'\"\\\s]+heic", str(chosen()))))


def parting(h):
    """What stays after a click, for how long, and that it leaves the keyboard alone."""
    band, mid, y = low(h); was = h.theirs
    pick(h, mid - 200, y, band)
    came, ms = h.until(h.parting); at = time.time(); h.check(f"the way back is there {ms:.0f} ms after the click", came)
    h.until(lambda: not h.band()); time.sleep(.4)
    h.move(mid, band["y"] - 300, 8); h.shoot("parting")
    h.check(f"the app in front has the keyboard again ({front()}, it was {was})", front() != h.app.pid)
    h.until(lambda: not h.parting(), 9); stayed = time.time() - at; h.check(f"it left by itself after {stayed:.1f} s", 4.8 < stayed < 6.5)
    h.move(mid - 900, band["y"] + band["h"] + 400, 6); back, _ = h.until(h.band); h.check("the edge brings the band back", back)
    time.sleep(.5); pick(h, mid + 300, y, band); p, _ = h.until(h.parting)
    h.until(lambda: len(kept(h)) and not h.band(), 8); time.sleep(.3); p = h.parting()
    h.move(p["x"] + p["w"] / 2, p["y"] + 18, 8); time.sleep(7); h.check("it stays while pointed at", h.parting())
    h.move(p["x"] + 40, p["y"] + 18, 4); h.click(p)
    time.sleep(.3); left = kept(h); h.until(lambda: kept(h) != left or h.same(), 3)
    gone, _ = h.until(lambda: not h.parting(), 2); h.check("Put back sends it away", gone)
    # The first picture is one step before the second.
    h.move(mid - 900, band["y"] + band["h"] + 400, 6); h.until(h.band); time.sleep(.4); h.move(mid, band["y"] - 200, 6)
    h.check("and undid one click", not h.same()); h.key(Z, CMD); ok, _ = h.until(h.same, 8); h.check("Command+Z undoes the other", ok)


def no_painting(folder):
    """Takes a painting that a visit left hanging down the way Spiral does, login item and all."""
    if subprocess.run(["pgrep", "-x", "Spiral Live"], capture_output=True).returncode: return True
    live = os.path.join(folder, "data/live"); os.makedirs(live, exist_ok=True)
    with open(os.path.join(live, "job.json"), "w") as f: json.dump(dict(keepAfterRestart=False, mode="off", seq=int(time.time() * 1000) + 60000, v=1), f)
    subprocess.run(["notifyutil", "-p", "app.spiral.wallpaper.live.job"])
    for _ in range(50):
        if subprocess.run(["pgrep", "-x", "Spiral Live"], capture_output=True).returncode: return True
        time.sleep(.1)
    return False


def painting(h):
    """`APP=<Spiral.app>`: the living painting goes up, makes way for a picture, and comes down, with nothing between."""
    band, mid, y = low(h); spot = (band["x"] + 40, band["y"] + 300, 240, 150)
    def live(): return int((subprocess.run(["pgrep", "-x", "Spiral Live"], capture_output=True, text=True).stdout.split() or [0])[0])
    def up():
        pid = live(); w = next((w for w in windows(pid) if w["layer"] < 0), None) if pid else None
        return w if w and all(a > 250 for a in pixels(w["x"] + 400, w["y"] + 400, 64, 1, w["id"])[3::4]) else None
    def again(): h.move(mid - 900, band["y"] + band["h"] - 40, 4); h.move(mid - 900, band["y"] + band["h"] + 400, 6); h.until(h.band); time.sleep(.6); h.move(mid, band["y"] - 200, 6)
    def hang():
        h.move(mid + 62, band["y"] + band["h"] - 232, 6); h.click()
        there = h.until(up, 8); h.until(lambda: not h.band()); time.sleep(.3)
        return there
    if live(): sys.exit("Spiral Live runs already")
    h.painted = True
    h.move(mid, band["y"] - 200); h.shoot("glass")
    w, ms = hang(); h.check(f"one click hung the painting after {ms:.0f} ms", w)
    if not w: return
    time.sleep(1); h.shoot("painting", w); h.check("macOS keeps the old wallpaper", h.same())
    again(); h.shoot("glass-painted")
    h.move(mid - 200, y, 8, .004); h.until(h.desk); time.sleep(.5)
    before = time.time(); h.click(); frames = film(h, 5, *spot); names = kept(h)
    h.check("a picture was kept instead, and the painting is down", names and not up())
    light = [sum(f[1::4]) / (len(f) // 4) for _, f in frames]
    jumps = [(round(frames[i][0] - before, 2), round(light[i - 1]), round(light[i])) for i in range(1, len(light) - 1) if abs(light[i] - light[i - 1]) > 6]
    h.check(f"no flash in {len(frames)} frames of it {jumps}", not jumps)
    again(); h.key(Z, CMD); ok, ms = h.until(h.same, 8); h.check(f"Command+Z put the old desktop back after {ms:.0f} ms", ok)
    time.sleep(.8); h.shoot("glass-after")
    w, ms = hang(); h.check(f"it hung again after {ms:.0f} ms", w)
    again(); h.key(Z, CMD); gone, ms = h.until(lambda: not live(), 8); h.check(f"Command+Z took it down after {ms:.0f} ms", gone)
    h.check("and the old wallpaper is there", h.same())


def undo(h):
    """How long after Command+Z the old wallpaper is really on the screen. For one of Apple's moving ones the glass stays a second (`DRAWN_NS`) and fades."""
    band, mid, y = low(h); spot = (band["x"] + 40, band["y"] + 60, 200, 1); plain = pixels(*spot)
    for i in range(3):
        pick(h, mid - 200 + i * 300, y, band); h.until(lambda: kept(h) and not h.band(), 8); time.sleep(2.5)
        h.move(mid - 900, band["y"] + band["h"] - 40, 4); h.move(mid - 900, band["y"] + band["h"] + 400, 6); h.until(h.band); time.sleep(.6); h.move(mid, band["y"] - 200, 6); time.sleep(.3)
        if pixels(*spot) == plain: h.check("the kept picture is on the screen", False)
        h.key(Z, CMD); t = time.time(); looks = []
        while time.time() - t < 6 and (now := pixels(*spot)) != plain:
            if not looks or looks[-1][1] != now: looks.append((round((time.time() - t) * 1000), now))
            h.mine(); time.sleep(.004)
        took = (time.time() - t) * 1000
        h.check(f"the old wallpaper was drawn {took:.0f} ms after Command+Z; it changed at {[l[0] for l in looks][:12]}", took < 1600); time.sleep(.8)


def focus(h):
    """Who has the keyboard after the band leaves: by a click, by Escape, and by Escape once more."""
    def after(name):
        h.until(lambda: not h.band()); t = time.time(); seen = []
        while time.time() - t < 3:
            f = front()
            if not seen or seen[-1][1] != f: seen.append((round((time.time() - t) * 1000), f))
            time.sleep(.02)
        h.check(f"after {name} the app from before has the keyboard {[(ms, 'Spiral' if p == h.app.pid else p) for ms, p in seen]}", seen[-1][1] == h.theirs and typing() != h.app.pid)
    def again(): h.move(mid, band["y"] - 300, 4); h.move(mid - 900, band["y"] + band["h"] - 40, 4); h.move(mid - 900, band["y"] + band["h"] + 400, 6); h.until(h.band); time.sleep(.6); h.move(mid, band["y"] - 300, 6)
    band, mid, y = low(h); h.move(mid, band["y"] - 300); h.key(ESC); after("Escape")
    again(); pick(h, mid - 200, y, band); after("a click")
    again(); h.key(Z, CMD); h.until(h.same, 8); h.key(ESC); after("Put back and Escape")


def slow(h):
    """`NET=slow`: a click on a picture only a small copy of is here, and the band back before the rest is."""
    band, mid, y = low(h); pick(h, mid - 200, y, band); at = time.time()
    h.until(lambda: not h.band()); h.move(mid - 900, band["y"] + band["h"] + 400, 6)
    h.until(h.band, 3); h.move(mid, band["y"] - 300, 8)
    small, _ = h.until(lambda: kept(h), 9); print(f"small copy kept {time.time() - at:.1f} s after the click, on the desktop meanwhile: {bool(h.desk())}")
    h.check("the click was not lost", small)
    d = next(w for w in windows(h.app.pid) if w["layer"] < 0)
    frames = film(h, 9, d["x"] + 40, d["y"] + 300, 240, 150)
    sharp = kept(h); h.check(f"the sharp copy took its place: {[p[-40:] for p in small]} to {[p[-40:] for p in sharp]}", sharp and sharp != small)
    light = [sum(f[1::4]) / (len(f) // 4) for _, f in frames]
    h.check(f"no flash in {len(frames)} frames, light {min(light):.0f} to {max(light):.0f}", max(light) - min(light) < 6)
    h.ours(); h.key(Z, CMD); ok, _ = h.until(h.same, 8); h.check("one Command+Z undoes it all", ok)


COVER = """ObjC.import('AppKit'); const app = $.NSApplication.sharedApplication; app.setActivationPolicy(1);
const w = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer($.NSScreen.mainScreen.visibleFrame, 0, 2, false);
w.backgroundColor = $.NSColor.whiteColor; w.orderFrontRegardless; app.run"""


def over(h):
    """A window of another app over the whole desktop: resting shows the picture over it, passing by does not."""
    band, mid, y = low(h); cover = subprocess.Popen(["osascript", "-l", "JavaScript", "-e", COVER])
    try:
        spot = (mid - 100, band["y"] - 400, 200, 1); white = lambda: min(pixels(*spot)) > 250
        shown, _ = h.until(white, 6); h.check("another app's window hides the desktop", shown)
        h.move(mid - 1200, band["y"] - 200); h.move(mid - 1200, y, 4)
        still = True
        for i in range(24): h.move(mid - 1200 + i * 60, y, 3); still = still and white()
        h.check("passing over pictures raises none", still)
        h.move(mid + 260, y, 4); up, ms = h.until(lambda: not white()); h.check(f"resting raises it after {ms:.0f} ms", up)
        time.sleep(.6); subprocess.run(["screencapture", "-x", os.path.join(h.folder, "over.png")]); d = h.band()
        h.check("the band stays on top", d and any(w["id"] == d["id"] for w in windows()[:12]))
        h.move(mid, band["y"] - 300, 6); back, ms = h.until(white); h.check(f"moving off gives the window back in {ms:.0f} ms", back)
        h.move(mid + 260, y, 6); h.until(lambda: not white()); time.sleep(.4); h.click()
        back, ms = h.until(white); h.check(f"so does a click, in {ms:.0f} ms", back)
        time.sleep(1.5); h.check("and it stays", white())
    finally: cover.kill()


def edge(h):
    """Escape and Command+Z's band with the pointer still at the bottom edge."""
    band, mid, y = low(h); bottom = band["y"] + band["h"] + 400
    h.move(mid, bottom, 8); time.sleep(.3); h.key(ESC); gone, _ = h.until(lambda: not h.band()); h.check("Escape hides the band", gone)
    back, _ = h.until(h.band, 3); h.check("it stays away while the pointer stays at the edge", not back)
    h.move(mid, band["y"] - 200, 6); time.sleep(.4); h.move(mid, bottom, 6)
    back, ms = h.until(h.band, 3); h.check(f"it comes back {ms:.0f} ms after the pointer has left and returned", back)


def words(h):
    """`NET=off` or `down`: what a search says that has nothing to show, over the last pictures."""
    band, mid, y = low(h); h.move(mid, band["y"] - 300); h.shoot("before"); row = pixels(band["x"], y, band["w"], 1)
    for name, text in (("nothing", "zxcv qwpo"), ("away", "steam locomotive")):
        h.type(text, .04); time.sleep(2); h.shoot(name); h.check(f"the last pictures stay for {text}", pixels(band["x"], y, band["w"], 1) == row)
        h.key(ESC); time.sleep(.8)
    asked = [l for l in open(os.path.join(h.folder, "data/activity.jsonl"))] if os.path.exists(os.path.join(h.folder, "data/activity.jsonl")) else []
    print("requests in all:", len(asked))


def footprint(pid):
    """Private memory now and at its most ever, in MB, as Activity Monitor counts it."""
    b = (ctypes.c_uint64 * 60)(); lib.proc_pid_rusage(pid, 4, b); return b[9] / 1048576, b[30] / 1048576


def weight(h):
    """Memory every 2 ms from launch on, and how long each of 28 rests takes to change the desktop. A
    second run on the same folder has the large copies here. It goes round twice, because only six of the
    largest are kept."""
    rows, going = [], [True]
    def watch():
        while going[0]: rows.append((time.time(), footprint(h.app.pid)[0])); time.sleep(.002)
    threading.Thread(target=watch, daemon=True).start()
    def most(name, since):
        mine = sorted(m for t, m in rows if t >= since)
        print(f"{name}: {mine[len(mine) // 2]:.0f} MB, at most {mine[-1]:.0f}"); return time.time()
    band, _ = h.until(h.band, 10); h.where = band; time.sleep(3)
    t = most("opening", h.began); time.sleep(2); t = most("open", t)
    mid, y = band["x"] + band["w"] / 2, band["y"] + band["h"] - 14 - 84
    h.move(mid, band["y"] - 200); time.sleep(.1)
    times, looks = [], []
    for i in (list(range(7)) + list(range(6, -1, -1))) * 2:
        x = mid - 1290 + i * 430 + (0 if len(times) % 14 < 7 else -430 if i else 430)
        ms, n = h.rest(x, y, band); times.append(ms); looks.append(ms / n); time.sleep(.5)
    h.shoot("weight"); print("front", front() == h.app.pid, "band", bool(h.band()), [w for w in windows(h.app.pid)])
    t = most("looking", t)
    print("rest to a new desktop, ms:", *(f"{x:.0f}" for x in times), f"(seen every {sum(looks) / len(looks):.0f})")
    h.move(mid, band["y"] - 300, 6); time.sleep(3); most("after", time.time() - 1); going[0] = False
    print(f"at most ever {footprint(h.app.pid)[1]:.0f} MB")


def keys(h):
    """The same visit without the pointer, and what VoiceOver is given to read."""
    band, _ = h.until(h.band, 10); h.where = band; time.sleep(1.5)
    h.move(band["x"] + band["w"] / 2, band["y"] - 300); time.sleep(.2)
    h.key(RIGHT); time.sleep(.3); h.key(RIGHT)
    look, ms = h.until(h.desk); h.check(f"arrows show a picture on the desktop after {ms:.0f} ms", look)
    time.sleep(.6); h.key(UP); time.sleep(.3); h.shoot("keys")
    said = subprocess.run(["osascript", "-e", f'tell application "System Events" to tell (first process whose unix id is {h.app.pid}) to get {{role, description, title}} of every UI element of every window'], capture_output=True, text=True)
    print("read aloud:", (said.stdout or said.stderr).strip()[:900])
    h.key(125); time.sleep(.2); h.key(RETURN)
    gone, ms = h.until(lambda: not h.band()); h.check(f"Return sent the band away in {ms:.0f} ms", gone)
    kept, ms = h.until(lambda: f"{h.folder}/data/wallpapers/" in str(chosen()), 14); h.check(f"macOS keeps it after {ms:.0f} ms", kept)


def opening(h):
    """Who is in front while the band comes, and whether it stays."""
    last, t = None, time.time()
    while time.time() - t < 5:
        b = h.band()
        now = (front(), bool(b), bool(b and any(pixels(b["x"] + b["w"] // 2 - 400, b["y"] + b["h"] - 100, 800, 1, b["id"])[3::4])))
        if now != last: print(f"{(time.time() - h.began) * 1000:.0f} ms: in front {now[0]}{' (Spiral)' if now[0] == h.app.pid else ''}, band {now[1]}, pictures {now[2]}"); last = now
        h.mine(); time.sleep(.02)
    h.check("the band and its pictures stay", now[2])


def launches(h):
    """From launch to the band's first pictures, eight times; the first only warms the disk cache."""
    ways = []
    for i in range(8):
        if i:
            h.quietly(Q); h.app.wait(10); time.sleep(.3); start = time.time()
            h.app = subprocess.Popen([sys.argv[1]], env={**os.environ, "TRIAL": h.folder}, stdout=h.log, stderr=h.log)
        else: start = h.began
        band, _ = h.until(h.band, 10); up = time.time() - start
        spot = (band["x"] + band["w"] // 2 - 400, band["y"] + band["h"] - 100, 800, 1, band["id"])
        while not any(pixels(*spot)[3::4]) and time.time() - start < 5: pass
        ways.append((up * 1000, (time.time() - start) * 1000)); time.sleep(1.2)
    print("ms to the window, to its first pictures:", *(f"{a:.0f}/{b:.0f}" for a, b in ways[1:]))
    time.sleep(6)
    print("memory at rest", subprocess.run(["footprint", str(h.app.pid)], capture_output=True, text=True).stdout.split("Footprint: ")[-1][:24])


if __name__ == "__main__":
    try: h = Hand(sys.argv[1], sys.argv[2])
    except Back: sys.exit("someone is at this Mac; try again when it has been left alone for two minutes")
    try: globals()[sys.argv[3] if len(sys.argv) > 3 else "visit"](h)
    except (Back, TimeoutError, RuntimeError) as why: h.check(f"stopped: {str(why) or 'someone is back'}", False)
    finally: h.end()
    sys.exit(1 if h.wrong else 0)
