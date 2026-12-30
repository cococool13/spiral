"""Reads a resume the way an application form does: top to bottom, left to right, as plain lines. It looks
for contact details by pattern, for headings by name, and starts a job at each pair of dates."""
import re
MONTH = r"(?:jan|feb|mar|apr|may|jun|jul|aug|sep|sept|oct|nov|dec|january|february|march|april|june|july|august|september|october|november|december|spring|summer|fall|autumn|winter|janeiro|fevereiro|março|abril|maio|junho|julho|agosto|setembro|outubro|novembro|dezembro|enero|febrero|marzo|mayo|junio|julio|septiembre|octubre|noviembre|diciembre|januar|februar|märz|mai|juni|juli|oktober|dezember)\.?"
ONE = rf"(?:(?:expected |est\. )?(?:{MONTH},? ?'?\d{{2,4}}|\d{{1,2}}[/.]\d{{4}}|\d{{4}}[-/]\d{{2}}|(?:19|20)\d{{2}}))"
NOW = r"(?:present|now|current|today|ongoing|heute|presente|actual|atual|date)"
RANGE = re.compile(rf"(?<!\w)(?P<a>{ONE})(?:\s*(?:-|–|—|to|until|bis)\s*(?P<b>{ONE}|{NOW}))?(?!\w)", re.I)
HEADS = {"experience": "exp", "work experience": "exp", "employment": "exp", "education": "edu", "skills": "skills", "projects": "proj", "leadership": "lead", "summary": "summary"}
OTHER = {"certifications", "licenses", "publications", "patents", "talks", "languages", "awards", "interests", "volunteering", "grants", "memberships", "affiliations", "exhibitions", "teaching", "military service", "training", "press", "courses", "hobbies", "references"}
ROLE = re.compile(r"\b(engineer|developer|manager|director|officer|chef|cook|nurse|teacher|analyst|intern|assistant|associate|lead|head|president|founder|consultant|designer|architect|supervisor|coordinator|specialist|technician|scientist|researcher|writer|editor|professor|lecturer|driver|clerk|accountant|auditor|attorney|counsel|producer|chair|captain|member|volunteer|partner|owner|operator|administrator|representative|advisor|adviser|mechanic|electrician|foreman|fellow|tutor|staff|principal|worker)\b", re.I)
DEGREE = re.compile(r"\b(b\.?s\.?c?|b\.?a|m\.?s\.?c?|m\.?a|mba|ph\.?d|bachelor\w*|master\w*|associate\w*|diploma|certificate|degree|j\.?d|m\.?d|b\.?eng|a\.?a\.?s)\b", re.I)
PLACE = re.compile(r"(?:^|, |\t)([A-ZÀ-Þ][\w.'’À-ÿ -]+, (?:[A-Z]{2}|[A-Z][a-zÀ-ÿ]+(?: [A-Z][a-z]+)?))$")

def split_head(text, school):
    text = text.strip(" ,\t–-|"); place = ""
    m = PLACE.search(text)
    if m and m.start() > 0: place, text = m[1], text[:m.start()].strip(" ,\t")
    bits = [b.strip() for b in re.split(r"\t| \| |, ", text) if b.strip()]
    cue = DEGREE if school else ROLE
    k = next((i for i, b in enumerate(bits) if cue.search(b)), None)
    if k is None: return (bits[0] if bits else "", ", ".join(bits[1:]), place)
    # Title and company each keep the commas inside them: the cue opens one or closes the other.
    return (", ".join(bits[:k]), ", ".join(bits[k:]), place) if k else (", ".join(bits[1:]), bits[0], place)

def read(text):
    lines = [re.sub(r"[ \u00a0]+", " ", l).strip() for l in re.split(r"[\n\f]", text)]
    lines = [l for l in lines if l]
    whole = "\n".join(lines); out = {"name": lines[0] if lines else "", "exp": [], "edu": [], "proj": [], "lead": [], "skills": "", "summary": ""}
    m = re.search(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", whole); out["email"] = m[0] if m else ""
    m = re.search(r"\+?\(?\d[\d ().-]{7,}\d", whole.split("\nExperience")[0]); out["phone"] = m[0] if m else ""
    out["links"] = re.findall(r"(?<![@\w.])(?:https?://)?(?:[\w-]+\.)+[a-z]{2,}(?:/[^\s,]*)?", whole)
    part, blocks = "top", {}
    for l in lines:
        k = l.lower().strip(": ")
        if k in HEADS or k in OTHER: part = HEADS.get(k, "other"); continue
        blocks.setdefault(part, []).append(l)
    out["top"] = "\n".join(blocks.get("top", [])); out["skills"] = " ".join(blocks.get("skills", [])); out["summary"] = " ".join(blocks.get("summary", []))
    for part in ("exp", "edu", "proj", "lead"):
        ls, taken, entry = blocks.get(part, []), set(), None
        i = 0
        while i < len(ls):
            l = ls[i]; m = RANGE.search(l); two = False
            if m and not m["b"] and re.search(r"[-–—]$", l[: m.end() + 2].strip()) and i + 1 < len(ls):
                n = re.match(rf"({ONE}|{NOW})(?!\w)", ls[i + 1], re.I)
                if n: two = True
            # A date in a sentence is not a job's.
            rest = (l[: m.start()] + " " + l[m.end():]).strip(" ,\t–-") if m else ""
            if m and not l.startswith("•") and (len(rest.split()) <= 14 and not rest.endswith(".")) and (m.start() == 0 or m.end() == len(l) or l[m.end()] in " \t"):
                end = m["b"] or ""
                if two: end = n[1]; ls[i + 1] = ls[i + 1][n.end():].strip()
                head = [rest] if rest else []
                if not head:
                    back = i - 1
                    while back >= 0 and back not in taken and not ls[back].startswith("•") and not ls[back].endswith(".") and len(ls[back].split()) <= 12 and len(head) < 2:
                        head.insert(0, ls[back]); taken.add(back); back -= 1
                    if not head and i + 1 < len(ls): head = [ls[i + 1]]; taken.add(i + 1)
                    elif entry: entry["lines"] = [x for x in entry["lines"] if x not in head]
                else:
                    # An employer or a title can have a line of its own, above the dated one or under it.
                    cue = DEGREE if part == "edu" else ROLE
                    known = split_head(rest, part == "edu")
                    if not (known[0] and known[1]):
                        short = lambda k: 0 <= k < len(ls) and k not in taken and not re.match(r"[•–-] ?", ls[k]) and not ls[k].endswith(".") and len(ls[k].split()) <= 12 and not RANGE.search(ls[k])
                        near = [k for k in (i - 1, i + 1) if short(k)]
                        wants = (lambda l: PLACE.search(l)) if cue.search(rest) else (lambda l: cue.search(l))
                        near.sort(key=lambda k: not wants(ls[k]))
                        if near:
                            k = near[0]; head.append(ls[k]); taken.add(k)
                            if entry and k < i: entry["lines"] = [x for x in entry["lines"] if x != ls[k]]
                who, what, place = split_head("\t".join(head), part == "edu")
                entry = {"who": who, "what": what, "place": place, "start": m["a"], "end": end, "lines": []}
                out[part].append(entry)
            elif entry is not None and i not in taken and l: entry["lines"].append(l)
            i += 1
    return out
