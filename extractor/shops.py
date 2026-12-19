"""Extract offline inventories, not live availability or current market prices."""

import json
import re

from base import comps, csvout, label, save, sub
from db import ch, offs, types
from pak import entries, extract, sha

shops = []
inventory = []
errors = []
for p, s in entries(ch, re.compile(r"(?i)^data/scripts/shopinventories/.*\.json\t")):
    try:
        buf = extract(ch, s)
        if not buf:
            errors.append([p, "Fichier vide"])
            continue
        v = json.loads(buf.decode("utf-8-sig"))
        gid = v.get("ShopID")
        inv = v.get("Collection", v)["Inventory"]
        prefix = "Collection." if "Collection" in v else ""
        shops.append([p, sha(buf), gid, len(inv)])
        for i, t in enumerate(inv):
            for j, g in enumerate(t["ID"]["ID"]):
                k = offs.get(g)
                inventory.append(
                    [
                        p,
                        gid,
                        f"{prefix}Inventory[{i}].ID.ID[{j}]",
                        g,
                        k,
                        label(k)
                        if k and k.startswith("EntityClassDefinition.")
                        else "",
                        t.get("BuyPrice"),
                        t.get("SellPrice"),
                        t.get("CurrentInventory"),
                        t.get("MaxInventory"),
                        t.get("RentalOfferings"),
                    ]
                )
    except Exception as ex:
        errors.append([p, str(ex)[:120]])
csvout(
    "inventaires-locaux.csv",
    "Fichier|ShopID|Champ|GUID|Référence DCB|Nom|BuyPrice brut|SellPrice brut|CurrentInventory brut|MaxInventory brut|RentalOfferings",
    inventory,
)
save("index-inventaires.json", {"fichiers": shops, "erreurs": errors})
shop = [
    (k, i, sub(x, "offlineInventoryJSON", "franchise", "shopInventoryType"))
    for k in types["EntityClassDefinition"]
    for i, x in comps(k, ["SShopComponentParams"])
]
save("kiosques.json", shop)
