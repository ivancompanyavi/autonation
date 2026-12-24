"""What the founder rides: the company's own scooter. (What the rest of the gear does is in `crates/client/src/gear.rs`.)

Not in the library, though its pieces are: the web build leaves the library behind, and the scooter is in it.
"""
import math

from library import furniture, kit


def scooter():
    """Under the player's feet: it points the way they look."""
    with kit.placed(turn=-math.pi / 2):
        furniture.scooter(("FOUNDER", ""))


MODELS = {
    "gear_scooter": scooter,
}
