from itertools import product
from unittest import TestCase
from unittest.mock import patch

import interactions


class AnimalCare(TestCase):
    def test_each_exchange_conserves_the_product_and_records_the_right_action(self):
        cases = dict(ranch_dye={}, ranch_container={})
        for mode, cost in [("Creative", 0), ("Survival", 1)]:
            for dye, color in enumerate(reversed(range(16))):
                wool = dict(id=35, meta=color, count=[2, 1, 3][dye % 3])
                cases["ranch_dye"][f"{mode}/{dye}"] = dict(
                    item=351, dye=dye, wool=wool, fleece=color+16, damage=237+cost,
                    tool=359, wear=cost, dye_uses=1, shear_uses=1)
            for animal, item, count, output in [
                ("Cow", 325, 1, 335), ("Mooshroom", 325, 1, 335),
                ("Mooshroom", 281, 1, 282), ("Mooshroom", 281, 2, 282),
            ]:
                for space, slot in [("belt", 0), ("bag", 9), ("full", None)]:
                    hand = dict(id=item, meta=0, count=count-cost)
                    product = dict(id=output, meta=0, count=1)
                    if cost == count:
                        hand, slot = product, 5
                    cases["ranch_container"][f"{animal}/{item}/{count}/{mode}/{space}"] = dict(
                        item=item, product=output, hand=hand, slot=slot, uses=1,
                        sound="FillBowl" if output == 282 else "FillMilk",
                        drops=[] if slot is not None else [product])
        interactions.validate_ranch(cases)
        for group, key, field, bad in [
            ("ranch_dye", "Creative/15", "wear", 1),
            ("ranch_dye", "Survival/1", "dye_uses", 0),
            ("ranch_dye", "Survival/0", "wool", dict(id=35, count=2, meta=0)),
            ("ranch_container", "Cow/325/1/Survival/bag", "slot", 9),
            ("ranch_container", "Mooshroom/281/2/Survival/full", "drops", []),
            ("ranch_container", "Mooshroom/281/1/Creative/belt", "sound", "FillMilk"),
        ]:
            with patch.dict(cases[group][key], {field: bad}), self.assertRaisesRegex(ValueError, field):
                interactions.validate_ranch(cases)
        del cases["ranch_dye"]["Survival/14"]
        with self.assertRaisesRegex(ValueError, "Survival/14"):
            interactions.validate_ranch(cases)
