# reads: games/topple/assets/models/
import contextlib
import importlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import gltf  # noqa: E402
import models  # noqa: E402
import solid  # noqa: E402

breaker = importlib.import_module("break")

# What a committed model may weigh.
BUDGET = 24_000

CUBE = "".join(f"v {i & 1} {i >> 1 & 1} {i >> 2 & 1}\n" for i in range(8))
FACES = ["1 5 7 3", "2 4 8 6", "1 2 6 5", "3 7 8 4", "1 3 4 2", "5 6 8 7"]
# A square pyramid pushed in at its base: closed, concave.
DENT = "v 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nv .5 1 .5\nv .5 .5 .5\n" + "".join(
    f"f {face}\n"
    for face in ["1 2 5", "2 3 5", "3 4 5", "4 1 5", "2 1 6", "3 2 6", "4 3 6", "1 4 6"]
)


def run(*args):
    said = io.StringIO()
    with contextlib.redirect_stderr(said):
        code = breaker.main(list(args))
    return code, said.getvalue()


class Breaker(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def obj(self, name, text):
        path = self.folder / name
        path.write_text(text)
        return str(path)

    def test_the_committed_models_are_what_the_script_writes_and_small(self):
        self.assertEqual(models.make(self.folder), 0)
        for file in models.MODELS:
            committed = (models.FOLDER / file).read_bytes()
            self.assertEqual((self.folder / file).read_bytes(), committed, f"{file}: run models.py")
            self.assertLessEqual(len(committed), BUDGET, file)

    def test_pieces_are_closed_and_fill_the_whole(self):
        for kind in ("box", "sphere", "cylinder"):
            for seed in range(20):
                faces = solid.check(breaker.shapes.primitive(kind, [1, 2, 3], 0.5, 1.0, 12))
                pieces = breaker.shatter(faces, 12, seed)
                self.assertEqual(len(pieces), 12)
                self.assertTrue(all(map(solid.is_closed, pieces)), f"{kind} {seed}")
                total = sum(map(solid.volume, pieces))
                self.assertAlmostEqual(total / solid.volume(faces), 1.0, places=5)

    def test_a_closed_convex_model_is_cut_and_the_seed_decides_how(self):
        cube = self.obj("cube.obj", CUBE + "".join(f"f {face}\n" for face in FACES))
        out = [str(self.folder / f"{n}.glb") for n in "abc"]
        for path, seed in zip(out, ("1", "1", "2")):
            self.assertEqual(run(cube, "-o", path, "--name", "Cube", "--seed", seed), (0, ""))
        a, b, c = (Path(p).read_bytes() for p in out)
        self.assertEqual(a, b)
        self.assertNotEqual(a, c)
        # A model the breaker wrote holds whole and pieces, so twice the one volume.
        cut = gltf.triangles(out[0])
        self.assertAlmostEqual(solid.volume([(t, False) for t in cut]), 2.0, places=4)

    def test_what_cannot_be_cut_cleanly_is_refused_with_the_reason(self):
        lidless = CUBE + "".join(f"f {face}\n" for face in FACES[:-1])
        for args, reason in (
            ([self.obj("open.obj", lidless)], "open"),
            ([self.obj("dent.obj", DENT)], "concave"),
            ([self.obj("nan.obj", "v nan 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n")], "not a number"),
            ([self.obj("short.glb", "glTF")], "cannot read it"),
            ([self.obj("cut.obj", "v 0 0 0\nf 1 2 3\n")], "cannot read it"),
            (["box", "--size", "1", "0", "1"], "positive"),
            (["sphere", "--radius", "nan"], "positive"),
            (["box", "--pieces", "1"], "--pieces"),
            (["box", "--name", "Box_LOD0"], "_LOD"),
            (["box", "--color", "2", "0", "0"], "--color"),
        ):
            code, said = run(*args, "-o", str(self.folder / "no.glb"))
            self.assertEqual(code, 1, reason)
            self.assertIn(reason, said)
            self.assertFalse((self.folder / "no.glb").exists(), reason)


if __name__ == "__main__":
    unittest.main()
