"""Index quality modifiers by their exact recipe branch. No game files are changed."""

import hashlib
import json
import math
import os
import sqlite3
from pathlib import Path

LINEAR = "CraftingGameplayPropertyModifierValueRange_Linear"
PROPERTY = "CraftingGameplayPropertyDef.GPP_"


def curve(modifier, get):
    ref = modifier.get("gameplayPropertyRecord")
    if not ref or not ref.startswith(PROPERTY):
        return None
    parts = []
    additive = None
    for part in modifier.get("valueRanges") or ():
        if not part:
            continue
        kind = part.get("_")
        if kind not in (LINEAR, LINEAR + "IntegerAdditive"):
            return None
        add = kind != LINEAR
        if additive is not None and additive != add:
            return None
        additive = add
        stem = "additiveModifierAt" if add else "modifierAt"
        values = [part.get("startQuality"), part.get("endQuality"),
                  part.get(stem + "Start"), part.get(stem + "End")]
        if not all(type(v) in (float, int) and math.isfinite(v) for v in values):
            return None
        low, high, start, end = values
        # The integer curves are discrete steps. Do not guess rounding rules.
        if not 0 <= low <= high <= 1000 or ((add or low == high) and start != end):
            return None
        parts.append([low, high, round(start, 6), round(end, 6)])
    if not parts:
        return None
    parts.sort()
    if any(a[1] >= b[0] for a, b in zip(parts, parts[1:])):
        return None
    transform = get(ref).get("displayTransformation") or {}
    return dict(key=ref[len(PROPERTY):], ranges=parts, additive=additive,
                inverse=transform.get("_") == "CraftingDisplayTransformation_ConvertFactorToNegatedPercentChange")


def slots(cost, path, get):
    """Propagate a selection's effects only down unambiguous single-leaf branches."""
    result = {}

    def visit(node, field, inherited):
        effects = list(inherited)
        for ctx in node.get("context") or ():
            data = (ctx or {}).get("gameplayPropertyModifiers") or {}
            for mod in data.get("gameplayPropertyModifiers") or ():
                effect = curve(mod or {}, get)
                if effect:
                    effects.append(effect)
        if node["_"] == "CraftingCost_Select":
            options = node["options"]
            if effects and len(options) != 1:
                return False
            return all(visit(child, f"{field}.options[{i}]", effects)
                       for i, child in enumerate(options))
        if node["_"] not in ("CraftingCost_Item", "CraftingCost_Resource"):
            return False
        if effects:
            result[field] = effects
        return True

    return result if visit(cost, path, []) else {}


def weapon_stats(product, get, records):
    """Nominal primary fire only. Never count multiple pellets, modes or falloff twice."""
    stats = {}
    if product not in records:
        return stats
    components = get(product).get("Components") or ()
    weapon = next((w for w in components if w and w["_"] == "SCItemWeaponComponentParams"), {})
    actions = weapon.get("fireActions") or []
    action = (actions[0] or {}) if actions else {}
    rate = action.get("fireRate")
    if action.get("_") in ("SWeaponActionFireRapidParams", "SWeaponActionFireSingleParams") and rate and rate > 0:
        stats["Weapon_FireRate"] = rate
    magazine = weapon.get("ammoContainerRecord")
    containers = get(magazine).get("Components") if magazine in records else components
    ammo = next((c.get("ammoParamsRecord") for c in containers or ()
                 if c and c["_"] == "SAmmoContainerComponentParams"), None)
    if ammo in records:
        damage = (get(ammo).get("projectileParams") or {}).get("damage") or {}
        total = sum(damage.get(name) or 0 for name in ("DamagePhysical", "DamageEnergy"))
        if total > 0 and not any(v for k, v in damage.items()
                                 if k.startswith("Damage") and k not in ("DamagePhysical", "DamageEnergy")):
            stats["Weapon_Damage"] = round(total, 6)
    return stats


def generate(database, output, channel):
    from db import b, get, rec

    source = sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        meta = {k: json.loads(v) for k, v in source.execute(
            "SELECT key,value FROM metadata WHERE key IN ('identity','files')")}
        identity = meta["identity"]
        if identity["channel"] != channel or hashlib.sha256(b).hexdigest() != meta["files"]["dcb"]["sha256"]:
            raise ValueError("Crafting data does not match the catalogue")
        rows = []
        for plan, tier, path, product in source.execute(
                "SELECT blueprint,tier,source_field,product FROM recipes"):
            recipe = get(plan)["blueprint"]["tiers"][tier]["recipe"]
            effects = slots(recipe["costs"]["mandatoryCost"], path + ".mandatoryCost", get)
            if not effects:
                continue
            base = {}
            if any(e["key"] in ("Weapon_Damage", "Weapon_FireRate")
                   for group in effects.values() for e in group):
                base = weapon_stats(product, get, rec)
            data = json.dumps(dict(slots=effects, base=base), separators=(",", ":"), allow_nan=False)
            rows.append((plan, tier, channel, str(identity["build"]), data))
    finally:
        source.close()
    # Keep the published catalogue immutable. The new index lives in its generation.
    out = sqlite3.connect(output)
    try:
        with out:
            out.execute("""CREATE TABLE crafting(
                blueprint TEXT, tier INTEGER, channel TEXT, build TEXT, data TEXT,
                PRIMARY KEY (blueprint,tier)) WITHOUT ROWID""")
            out.executemany("INSERT INTO crafting VALUES (?,?,?,?,?)", rows)
            out.execute("PRAGMA user_version=1")
    finally:
        out.close()
    return len(rows)


if __name__ == "__main__":
    print("Crafting simulations:", generate(
        Path("result/catalog.sqlite"), Path("result/crafting.sqlite"), os.environ["SC"]))
