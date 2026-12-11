"""Build-only corrections to pinned LCZero revision, applied in disposable CI."""
from pathlib import Path
import sys
root=Path(sys.argv[1])
p=root/"meson.build"; text=p.read_text()
old="      'src/python/python_chess.cc'\n    ] + files,"
assert text.count(old)==1
p.write_text(text.replace(old,old.replace("] + files,","] + files + common_files,")))
p=root/"src/python/python_chess.cc"; text=p.read_text()
old="py::object board_copy"
assert text.count(old)==1
p.write_text(text.replace(old,"pybind11::object board_copy"))
