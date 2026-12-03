"""python3 -I .claude/skills/dachshund-animate/scripts/test_key_magenta.py"""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from key_magenta import key  # noqa: E402

LOGO = [(1, 31, 44), (248, 165, 94), (252, 239, 218), (2, 117, 133), (34, 181, 191), (253, 210, 101)]


def px(*colours):
    return np.array([colours], np.uint8)


def test_magenta_is_fully_transparent():
    assert key(px((255, 0, 255)))[0, 0, 3] == 0


def test_every_logo_colour_stays_opaque_and_unchanged():
    out = key(px(*LOGO))
    assert (out[0, :, 3] == 255).all()
    assert (out[0, :, :3] == np.array(LOGO)).all()


def test_half_blended_edge_is_half_alpha_with_no_pink_fringe():
    cream = np.array(LOGO[2], np.float32)
    edge = (0.5 * cream + 0.5 * np.array([255, 0, 255])).round().astype(np.uint8)
    out = key(px(LOGO[2], tuple(edge), (255, 0, 255)))[0, 1]
    assert abs(int(out[3]) - 128) <= 3
    assert np.abs(out[:3].astype(int) - cream).max() <= 4


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)
