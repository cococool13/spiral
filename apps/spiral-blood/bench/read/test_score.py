"""The scorer marked on outputs broken on purpose: python3 -m unittest test_score.py"""
import copy
import json
import tempfile
import unittest
from pathlib import Path

import score


def when(raw, year=None, month=None, present=False):
    return dict(raw=raw, year=year, month=month, present=present)


def job(title, org, start, end, *bullets):
    return dict(id="", title=title, organization=org, location="Reno, NV", start=start, end=end, bullets=[dict(id="", text=b) for b in bullets])


DOC = dict(
    contact=dict(name="Ada Lovelace", email="ada@example.com", phone="(555) 555-0100", location="Reno, NV", links=["example.com/ada", "example.org/al"]),
    headline="Engineer", summary="Builds “difficult” engines.",
    experience=[job("Engineer", "Acme", when("Jan 2020", 2020, 1), when("Present", present=True), "Built the first engine", "Cut waste by 12%"),
                job("Clerk", "Borealis", when("2018", 2018), when("2019", 2019), "Kept the ledgers"), job("Runner", "Cobalt", when("2016", 2016), when("2017", 2017), "Carried the post")],
    education=[dict(id="", institution="Reno College", credential="BSc Mathematics", location="", start=when(""), end=when("2016", 2016), notes=[])],
    projects=[], leadership=[], awards=["Medal of Merit"], interests=["Chess"], skills=[dict(label="Tools", items=["Lathe", "Abacus"])],
    extras=[dict(id="", title="Languages", lines=[dict(id="", text="French")], entries=[])])


class Scores(unittest.TestCase):
    def run_on(self, out, flags=()):
        with tempfile.TemporaryDirectory() as d:
            a, b = Path(d, "a"), Path(d, "b")
            a.mkdir()
            b.mkdir()
            (a / "001.json").write_text(json.dumps(DOC))
            if out is not None:
                (b / "001.json").write_text(json.dumps(dict(doc=out, flags=list(flags))))
            return score.report(*score.score(a, b), 20)[1]

    def change(self, edit, flags=()):
        out = copy.deepcopy(DOC)
        edit(out)
        return self.run_on(out, flags)

    def faults(self, n):
        return {k: n[k] for k in ("wrong", "moved", "missing", "invented", "flagged", "silent") if n[k]}

    def test_perfect(self):
        n = self.run_on(copy.deepcopy(DOC))
        self.assertEqual((n["right"], self.faults(n)), (n["facts"], {}))
        self.assertEqual(n["facts"], 36)

    def test_folding_is_not_a_fault(self):
        def edit(d):
            d["summary"] = 'BUILDS  "difficult"\nengines.'.replace("ff", "ﬀ")
            d["contact"]["links"] = ["https://www.example.com/ada/", "example.org/al"]
            d["contact"]["email"] = "ada (at) example (dot) com"
        self.assertEqual(self.faults(self.change(edit)), {})

    def test_a_missed_role_does_not_shift_the_others(self):
        n = self.change(lambda d: d["experience"].pop(0))
        self.assertEqual(self.faults(n), dict(moved=2, missing=5, silent=7))  # "Reno, NV" and "Engineer" stand elsewhere

    def test_swapped_title_and_organization(self):
        def edit(d):
            r = d["experience"][1]
            r["title"], r["organization"] = r["organization"], r["title"]
        self.assertEqual(self.faults(self.change(edit)), dict(wrong=2, silent=2))

    def test_an_altered_number_is_wrong_and_invented(self):
        n = self.change(lambda d: d["experience"][0]["bullets"][1].update(text="Cut waste by 72%"))
        self.assertEqual(self.faults(n), dict(wrong=1, invented=1, silent=2))

    def test_a_flag_covers_what_is_beneath_it(self):
        n = self.change(lambda d: d["experience"][0]["bullets"][1].update(text="Cut waste by 72%"), ["experience[0]"])
        self.assertEqual(self.faults(n), dict(wrong=1, invented=1, flagged=2))

    def test_a_flag_elsewhere_does_not_help(self):
        n = self.change(lambda d: d["contact"].update(phone="(555) 555-0109"), ["contact.email", "experience.1"])
        self.assertEqual(self.faults(n), dict(wrong=1, invented=1, silent=2))

    def test_a_bullet_split_in_two(self):
        n = self.change(lambda d: d["experience"][0].update(bullets=[dict(text="Built the"), dict(text="first engine"), dict(text="Cut waste by 12%")]))
        self.assertEqual(self.faults(n), dict(wrong=1, silent=1))

    def test_a_section_in_the_wrong_place(self):
        def edit(d):
            d["skills"].append(dict(label="Languages", items=["French"]))
            d["extras"] = []
        self.assertEqual(self.faults(self.change(edit)), dict(moved=2, silent=2))

    def test_an_invented_job(self):
        n = self.change(lambda d: d["experience"].append(job("Astronaut", "Nasa", when("2011", 2011), when("2012", 2012))))
        self.assertEqual(self.faults(n), dict(invented=4, silent=4))

    def test_dates(self):
        self.assertEqual(self.faults(self.change(lambda d: d["experience"][0]["start"].update(month=3))), dict(wrong=1, silent=1))
        self.assertEqual(self.faults(self.change(lambda d: d["experience"][0]["start"].update(month=None))), {})
        self.assertEqual(self.faults(self.change(lambda d: d["experience"][0]["end"].update(present=False))), dict(wrong=1, silent=1))

        def lone(d):
            e = d["education"][0]
            e["start"], e["end"] = e["end"], e["start"]
        self.assertEqual(self.faults(self.change(lone)), {})

    def test_an_output_that_never_came(self):
        n = self.run_on(None)
        self.assertEqual((n["right"], n["missing"], n["absent"]), (0, n["facts"], ["001"]))

    def test_headlines_stand_apart(self):
        self.assertEqual(self.faults(self.change(lambda d: d.update(headline=""))), {})


if __name__ == "__main__":
    unittest.main()
