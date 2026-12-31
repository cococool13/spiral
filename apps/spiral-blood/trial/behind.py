"""Uses the band from inside while the Mac is locked: no pointer, no keys, and a stand-in for the desktop.
<catalog> holds words.bin, shelf.bin and first/, as they ship in the app. Each state is drawn by `eyes.m` and lands in <folder>/<name>.png.

  behind.py <program> <folder> <catalog> [scene ...]
"""
import ctypes, os, re, shutil, subprocess, sys, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))


class App:
    def __init__(self, name, env={}, fresh=True, before=None):
        self.folder = os.path.join(FOLDER, name)
        if fresh: shutil.rmtree(self.folder, ignore_errors=True)
        os.makedirs(os.path.join(self.folder, "data"), exist_ok=True)
        if name != "picker":
            # Past the picker, as at every start but the first.
            done = os.path.join(FOLDER, "picker/data/spiral.json")
            if not os.path.exists(done): p = App("picker"); time.sleep(2); p.do("continue", 2); p.end()
            shutil.copy(done, os.path.join(self.folder, "data"))
        if before: before(os.path.join(self.folder, "data"))
        self.log = os.path.join(self.folder, "app.log")
        out = open(self.log, "w")
        self.began = time.time()
        self.app = subprocess.Popen([PROGRAM], stdout=out, stderr=out, env={**os.environ, "TRIAL": self.folder, "BEHIND": os.path.join(HERE, "../art/art.jpg"), "CATALOG": CATALOG, "DYLD_INSERT_LIBRARIES": EYES, **env})

    def order(self, file, what, seconds=10):
        path = os.path.join(self.folder, file)
        with open(path + "~", "w") as f: f.write(what)
        os.rename(path + "~", path)
        end = time.time() + seconds
        while os.path.exists(path):
            if self.app.poll() is not None: raise RuntimeError("Spiral ended by itself: " + open(self.log).read()[-400:])
            if time.time() > end: raise TimeoutError(what)
            time.sleep(.005)

    def do(self, what, wait=0.0): self.order("do", what); time.sleep(wait)
    def at(self, x, y): self.order("eyes", f"at {x} {y}")
    def shot(self, name): self.order("eyes", "shot " + name); shutil.move(os.path.join(self.folder, name + ".png"), os.path.join(FOLDER, name + ".png")); print("  " + name, flush=True)
    def search(self, text, least=60, most=120, seconds=6):
        """Groups asked for before the last letter, and milliseconds from it to the first picture and to a full band."""
        a = len(open(self.log).read()); self.do(f"type {least} {most} {text}")
        end = time.time() + seconds
        while time.time() < end and "laid" not in open(self.log).read()[a:].partition("typed")[2]: time.sleep(.02)
        early, _, late = open(self.log).read()[a:].partition("typed")
        ms = lambda w: int((re.findall(w + r" (\d+)", late) or [-1])[0])
        return early.count("group"), ms("first"), ms("laid")

    def desk(self): return open(os.path.join(self.folder, "desk")).read()

    def end(self):
        if self.app.poll() is None:
            try: self.do("quit"); self.app.wait(20)
            except Exception: self.app.kill()


def states():
    a = App("states")
    time.sleep(.35); a.shot("1-opening")
    time.sleep(5); a.shot("2-open")
    a.do("move"); a.do("right"); a.do("right", 3); a.shot("3-resting")
    a.do("up", .3); a.shot("4-credit"); a.do("down")
    a.do("type 90 90 misty mountains", 1.6); a.shot("5-searching"); time.sleep(4); a.shot("6-found")
    a.do("right", 2.5); start = a.desk()
    a.do("return", .8); a.shot("7-clicked")
    time.sleep(8); a.shot("8-kept"); print("   on the desktop:", a.desk(), a.desk() != start)
    a.do("reopen", 1.5); a.shot("9-again")
    a.do("back", 2.5); a.shot("10-put-back"); print("   put back:", a.desk() == start)
    a.end()


def nothing():
    a = App("nothing"); time.sleep(4)
    a.do("type 0 0 ....", 1.5); a.shot("11-nothing-found"); a.end()


def rough(name, how):
    def seed(data): shutil.copytree(os.path.join(FOLDER, "states/data/thumbs"), os.path.join(data, "thumbs")) if os.path.exists(os.path.join(FOLDER, "states/data/thumbs")) else None
    a = App(name + "-new", {"NET": how}); time.sleep(4); a.shot(f"{name}-nothing-here"); a.end()
    a = App(name, {"NET": how}, before=seed); time.sleep(3); a.shot(f"{name}-open")
    a.do("type 60 60 volcano at night", 3.5); a.shot(f"{name}-search")
    a.do("escape", 1); a.do("right", 1.5); a.do("return", 1.2); a.shot(f"{name}-clicked"); time.sleep(8); a.shot(f"{name}-kept"); a.end()


def undone(name, kept):
    """Command+Z at every moment of a keep brings back what was there before the click."""
    a = App(name); time.sleep(4); wrong = 0
    if kept: a.do("right", 1); a.do("return", 7); a.do("reopen", 1)
    was = a.desk(); assert ("wallpapers" in was) == kept
    for n, ms in enumerate((0, 30, 90, 180, 300, 450, 700, 1200, 2200)):
        a.do("right", .3 if n % 2 else .9); a.do(f"undo {ms}", ms / 1000 + 1.8)
        if a.desk() != was: wrong += 1; print("   after", ms, "ms the desktop is", a.desk())
        a.do("reopen", .4)
    time.sleep(4); assert a.desk() == was
    print("  ", wrong, "wrong of 9; still being cut:", open(a.log).read().count("being cut: true")); a.end(); assert not wrong


def undo(): undone("undo", False)
def undo_again(): undone("undo-again", True)
def offline(): rough("offline", "off")
def down(): rough("down", "down")
def slow(): rough("slow", "slow")


def shaped(name, env):
    a = App(name, env); time.sleep(.4); a.shot(name + "-opening"); time.sleep(5); a.shot(name + "-open")
    a.do("right"); a.do("right", 3); a.shot(name + "-resting")
    a.do("type 60 60 red fox in snow", 4); a.shot(name + "-search")
    a.do("right", 1.5); a.do("return", 6); a.do("reopen", 1.5); a.shot(name + "-kept"); a.end()


def calm(): shaped("calm", {"CALM": "1"})
def narrow(): shaped("narrow", {"SCREEN": "{1024, 640}"})


def look():
    a = App("look"); time.sleep(3)
    for text in ("red fox in snow", "sunflower field", "old lighthouse"): print(a.search(text)); a.shot("look-" + text.split()[0])
    a.end()


def typing():
    """What a pause while typing costs our host, and what it costs the person."""
    a = App("typing-" + os.path.basename(PROGRAM), {"NET": "ours"}); time.sleep(3); out = []
    for text in ("misty mountains", "red fox in snow", "neon city at night", "sunflower field", "old lighthouse", "whale tail", "autumn forest road", "desert dunes at sunset"):
        out.append(a.search(text, seconds=2.5)); time.sleep(.6)
    a.end()
    first = sorted(o[1] for o in out if o[1] >= 0)
    print(f"{os.path.basename(PROGRAM)}: {sum(o[0] for o in out)} groups for unfinished words; to the new pictures, median {first[len(first) // 2]} ms", out)


class Usage(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(n, ctypes.c_uint64) for n in "user system idle interrupts pageins wired resident footprint".split()] + [("rest", ctypes.c_uint64 * 40)]
class Base(ctypes.Structure): _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]
C = ctypes.CDLL("/usr/lib/libSystem.B.dylib")


def usage(pid):
    """Memory as Activity Monitor counts it, in MB, and seconds of processor time so far."""
    u, b = Usage(), Base(); C.mach_timebase_info(ctypes.byref(b)); C.proc_pid_rusage(pid, 4, ctypes.byref(u))
    return u.footprint / 1e6, (u.user + u.system) * b.numer / b.denom / 1e9


def middle(a): return sorted(a)[len(a) // 2]


def launches():
    shutil.rmtree(os.path.join(FOLDER, "launches"), ignore_errors=True); out = []
    for i in range(10):
        a = App("launches", fresh=i == 0)
        while "laid" not in open(a.log).read(): time.sleep(.002)
        out.append(round((time.time() - a.began) * 1000)); time.sleep(1); a.end()
    print("  process start to a full band drawn, ms:", out, "median", middle(out[1:]), "after the first")


def weight():
    a = App("weight"); time.sleep(4); seen, on = [], [True]
    def watch():
        while on[0]: seen.append((time.time(), usage(a.app.pid)[0])); time.sleep(.01)
    threading.Thread(target=watch, daemon=True).start()
    def part(name, since): m = [x for t, x in seen if t >= since]; print(f"  {name}: median {middle(m):.0f} MB, most {max(m):.0f} MB", flush=True)
    t = time.time(); c = usage(a.app.pid)[1]; time.sleep(8); part("open, nothing moving", t)
    print(f"  its own processor time meanwhile: {(usage(a.app.pid)[1] - c) / 8 * 100:.2f}%")
    t = time.time()
    for _ in range(8): a.do("right", 1.5)
    part("looking at eight pictures", t)
    t = time.time(); a.do("return", 6); part("a keep", t)
    t = time.time(); time.sleep(3); part("afterwards", t)
    on[0] = False; a.end()


if __name__ == "__main__":
    PROGRAM, FOLDER, CATALOG = (os.path.abspath(p) for p in sys.argv[1:4])
    os.makedirs(FOLDER, exist_ok=True)
    EYES = os.path.join(FOLDER, "eyes.dylib")
    subprocess.check_call(["clang", "-fobjc-arc", "-dynamiclib", "-framework", "AppKit", "-framework", "QuartzCore", "-framework", "Metal", "-o", EYES, os.path.join(HERE, "eyes.m")])
    for scene in sys.argv[4:]: print(scene, flush=True); globals()[scene]()
