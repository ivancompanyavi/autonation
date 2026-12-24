"""What the founder rides: the company's own scooter. (What the rest of the gear does is in `crates/client/src/gear.rs`.)"""
import math

from . import furniture, kit


def scooter():
    """Under the player's feet: it points the way they look."""
    with kit.placed(turn=-math.pi / 2):
        furniture.scooter(("FOUNDER", ""))


MODELS = {
    "gear_scooter": ("the founder's electric scooter, standing up, pointing to the front", scooter),
}
