"""The library: models made to be used again anywhere in the game, each with a card that says what it is.

One module a subject. A module has `MODELS`, a table of name -> (what it is, in a few words; the function that
makes it), and may add plain colours of its own in `FLAT` and lights in `GLOW` (as in build.py; begin their
names with the module's name). `kit.py` has the pieces all of them are put together from.

build.py finds the modules by itself and writes a card for every model it builds into
`crates/client/src/library.json`: its size, its triangles, what of it is solid (`kit.solid`) and where people
stand (`kit.person`), so the game knows how to walk round it without measuring it again.
"""
import importlib
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))


def modules():
    found = []
    for file in sorted(os.listdir(HERE)):
        name = file[:-3]
        if file.endswith(".py") and name not in ("__init__", "kit"):
            try:
                found.append(importlib.import_module(f"library.{name}"))
            except Exception:  # noqa: BLE001 (one broken module must not stop work on the others)
                traceback.print_exc()
                print(f"library/{file} is broken: its models are left out", file=sys.stderr)
    return found
