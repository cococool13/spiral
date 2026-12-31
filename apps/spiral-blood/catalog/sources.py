"""The museums and observatories besides Commons: how each picture is numbered, and how gently each is asked.

One number for every picture, whoever has it, because the shelf, the groups and the app's files hold ids as
u32. Below 2^31 it is a page on Commons, as it always was. Above, five bits say whose it is and 26 are the
picture's own number there: `core/origins.blood` reads it the same way.
"""
import zlib

# The place in this list is part of every id. Add at the end; never move or reuse one.
ORDER = ("", "nga", "met", "getty", "ycba", "esa", "eso", "fng")
# The first letter of a picture's id in the app, as in core/sources.blood.
LETTERS = ("c", "g", "t", "j", "y", "e", "o", "f")
# These serve any part of a picture at any width, so what is around it can be left off.
PARTS = ("nga", "getty", "ycba")
SKY = ("esa", "eso")
# Seconds between two requests, one connection each. The robots.txt of NGA asks for 10 and that of FNG for 5; the
# others name no such number, or allow far more (the Met: 80 a second).
PACE = {"nga": 10.5, "met": 0.25, "getty": 1.0, "ycba": 1.0, "esa": 1.0, "eso": 1.0, "fng": 5.5}
OWN = 1 << 26

def number(source, own):
    """`own` is a number, or a name that is turned into one; a lister leaves out the rare second with the same."""
    if not isinstance(own, int): own = zlib.crc32(own.encode()) % OWN
    assert 0 <= own < OWN
    return (1 << 31) + (ORDER.index(source) << 26) + own

def of(i): return ORDER[(i >> 26) & 31] if i >> 31 else "commons"

def item(i): return f"{LETTERS[(i >> 26) & 31 if i >> 31 else 0]}-{i}"
