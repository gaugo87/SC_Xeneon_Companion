"""Unit tests for local ship stats. No game files or connection required."""
import sqlite3
import unittest
from xml.etree import ElementTree

from extractor.combat import capacity, gun_stats, hull_parts, mounted_grids, number, signatures


class ShipStockTests(unittest.TestCase):
    def test_scm_uses_one_online_state_per_mount_and_omits_quantum(self):
        def part(em, ir=0, pips=0, minimum=0):
            return [{"states": [
                {"name": "Travelling", "signatureParams": {"EMSignature": {"nominalSignature": 99999}}},
                {"name": "Online",
                 "deltas": [{"consumption": {"resource": "Power", "resourceAmountPerSecond": {"units": pips}},
                             "minimumConsumptionFraction": minimum}],
                 "signatureParams": {"EMSignature": {"nominalSignature": em},
                                     "IRSignature": {"nominalSignature": ir}}}
            ]}]
        items = {
            "Cooler": part(1130, 5500), "PowerPlant": part(7430),
            "LifeSupportGenerator": part(625, pips=2), "Radar": part(2400, pips=6),
            "Shield": part(1800, pips=4), "QuantumDrive": part(34700), "WeaponGun": part(1040),
        }
        counts = {"Cooler": 2, "PowerPlant": 2, "WeaponGun": 4}
        mounts = [("", item, item, None) for item in items for _ in range(counts.get(item, 1))]
        radar = {"crossSectionParams": {"crossSection": {"x": 10500, "y": 3125, "z": 24000}}}
        self.assertEqual(signatures(radar, mounts, items.get), dict(em=23743, ir=4529, csZ=24000))
        items["Radar"] = part(2400, pips=6, minimum=0.5)
        self.assertEqual(signatures({}, mounts, items.get), dict(em=24143, ir=4529, csZ=None))
        items["Radar"] = []
        self.assertEqual(signatures(radar, mounts, items.get), dict(em=None, ir=4529, csZ=24000))
        items["Cooler"] *= 2  # Ambiguous online state.
        self.assertEqual(signatures(radar, mounts, items.get), dict(em=None, ir=None, csZ=24000))
        self.assertEqual(signatures(None, [], items.get), dict(em=None, ir=None, csZ=None))

    def test_destroy_belongs_only_to_its_part(self):
        tree = ElementTree.fromstring("""
            <Vehicle><Parts><Part name="plate" damageMax="90"><Parts>
              <Part name="body" damageMax="35"><DamageBehaviors>
              <DamageBehavior><Group name="Destroy"/></DamageBehavior>
              </DamageBehaviors></Part><Part name="effect" damageMax="0"/>
            </Parts></Part></Parts></Vehicle>""")
        self.assertEqual(hull_parts(tree), [["body", 35, True], ["plate", 90, False]])

    def test_use_whole_scu_and_ignore_invalid_readings(self):
        self.assertEqual(capacity({"interiorDimensions": {"x": 5, "y": 11.25, "z": 2.5}}), 72)
        self.assertIsNone(capacity({}))
        for raw in ("nan", None, -1, "inf"):
            self.assertIsNone(number(raw))

    def test_lifts_count_per_mount_and_respect_overridden_ports(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        db.executescript("""
            CREATE TABLE ships(record);
            CREATE TABLE items(record,item_type);
            CREATE TABLE loadouts(parent,source_field,port,item);
            INSERT INTO ships VALUES ('s');
            INSERT INTO items VALUES ('rack','Door'), ('grid','CargoGrid'),
                ('lift','AttachedPart'), ('replacement','CargoGrid'), ('crafter','Crafter');
            INSERT INTO loadouts VALUES
               ('rack','loadout.entries[0]','Cargo','grid'),
               ('s','v.loadout.entries[0]','p1','rack'),
               ('s','v.loadout.entries[1]','p2','rack'),
               ('s','v.loadout.entries[2]','p3','rack'),
               ('s','v.loadout.entries[2].loadout.entries[0]','cargo','replacement'),
               ('s','v.loadout.entries[3]','p4','lift'),
               ('s','v.loadout.entries[4]','p5','crafter');
        """)
        found = list(mounted_grids(db, lambda item: {"cargo": "external"}))
        self.assertCountEqual(found, [("s", "grid"), ("s", "grid"), ("s", "external")])

    def test_damage_is_per_projectile(self):
        gun = {"fireActions": [{"sequenceEntries": [
            {"weaponAction": {"launchParams": {"pelletCount": 8}}}]}]}
        ammo = {"projectileParams": {"damage": {"DamagePhysical": 50, "DamageEnergy": 0}}}
        self.assertEqual(gun_stats([gun], ammo), dict(energy=0, physical=50, pellets=8))
        self.assertIsNone(gun_stats([], {})["energy"])
