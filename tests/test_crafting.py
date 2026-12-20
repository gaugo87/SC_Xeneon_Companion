"""Synthetic DataCore records. No catalogue or running game needed."""
import unittest

from extractor.crafting import LINEAR, PROPERTY, curve, slots, weapon_stats


def effect(parts):
    return {"gameplayPropertyRecord": PROPERTY + "Weapon_FireRate", "valueRanges": parts}


class CraftingTests(unittest.TestCase):
    def test_select_context_follows_the_exact_leaf(self):
        leaf = {"_": "CraftingCost_Item"}
        part = dict(_=LINEAR, startQuality=0, endQuality=1000,
                    modifierAtStart=0.879999995, modifierAtEnd=1.120000001)
        ctx = {"gameplayPropertyModifiers": {"gameplayPropertyModifiers": [effect([part])]}}
        branch = dict(_="CraftingCost_Select", options=[leaf], context=[ctx])
        root = dict(_="CraftingCost_Select", options=[leaf, branch])
        get = lambda _: {"displayTransformation": None}
        result = slots(root, "costs", get)
        self.assertEqual(list(result), ["costs.options[1].options[0]"])
        self.assertEqual(next(iter(result.values()))[0]["ranges"], [[0, 1000, .88, 1.12]])
        branch["options"].append(leaf)
        self.assertEqual(slots(root, "costs", get), {})

    def test_missing_unknown_and_overlapping_ranges(self):
        part = dict(_=LINEAR, startQuality=500, endQuality=1000,
                    modifierAtStart=1, modifierAtEnd=1.2)
        for ranges in ([None], [part, part], [dict(part, _="Unknown")],
                       [dict(part, endQuality=300)], [dict(part, modifierAtEnd=float("nan"))]):
            self.assertIsNone(curve(effect(ranges), lambda _: {}))
        get = lambda _: {"displayTransformation": {
            "_": "CraftingDisplayTransformation_ConvertFactorToNegatedPercentChange"}}
        self.assertTrue(curve(effect([part]), get)["inverse"])

    def test_pips_use_signed_integer_steps(self):
        part = dict(_=LINEAR+"IntegerAdditive", startQuality=0, endQuality=399,
                    additiveModifierAtStart=-1, additiveModifierAtEnd=-1)
        got = curve(effect([part]), lambda _: {})
        self.assertTrue(got["additive"])
        self.assertEqual(got["ranges"], [[0, 399, -1, -1]])

    def test_primary_mode_and_projectile(self):
        items = {
            "gun": {"Components": [{"_": "SCItemWeaponComponentParams", "ammoContainerRecord": "mag",
                "fireActions": [{"_": "SWeaponActionFireRapidParams", "fireRate": 600},
                                {"_": "SWeaponActionFireChargedParams", "fireRate": 200}]}]},
            "mag": {"Components": [{"_": "SAmmoContainerComponentParams", "ammoParamsRecord": "ammo"}]},
            "ammo": {"projectileParams": {"damage": {"DamageEnergy": 17.5}}},
        }
        self.assertEqual(weapon_stats("gun", items.get, items),
                         {"Weapon_FireRate": 600, "Weapon_Damage": 17.5})
        del items["ammo"]
        self.assertEqual(weapon_stats("gun", items.get, items), {"Weapon_FireRate": 600})
