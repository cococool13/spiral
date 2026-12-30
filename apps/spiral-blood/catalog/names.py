"""A short name a person can read, from what Commons calls a file and says about it."""
import re

CODE = re.compile(r"(?i)\b(?:dsc|dscn|dscf|img|imgp|pict|mg|dji|gopr|pano|hdr|file|edit(?:ed)?|fused|enhanced\w*|crop(?:ped)?|cropped|wlm|wle|ps|lr|nr)[ _-]?\d*\b")

def tidy(s):
    s = s.replace("_", " ")
    s = re.sub(r"\([^)]*(?:\d{4,}|unsplash|flickr|pixabay|cropped|[Ee]dit)[^)]*\)|\(\d+\)|\[[^\]]*\]", " ", s)
    s = re.sub(r"\b\d{4}[-.:]\d{1,2}[-.:]\d{1,2}\b|\b\d{1,2}[-.:]\d{1,2}[-.:]\d{2,4}\b|\b(?=\w*\d)(?=\w*[A-Za-z])\w{5,}\b|\b\d{3,}(?:[-x]\d+)*\b", " ", s)
    s = CODE.sub(" ", s)
    s = re.sub(r"(?i)\s+(?:-\s*)?(?:by|foto|photo|©)\s+\S.*$", "", s)
    s = re.sub(r"(?:\s*[-–—,;:.#&+!]\s*){2,}", ", ", s); s = re.sub(r"\s+", " ", s)
    s = re.sub(r"^[\s\W_]+|[\s\-–—,;:.#&+!]+$", "", s); s = re.sub(r"(?:\s+\d{1,2})+$", "", s)
    return s

def fair(s): return 4 <= len(s) <= 70 and sum(c.isalpha() for c in s) >= 0.7 * len(s) and " " in s

def name(title, text):
    a = tidy(title.rsplit(".", 1)[0])
    if fair(a): return a[0].upper() + a[1:]
    b = tidy(re.split(r"(?<=[a-z]{3})[.;:!?](?:\s|$)|\n| - ", re.sub(r"^\s*(?:English|Deutsch|Français|Español|Italiano)\s*:\s*", "", text or ""), maxsplit=1)[0])
    if len(b) > 70: b = b[:70].rsplit(",", 1)[0] if "," in b[:70] else ""
    if fair(b): return b[0].upper() + b[1:]
    # One plain word is a name; a code is not, and nothing is better than a code.
    if re.fullmatch(r"[^\W\d]{4,}(?: [^\W\d]+)*", a) and len(a) <= 70: return a[0].upper() + a[1:]
    return ""
