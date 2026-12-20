"""Stock ship data for the Ships tab. Only read an exact, local catalogue build."""
import json
import math
import re
import sqlite3
from collections import Counter, defaultdict
from functools import lru_cache
from pathlib import Path
from xml.etree import ElementTree


def number(value):
    try:
        n = float(value)
        if math.isfinite(n) and n >= 0:
            return round(n, 4)
    except (ValueError, TypeError):
        pass
    return None


def hull_parts(tree):
    """Keep parts separate. A Destroy group on a child does not apply to its parent."""
    parts = []
    for part in tree.findall("./Parts//Part"):
        hp = number(part.get("damageMax"))
        if not hp:
            continue
        behaviors = part.findall("./DamageBehaviors/DamageBehavior")
        vital = any(
            action.get("class") == "Destroy"
            or any(group.get("name") == "Destroy" for group in action.findall("Group"))
            for action in behaviors
        )
        parts.append([part.get("name", ""), hp, vital])
    return sorted(parts, key=lambda p: (not p[2], -p[1], p[0]))


def gun_stats(components, ammo):
    # A volley can contain multiple pellets. Never sum them for armour checks.
    projectile = ammo.get("projectileParams") or {}
    damage = projectile.get("damage") or {}
    energy, physical = (number(damage.get("Damage" + t)) for t in ("Energy", "Physical"))
    pellets = set()
    for component in components:
        for action in component.get("fireActions") or []:
            for entry in action.get("sequenceEntries") or []:
                weapon = entry.get("weaponAction") or {}
                launch = weapon.get("launchParams") or {}
                if launch.get("pelletCount"):
                    pellets.add(launch["pelletCount"])
    count = next(iter(pellets)) if len(pellets) == 1 else None
    return dict(energy=energy, physical=physical, pellets=count)


def capacity(container):
    """Whole SCU cells on this stock cargo grid. Ignore personal storage."""
    dims = container.get("interiorDimensions") or {}
    edges = [number(dims.get(axis)) for axis in "xyz"]
    if not all(edges):
        return None
    return math.prod(math.floor((edge + 0.0001) / 1.25) for edge in edges) or None


# A normalized stock SCM comparison, not live power allocation. See docs/dashboard.md.
# Use the same cooling load for every ship so IR estimates are comparable.
REFERENCE_COOLING_LOAD = 28 / 68
SIGNAL_ITEMS = {"PowerPlant", "Cooler", "Shield", "Radar", "LifeSupportGenerator", "WeaponGun"}


def scm_power(kind, state):
    """Approximate the contribution of an online item under the reference load."""
    if kind not in {"Shield", "Radar", "LifeSupportGenerator"}:
        return 1.0
    for delta in state.get("deltas") or []:
        load = delta.get("consumption") or {}
        if load.get("resource") != "Power":
            continue
        units = number((load.get("resourceAmountPerSecond") or {}).get("units"))
        if units:
            target = 0.75 if kind == "Shield" else (2 if kind == "Radar" else 1) / units
            minimum = number(delta.get("minimumConsumptionFraction")) or 0
            return min(1.0, max(minimum, target))
    return None


def signatures(radar, loadout, components):
    """Read Z directly. Keep each estimate independent when inputs are missing."""
    section = ((radar or {}).get("crossSectionParams") or {}).get("crossSection") or {}
    cs_z = number(section.get("z"))
    em, ir = [], []
    kinds = set()
    for _, item, kind, _ in loadout:
        if kind not in SIGNAL_ITEMS:
            continue
        kinds.add(kind)
        online = [state for part in components(item) for state in part.get("states") or []
                  if state and state.get("name") == "Online" and state.get("signatureParams")]
        state = online[0] if len(online) == 1 else {}
        signal = state.get("signatureParams", {})
        nominal = number((signal.get("EMSignature") or {}).get("nominalSignature"))
        fraction = scm_power(kind, state)
        em.append(nominal * fraction if nominal is not None and fraction is not None else None)
        if kind == "Cooler":
            ir.append(number((signal.get("IRSignature") or {}).get("nominalSignature")))
    complete = {"PowerPlant", "Cooler", "Radar"} <= kinds and None not in em
    return dict(em=math.floor(sum(em) + 0.5) if complete else None,
                ir=math.floor(sum(ir) * REFERENCE_COOLING_LOAD + 0.5) if ir and None not in ir else None,
                csZ=cs_z)


def mounted_grids(db, external):
    """Include grids carried by stock lifts and racks, once per installed mount."""
    defaults = defaultdict(dict)
    for parent, port, item in db.execute("""
        SELECT l.parent, l.port, l.item FROM loadouts l
        JOIN items grid ON grid.record=l.item AND grid.item_type='CargoGrid'
    """):
        defaults[parent][(port or "").lower()] = item
    assignments = defaultdict(set)
    mounts = []
    for parent, path, port, item, kind in db.execute("""
        SELECT l.parent,l.source_field,l.port,l.item,i.item_type FROM loadouts l
        JOIN ships s ON l.parent=s.record LEFT JOIN items i ON l.item=i.record
    """):
        assignments[parent].add((path.rsplit(".loadout.entries[", 1)[0], (port or "").lower()))
        if kind in ("Door", "Module", "AttachedPart", "Container", "Room", "Misc"):
            mounts.append((parent, path, item))
    for parent, path, item in mounts:
        for port, grid in (defaults.get(item) or external(item)).items():
            if (path, port) not in assignments[parent]:
                yield parent, grid


def collect(db, get, records, read_parts, read_loadout):
    @lru_cache(maxsize=600)
    def components(key):
        if not key or key not in records:
            return []
        return [v for v in get(key).get("Components", []) if v]

    def value(key, prop):
        return next((v[prop] for v in components(key) if v.get(prop) is not None), None)

    def cargo(item):
        ref = value(item, "containerParams")
        return capacity(get(ref)) if isinstance(ref, str) and ref in records else None

    grids_by_key = {key.lower(): key for key, in db.execute(
        "SELECT record FROM items WHERE item_type='CargoGrid'"
    )}

    @lru_cache(maxsize=None)
    def external(item):
        path = (value(item, "loadout") or {}).get("loadoutPath")
        if not path:
            return {}
        return {port.lower(): grids_by_key[key] for port, name in read_loadout(path)
                if (key := "entityclassdefinition." + name.lower()) in grids_by_key}

    guns = {}
    for key, name, size, ammo in db.execute("""
        SELECT DISTINCT i.record,i.name,i.size,a.ammo FROM items i
        JOIN ammo_containers a USING(record) JOIN records r USING(record)
        WHERE i.item_type='WeaponGun' AND r.path LIKE '%/ships/%'
    """):
        stats = gun_stats(components(key), get(ammo) if ammo in records else {})
        guns[key.split(".", 1)[-1].lower()] = dict(name=name, size=size, **stats)

    equipment = defaultdict(list)
    for parent, port, item, kind, label in db.execute("""
        SELECT l.parent,l.port,l.item,i.item_type,i.name FROM loadouts l
        JOIN ships s ON l.parent=s.record LEFT JOIN items i ON l.item=i.record
        WHERE i.item_type IN ('Shield','Armor','WeaponGun','CargoGrid',
                              'PowerPlant','Cooler','Radar','LifeSupportGenerator')
           OR l.port LIKE '%shield_generator%' OR l.item LIKE '%.Controller_Flight_%'
    """):
        equipment[parent].append(((port or "").lower(), item, kind, label))
    for parent, item in mounted_grids(db, external):
        equipment[parent].append(("", item, "CargoGrid", None))

    ships = {}
    # Prefer the updated stock GS model to a same-name legacy hull. Use one
    # record throughout, so the projection, armour, parts and signatures agree.
    for name, record, key, xml, role in db.execute("""
        SELECT s.name,s.record,s.class_name,s.vehicle_xml,v.role FROM ships s
        JOIN records r USING(record) LEFT JOIN vehicle_profiles v USING(record)
        WHERE r.path LIKE '%/spaceships/%' AND s.name NOT LIKE '<%' AND s.name!=''
          AND s.vehicle_xml LIKE '%.xml'
        ORDER BY s.class_name GLOB '*_GS' DESC, length(s.class_name),s.class_name
    """):
        if name in ships or re.search(
            r"_(AI|PU|NPC|S42|SQ42|Unmanned|Exec|Salvage|Template|Test)(_|$)", key, re.I
        ) or key.lower().startswith("probe_"):
            continue
        loadout = equipment[record]
        armor = [item for _, item, kind, _ in loadout if kind == "Armor"]
        rule = value(armor[0], "armorDeflection") if len(armor) == 1 else None
        threshold = (rule or {}).get("deflectionValue") or {}
        shields = [number(value(item, "MaxShieldHealth")) for port, item, kind, _ in loadout
                   if kind == "Shield" or "shield_generator" in port]
        stock = Counter(label for _, _, kind, label in loadout if kind == "WeaponGun" and label)
        # A plate can also be classified as CargoGrid. Only count its mounted
        # containers, never the plate itself.
        grids = [cargo(item) for _, item, kind, _ in loadout if kind == "CargoGrid"
                 and value(item, "containerParams")]
        flight = next((v for _, item, _, _ in loadout if item and ".Controller_Flight_" in item
                       for v in components(item) if v.get("scmSpeed") is not None), {})
        rates = flight.get("maxAngularVelocity") or {}
        ships[name] = dict(
            name=name, key=key, role=role, parts=read_parts(xml),
            nav=number(flight.get("maxSpeed")), scm=number(flight.get("scmSpeed")),
            boost=number(flight.get("boostSpeedForward")),
            pitch=number(rates.get("x")), yaw=number(rates.get("z")), roll=number(rates.get("y")),
            stock=stock, scu=sum(grids) if grids and None not in grids else None,
            **signatures(value(record, "radarProperties"), loadout, components),
            energy=number(threshold.get("DamageEnergy")),
            physical=number(threshold.get("DamagePhysical")),
            shields=sum(shields) if shields and None not in shields else None,
        )
    return dict(ships=sorted(ships.values(), key=lambda s: s["name"].casefold()), guns=guns)


def generate(database, channel):
    from db import b, get, rec
    from pak import entries, extract, sha
    from soc import cry

    index = {p.lower(): stats for p, stats in entries(
        channel, re.compile(r"(?i)^data/scripts/(?:entities/vehicles/implementations/xml|loadouts)/[^\t]+\.xml\t")
    )}

    def read_xml(path):
        location = index.get("data/" + path.replace("\\", "/").lower().removeprefix("data/"))
        if not location:
            return None
        try:
            return cry(extract(channel, location))
        except (ElementTree.ParseError, ValueError, IndexError):
            return None

    @lru_cache(maxsize=None)
    def parts(path):
        tree = read_xml(path)
        return hull_parts(tree) if tree is not None else []

    @lru_cache(maxsize=None)
    def read_loadout(path):
        tree = read_xml(path)
        return [(item.get("portName", ""), item.get("itemName", ""))
                for item in tree.findall("./Items/Item")] if tree is not None else []

    db = sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        meta = {k: json.loads(v) for k, v in db.execute(
            "SELECT key,value FROM metadata WHERE key IN ('identity','files')"
        )}
        identity = meta["identity"]
        if identity["channel"] != channel or sha(b) != meta["files"]["dcb"]["sha256"]:
            raise ValueError("Ship data does not match the catalogue")
        result = collect(db, get, rec, parts, read_loadout)
        return dict(schema=2, channel=channel, build=str(identity["build"]), **result)
    finally:
        db.close()


if __name__ == "__main__":
    import os
    result = generate(Path("result/catalog.sqlite"), os.environ["SC"])
    Path("result/ship-stats.json").write_text(
        json.dumps(result, ensure_ascii=False, allow_nan=False, separators=(",", ":")),
        encoding="utf-8"
    )
