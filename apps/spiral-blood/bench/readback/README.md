# Reading our files back

Made-up careers go in, both files come out, and other people's programs say what they found.

```sh
blood build readback.main -o build/readback
build/readback press/fonts build/rb CAREER.json...            # HEIGHTS=96,792 for other heights, ON=a4 for A4
python bench/readback/readback.py build/rb TOOLS 5            # score, and 5 misses for each reader

PIXELS=1 build/readback press/fonts build/rb CAREER.json...   # about 5 MB for each page
swiftc -O bench/readback/pixels.swift -o build/pixels && build/pixels build/rb

python bench/readback/flatten.py build/rb build/flat          # the Word text, set by TextKit
swiftc -O bench/readback/lines.swift -o build/lines && build/lines build/flat press/fonts 25 [PICTURES]
```

Every score stands beside the same facts set the plainest way there is (`plain.py`). What a reader misses
there too is its own doing.

`TOOLS` is a folder outside the repository:

- `open-resume`: a clone of github.com/xitanggg/open-resume
- `node_modules`: `npm i pdfjs-dist@3.7.107 mammoth simple-resume-parser esbuild`
- `tika-app.jar`: Apache Tika 3.2.3

Python needs `pdfminer.six pypdf docx2txt python-docx reportlab lxml`, and the Mac needs `pdftotext` from
poppler and Java. The readers run with the network off, because simple-resume-parser downloads the links it finds.
