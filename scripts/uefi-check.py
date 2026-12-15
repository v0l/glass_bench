import sys

from PIL import Image


def load(path):
    return Image.open(path).convert("RGB")


def crop(im, x0, y0, x1, y1):
    return im.crop((int(x0), int(y0), int(x1), int(y1)))


def mean_abs(a, b):
    pa, pb = a.tobytes(), b.tobytes()
    return sum(abs(x - y) for x, y in zip(pa, pb)) / max(1, len(pa))


def changed(a, b):
    pa, pb = a.tobytes(), b.tobytes()
    return sum(1 for x, y in zip(pa, pb) if x != y) / max(1, len(pa))


def main():
    boot, ref, after, w, h, tol = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5]), float(sys.argv[6])
    b, r, a = load(boot), load(ref), load(after)
    ok = True

    def check(name, cond, detail):
        nonlocal ok
        print(("PASS " if cond else "FAIL ") + name + ": " + detail)
        ok = ok and cond

    check("screendump size", b.size == (w, h) and a.size == (w, h), f"{b.size} {a.size} want {(w, h)}")
    lit = sum(1 for p in b.getdata() if max(p) > 40)
    check("boot frame not blank", lit > w * h * 0.2, f"{lit * 100 / (w * h):.1f} percent of pixels lit")
    title = (0, 0, 0.25 * w, 0.12 * h)
    d = mean_abs(crop(b, *title), crop(r, *title))
    check("title matches the host render", d <= tol, f"mean abs diff {d:.4f} levels, tolerance {tol}")
    graph = (0.05 * w, 0.15 * h, 0.65 * w, 0.75 * h)
    moved = changed(crop(b, *graph), crop(a, *graph))
    check("graph moved between the two screendumps", moved > 0.01, f"{moved * 100:.1f} percent of graph bytes changed")
    field = (0.03 * w, 0.9 * h, 0.7 * w, h)
    typed = changed(crop(b, *field), crop(a, *field))
    check("text input changed after typing", typed > 0.002, f"{typed * 100:.2f} percent of field bytes changed")
    stable = mean_abs(crop(b, *title), crop(a, *title))
    check("title unchanged by the input", stable <= tol, f"mean abs diff {stable:.4f}")
    sys.exit(0 if ok else 1)


main()
