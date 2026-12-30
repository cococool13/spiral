"""Builds the paintings the sun lights, from museums' 3D scans of their paint.

    uv run --with numpy,opencv-python-headless,moderngl,DracoPy,etcpak catalog/relief.py [ID ...] [--look]

Writes build/sun/ID/{paint,relief}.dds and card.json. Downloads are kept in build/scans; delete it when done.
paint.dds is the museum's photograph. relief.dds is the scan: R,G the surface normal (x right, y down), B the height.
"""
import hashlib, io, json, os, struct, sys, urllib.request
import cv2, DracoPy, etcpak, moderngl, numpy as np

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../build")
AGENT = {"User-Agent": "curl/8"}
CC0 = "https://creativecommons.org/publicdomain/zero/1.0/"
MET = "Open Access works are made available under a Creative Commons Zero (CC0) license."
CMA = "CC0 Content may be used free-of-charge for both commercial and non-commercial purposes without the prior consent or permission of CMA"
MIA = "CC0 Public Domain. Credit is not mandatory. Commercial use is allowed."
OBJAVERSE = "https://huggingface.co/datasets/allenai/objaverse/resolve/main/glbs/"

# focus: the point a crop keeps, from the left and the top. trim: bare canvas and frame to leave out,
# as left, top, right, bottom. wide: how many pixels across the scan really has.
PAINTINGS = {
    "wheat-field": dict(
        title="Wheat Field with Cypresses", by="Vincent van Gogh", year="1889", museum="The Metropolitan Museum of Art",
        page="https://www.metmuseum.org/art/collection/search/436535", terms="https://www.metmuseum.org/policies/terms-and-conditions", words=MET,
        scan="https://api.vntana.com/assets/products/572bf39c-eeac-47f7-9046-ac80d5b273d4/organizations/The-Metropolitan-Museum-of-Art/clients/masters/dde06032-9b26-4eec-b1b0-83848740e92e.glb",
        photo="https://upload.wikimedia.org/wikipedia/commons/0/0b/Wheat_Field_with_Cypresses_MET_DT1567.jpg",
        focus=(0.60, 0.62), wide=2048, trim=(0.026, 0.016, 0.016, 0.016)),
    "olive-trees": dict(
        title="Olive Trees", by="Vincent van Gogh", year="1889", museum="Minneapolis Institute of Art",
        page="https://sketchfab.com/3d-models/vincent-van-goghs-olive-trees-0a4e3af44632467f901c23fd140fedc2", terms="https://collections.artsmia.org/info/open-access", words=MIA,
        scan=OBJAVERSE + "000-011/0a4e3af44632467f901c23fd140fedc2.glb", photo="https://0.api.artsmia.org/full/1218.jpg",
        focus=(0.50, 0.45), wide=1280, trim=(0.022, 0.018, 0.022, 0.022)),
    "sainte-victoire": dict(
        title="Mount Sainte-Victoire", by="Paul Cézanne", year="c. 1904", museum="The Cleveland Museum of Art",
        page="https://clevelandart.org/art/1958.21", terms="https://www.clevelandart.org/terms-and-conditions", words=CMA,
        scan="https://3d.clevelandart.org/1958.21/mobile/1958.21.glb", photo="https://openaccess-cdn.clevelandart.org/1958.21/1958.21_print.jpg",
        focus=(0.55, 0.35), wide=1280, trim=(0.012, 0.012, 0.012, 0.012)),
    "two-poplars": dict(
        title="Two Poplars in the Alpilles near Saint-Rémy", by="Vincent van Gogh", year="1889", museum="The Cleveland Museum of Art",
        page="https://clevelandart.org/art/1958.32", terms="https://www.clevelandart.org/terms-and-conditions", words=CMA,
        scan="https://3d.clevelandart.org/1958.32/mobile/1958.32.glb", photo="https://openaccess-cdn.clevelandart.org/1958.32/1958.32_print.jpg",
        focus=(0.50, 0.45), wide=1408, trim=(0.02, 0.015, 0.02, 0.02)),
}


def fetch(url):
    at = os.path.join(HERE, "scans", hashlib.sha1(url.encode()).hexdigest()[:12] + os.path.splitext(url)[1])
    if not os.path.exists(at):
        os.makedirs(os.path.dirname(at), exist_ok=True)
        with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=300) as r, open(at + ".part", "wb") as f:
            while b := r.read(1 << 20): f.write(b)
        os.rename(at + ".part", at)
    return at


def parts(path):
    """Every drawn piece of a GLB in one space: points, normals, uv, triangles, colour picture, normal picture."""
    raw = open(path, "rb").read(); n = struct.unpack("<I", raw[12:16])[0]
    g = json.loads(raw[20:20 + n]); blob = memoryview(raw)[28 + n:]
    view = lambda i: blob[g["bufferViews"][i].get("byteOffset", 0):][:g["bufferViews"][i]["byteLength"]]
    kinds = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}; sizes = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    def read(i):
        a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; t = np.dtype(kinds[a["componentType"]]); k = sizes[a["type"]]
        step = v.get("byteStride", t.itemsize * k); data = view(a["bufferView"])[a.get("byteOffset", 0):]
        return np.ndarray((a["count"], k), t, data, strides=(step, t.itemsize)).copy()
    def picture(t):
        if t is None: return None
        return cv2.imdecode(np.frombuffer(view(g["images"][g["textures"][t["index"]]["source"]]["bufferView"]), np.uint8), cv2.IMREAD_COLOR)[..., ::-1]
    seen = {}; out = []
    def material(i):
        if i not in seen:
            m = g["materials"][i]; seen[i] = picture(m.get("pbrMetallicRoughness", {}).get("baseColorTexture")), picture(m.get("normalTexture"))
        return seen[i]
    def matrix(node):
        if "matrix" in node: return np.array(node["matrix"]).reshape(4, 4).T
        m = np.eye(4); x, y, z, w = node.get("rotation", (0, 0, 0, 1))
        m[:3, :3] = np.array([[1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)], [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)], [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)]]) * node.get("scale", (1, 1, 1))
        m[:3, 3] = node.get("translation", (0, 0, 0)); return m
    def walk(i, above):
        node = g["nodes"][i]; at = above @ matrix(node)
        for p in g["meshes"][node["mesh"]]["primitives"] if "mesh" in node else []:
            colour, bumps = material(p["material"])
            if colour is None: continue
            packed = p.get("extensions", {}).get("KHR_draco_mesh_compression")
            if packed:
                d = DracoPy.decode(bytes(view(packed["bufferView"]))); ids = packed["attributes"]
                pos, nrm, uv = (d.get_attribute_by_unique_id(ids[k])["data"] for k in ("POSITION", "NORMAL", "TEXCOORD_0")); tri = d.faces
                a = g["accessors"][p["attributes"]["TEXCOORD_0"]]
                if a.get("normalized"): uv = uv / np.iinfo(kinds[a["componentType"]]).max
            else:
                pos, nrm, uv = (read(p["attributes"][k]) for k in ("POSITION", "NORMAL", "TEXCOORD_0")); tri = read(p["indices"]).reshape(-1, 3)
            out.append((pos @ at[:3, :3].T + at[:3, 3], nrm @ np.linalg.inv(at[:3, :3]), uv, tri, colour, bumps))
        for k in node.get("children", []): walk(k, at)
    for i in g["scenes"][g.get("scene", 0)]["nodes"]: walk(i, np.eye(4))
    return out


VERTEX = """#version 330
in vec3 p; in vec3 n; in vec2 uv; uniform mat3 turn; uniform vec3 mid; uniform vec2 half_; uniform float deep;
out vec3 at; out vec3 nn; out vec2 t;
void main() { at = turn * (p - mid); nn = turn * n; t = uv; gl_Position = vec4(at.x / half_.x, at.y / half_.y, -at.z / deep, 1); }"""
# A normal map's green points up the picture, against v. The frame comes from how the uv runs over the surface.
FRAGMENT = """#version 330
in vec3 at; in vec3 nn; in vec2 t; uniform sampler2D colour; uniform sampler2D bumps; uniform bool bumpy;
layout(location=0) out vec4 paint; layout(location=1) out vec4 shape;
void main() {
  vec3 n = normalize(nn);
  if (bumpy) {
    vec3 px = dFdx(at), py = dFdy(at); vec2 ux = dFdx(t), uy = dFdy(t);
    vec3 a = cross(py, n), b = cross(n, px);
    vec3 T = a * ux.x + b * uy.x, B = -(a * ux.y + b * uy.y);
    if (dot(T, T) > 0 && dot(B, B) > 0) {
      T = normalize(T); B = normalize(B);
      if (dot(cross(px, py), n) < 0) { T = -T; B = -B; }
      vec3 m = texture(bumps, t).rgb * 2 - 1; n = normalize(T * m.x + B * m.y + n * max(m.z, 0.05));
    }
  }
  float z = max(n.z, 0.08);
  paint = vec4(texture(colour, t).rgb, 1); shape = vec4(-n.x / z, n.y / z, at.z, 1);
}"""


class Table:
    """The scan laid flat and seen straight on, at any size and turn."""
    def __init__(self, pieces):
        self.gl = moderngl.create_standalone_context(require=330); self.gl.enable(moderngl.DEPTH_TEST)
        self.program = self.gl.program(vertex_shader=VERTEX, fragment_shader=FRAGMENT); self.pieces = []
        points = np.concatenate([p[0] for p in pieces]); tex = {}
        def upload(img):
            if id(img) not in tex:
                x = self.gl.texture((img.shape[1], img.shape[0]), 3, np.ascontiguousarray(img).tobytes(), alignment=1)
                x.build_mipmaps(); x.filter = (moderngl.LINEAR_MIPMAP_LINEAR, moderngl.LINEAR); x.anisotropy = 8; tex[id(img)] = x
            return tex[id(img)]
        for pos, nrm, uv, tri, colour, bumps in pieces:
            v = self.gl.buffer(np.hstack([pos, nrm, uv]).astype("f4").tobytes()); i = self.gl.buffer(tri.astype("u4").tobytes())
            self.pieces.append((self.gl.vertex_array(self.program, [(v, "3f 3f 2f", "p", "n", "uv")], i), upload(colour), None if bumps is None else upload(bumps)))
        self.mid = (points.min(0) + points.max(0)) / 2
        _, _, axes = np.linalg.svd((points - points.mean(0))[::max(1, len(points) // 200000)], full_matrices=False)
        self.axes = axes; self.points = points

    def see(self, turn, mid, half, size):
        w, h = size; p = self.program
        colour, shape = self.gl.texture(size, 4, dtype="f1"), self.gl.texture(size, 4, dtype="f4")
        f = self.gl.framebuffer([colour, shape], self.gl.depth_renderbuffer(size)); f.use(); f.clear()
        p["turn"].write(turn.T.astype("f4").tobytes()); p["mid"] = tuple(mid); p["half_"] = tuple(half); p["deep"] = float(np.ptp(self.points, axis=0).max() * 2)
        for vao, c, b in self.pieces:
            c.use(0); p["colour"] = 0; p["bumpy"] = b is not None
            if b is not None: b.use(1); p["bumps"] = 1
            vao.render()
        a = np.frombuffer(colour.read(), "u1").reshape(h, w, 4)[::-1].copy(); s = np.frombuffer(shape.read(), "f4").reshape(h, w, 4)[::-1].copy()
        for x in (colour, shape, f): x.release()
        return a, s


def matches(a, b):
    """The map from picture a to picture b, and how many points agree on it."""
    grey = [cv2.createCLAHE(3, (8, 8)).apply(cv2.cvtColor(x, cv2.COLOR_RGB2GRAY)) for x in (a, b)]
    sift = cv2.SIFT_create(12000); (ka, da), (kb, db) = (sift.detectAndCompute(g, None) for g in grey)
    if da is None or db is None: return None, 0
    good = [m for m, n in cv2.FlannBasedMatcher(dict(algorithm=1, trees=5), dict(checks=64)).knnMatch(da, db, k=2) if m.distance < 0.75 * n.distance]
    if len(good) < 12: return None, 0
    H, ok = cv2.findHomography(np.float32([ka[m.queryIdx].pt for m in good]), np.float32([kb[m.trainIdx].pt for m in good]), cv2.USAC_MAGSAC, 3)
    if H is None or np.linalg.det(H[:2, :2]) < 0: return None, 0
    return H, int(ok.sum())


def lay_flat(table, photo):
    """The scan's colour and shape, pixel for pixel over the photograph."""
    h, w = photo.shape[:2]; small = cv2.resize(photo, (1400, round(1400 * h / w)), interpolation=cv2.INTER_AREA)
    best = (0,)
    for side in (1, -1):
        x, y, z = table.axes[0], np.cross(table.axes[2] * side, table.axes[0]), table.axes[2] * side
        turn = np.stack([x, y, z]); spread = np.abs((table.points - table.mid) @ turn.T).max(0)[:2]
        size = (1800, max(64, round(1800 * spread[1] / spread[0])))
        H, n = matches(table.see(turn, table.mid, spread, size)[0][..., :3], small)
        if n > best[0]: best = (n, H, turn, spread, size)
    if best[0] < 60: sys.exit("the scan and the photograph do not match")
    # Look again, turned upright, centred and sized like the photograph, so what is left to bend is tiny.
    _, H, turn, spread, size = best; back = np.linalg.inv(H)
    def there(x, y):
        q = back @ (x, y, 1); q = q[:2] / q[2]; return np.array([(q[0] / size[0] * 2 - 1) * spread[0], (1 - q[1] / size[1] * 2) * spread[1]])
    sh, sw = small.shape[:2]; mid, right, down = there(sw / 2, sh / 2), there(sw, sh / 2), there(sw / 2, sh)
    a = np.arctan2(*(right - mid)[::-1]); c, s = np.cos(a), np.sin(a)
    centre = table.mid + turn[0] * mid[0] + turn[1] * mid[1]
    turn = np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]]) @ turn
    colour, shape = table.see(turn, centre, (np.linalg.norm(right - mid), np.linalg.norm(down - mid)), (w, h))
    H, n = matches(cv2.resize(colour[..., :3], (sw, sh), interpolation=cv2.INTER_AREA), small)
    k = np.diag([w / sw, h / sh, 1]); H = k @ H @ np.linalg.inv(k)
    bend = lambda x: cv2.warpPerspective(x, H, (w, h), flags=cv2.INTER_LINEAR)
    colour, shape = bend(colour), bend(shape)
    # The canvas was not in quite the same shape on both days: follow the last few pixels.
    grey = [cv2.createCLAHE(3, (8, 8)).apply(cv2.cvtColor(cv2.resize(x, (sw, sh), interpolation=cv2.INTER_AREA), cv2.COLOR_RGB2GRAY)) for x in (photo, colour[..., :3])]
    flow = cv2.GaussianBlur(cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM).calc(grey[0], grey[1], None), (0, 0), 12)
    flow = cv2.resize(flow, (w, h)) * (w / sw, h / sh); gy, gx = np.mgrid[0:h, 0:w].astype("f4")
    bend = lambda x: cv2.remap(x, gx + flow[..., 0].astype("f4"), gy + flow[..., 1].astype("f4"), cv2.INTER_LINEAR)
    print(f"  {n} points agree, then moved {np.abs(flow).mean():.1f} px on average")
    return bend(colour), bend(shape)


def height_from(p, q):
    """The surface whose slopes these are."""
    h, w = p.shape; P = np.block([[p, -p[:, ::-1]], [p[::-1], -p[::-1, ::-1]]]); Q = np.block([[q, q[:, ::-1]], [-q[::-1], -q[::-1, ::-1]]])
    u, v = np.fft.rfftfreq(2 * w) * 2 * np.pi, np.fft.fftfreq(2 * h)[:, None] * 2 * np.pi
    d = u * u + v * v; d[0, 0] = 1
    return np.fft.irfft2((-1j * u * np.fft.rfft2(P) - 1j * v * np.fft.rfft2(Q)) / d, s=(2 * h, 2 * w))[:h, :w]


STEEP = 0.118   # How steep the paint is made on average: what the Wheat Field scan measures. Scans lose it as they lose triangles.
MOST = 2.5      # The most any scan is steepened.
UNIT = 5600.0   # Height on the scale of B: nine steps to its full range. Half as high again as life, for shadows that show.


def relief(shape, wide):
    h, w = shape.shape[:2]; tall = round(wide * h / w)
    s = cv2.resize(shape, (wide, tall), interpolation=cv2.INTER_AREA)
    # The canvas sags and the stretcher shows. Only the paint is wanted.
    flat = [s[..., i] - cv2.GaussianBlur(s[..., i], (0, 0), wide / 90) for i in (0, 1)]
    limit = 1.2; p, q = (np.clip(x, -limit, limit) for x in flat)
    steep = float(np.sqrt((p * p + q * q).mean() / 2)); gain = min(MOST, STEEP / steep); p, q = p * gain, q * gain
    z = height_from(p, q) * UNIT / wide; z -= cv2.GaussianBlur(z, (0, 0), wide / 90)
    n = np.sqrt(p * p + q * q + 1)
    print(f"  steepness {steep:.3f}, made {gain:.2f} times as steep; height varies by {z.std():.2f}")
    out = np.stack([-p / n * 0.5 + 0.5, -q / n * 0.5 + 0.5, z / 9 + 0.42], -1)
    return (np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8), gain


def dds(path, img, srgb):
    """BC7 with every smaller size, so a screen reads only the size it needs."""
    levels = []; w, h = img.shape[1], img.shape[0]; at = img.astype("f4")
    params = etcpak.BC7CompressBlockParams()
    while min(at.shape[:2]) >= 256:
        a = np.clip(at + 0.5, 0, 255).astype(np.uint8); th, tw = a.shape[:2]
        a = np.dstack([a, np.full((th, tw), 255, np.uint8)]); a = np.pad(a, ((0, -th % 4), (0, -tw % 4), (0, 0)), "edge")
        levels.append(etcpak.compress_bc7(np.ascontiguousarray(a).tobytes(), a.shape[1], a.shape[0], params))
        at = cv2.resize(at, (max(1, tw // 2), max(1, th // 2)), interpolation=cv2.INTER_AREA)
    head = struct.pack("<4s7I44x", b"DDS ", 124, 0xA1007, h, w, len(levels[0]), 0, len(levels)) + struct.pack("<2I4s5I", 32, 4, b"DX10", 0, 0, 0, 0, 0) + struct.pack("<5I", 0x401008, 0, 0, 0, 0)
    with open(path, "wb") as f: f.write(head + struct.pack("<5I", 99 if srgb else 98, 3, 0, 1, 0) + b"".join(levels))


def build(name, look):
    d = PAINTINGS[name]; print(name)
    photo = cv2.imread(fetch(d["photo"]), cv2.IMREAD_COLOR)[..., ::-1]
    if photo.shape[1] > 5200: photo = cv2.resize(photo, (5200, round(5200 * photo.shape[0] / photo.shape[1])), interpolation=cv2.INTER_AREA)
    colour, shape = lay_flat(Table(parts(fetch(d["scan"]))), photo)
    h, w = photo.shape[:2]; l, t, r, b = d["trim"]; cut = np.s_[round(t * h):round((1 - b) * h), round(l * w):round((1 - r) * w)]
    photo, colour, shape = photo[cut], colour[cut], shape[cut]; h, w = photo.shape[:2]
    if (bare := float((shape[..., 3] < 0.5).mean())) > 0.001: sys.exit(f"{bare:.1%} of the painting was not scanned")
    wide = min(w, 3840); photo = cv2.resize(photo, (wide // 4 * 4, round(wide * h / w) // 4 * 4), interpolation=cv2.INTER_AREA)
    bumps, gain = relief(shape, d["wide"] // 4 * 4); bumps = cv2.resize(bumps, (bumps.shape[1], bumps.shape[0] // 4 * 4), interpolation=cv2.INTER_AREA)
    to = os.path.join(HERE, "sun", name); os.makedirs(to, exist_ok=True)
    dds(os.path.join(to, "paint.dds"), photo, True); dds(os.path.join(to, "relief.dds"), bumps, False)
    credit = f"{d['title']}, {d['by']}, {d['year']}. Painting, photograph and 3D scan: {d['museum']}, public domain (CC0)."
    card = dict(id=name, title=d["title"], by=d["by"], year=d["year"], credit=credit, page=d["page"], licence="CC0 1.0", licenceUrl=CC0, licenceWords=d["words"], termsPage=d["terms"], focusX=d["focus"][0], focusY=d["focus"][1])
    with open(os.path.join(to, "card.json"), "w") as f: json.dump(card, f, ensure_ascii=False, indent=2)
    if look:
        at = os.path.join(HERE, "scans/look"); os.makedirs(at, exist_ok=True); half = lambda x: cv2.resize(x, (1200, round(1200 * x.shape[0] / x.shape[1])), interpolation=cv2.INTER_AREA)[..., ::-1]
        cv2.imwrite(f"{at}/{name}-pair.jpg", np.vstack([half(photo), half(colour[..., :3]), half(bumps)]))
        y, x = bumps.shape[0] // 2, bumps.shape[1] // 2; cv2.imwrite(f"{at}/{name}-close.png", bumps[y - 300:y + 300, x - 400:x + 400, ::-1])


if __name__ == "__main__":
    asked = [a for a in sys.argv[1:] if not a.startswith("--")]
    for name in asked or PAINTINGS: build(name, "--look" in sys.argv)
