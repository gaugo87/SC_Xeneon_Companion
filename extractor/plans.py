"""Retain alternative ingredient branches, fabrication time and quality limits."""

from collections import Counter

from base import csvout, label, lines, record
from db import base, get, ids, paths, rec, size, tr, types, walk


def pure(x):
    if type(x) == list:
        return [pure(v) for v in x]
    if type(x) == dict:
        return {
            k: pure(v)
            for k, v in x.items()
            if k not in ("context", "gameplayPropertyModifiers")
        }
    return x


data = []
rows = []
recipes = []
kinds = Counter()
for k in types["CraftingBlueprintRecord"]:
    d = pure(get(k)["blueprint"])
    data.append(record(k, {"blueprint": d}))
    ent = d["processSpecificData"].get("entityClass")
    if not d.get("tiers"):
        continue
    for j, t in enumerate(d["tiers"]):
        costs = t["recipe"]["costs"]
        tm = costs["craftTime"]
        dt = (
            tm["days"] * 86400 + tm["hours"] * 3600 + tm["minutes"] * 60 + tm["seconds"]
        )
        path = f"blueprint.tiers[{j}].recipe.costs"
        recipes.append(
            [
                k,
                ids[k],
                paths[k],
                ent,
                ids.get(ent),
                label(ent),
                j,
                dt,
                path,
                costs["mandatoryCost"],
                costs["optionalCosts"],
            ]
        )
        for p, x in walk(costs, path):
            if type(x) != dict or not x["_"].startswith("CraftingCost_"):
                continue
            kinds[x["_"]] += 1
            if x["_"] == "CraftingCost_Select":
                continue
            ing = x.get("resource") or x.get("entityClass")
            qty = x["quantity"]
            value, unit = (
                (qty, "unité")
                if not isinstance(qty, dict)
                else next((v, u) for u, v in qty.items() if u != "_")
            )
            rows.append(
                [
                    k,
                    ent,
                    j,
                    dt,
                    p,
                    "optionnel" if "optionalCosts" in p else "arbre obligatoire",
                    ing,
                    ids.get(ing),
                    tr(get(ing)["displayName"])
                    if ing in types["ResourceType"]
                    else label(ing),
                    value,
                    unit,
                    x.get("minQuality"),
                ]
            )
csvout(
    "recettes.csv",
    "Plan|GUID|Chemin|Produit|GUID produit|Nom|Indice palier|Durée s|Champ|Arbre obligatoire|Options",
    recipes,
)
csvout(
    "ingredients.csv",
    "Plan|Produit|Indice palier|Durée s|Champ|Branche|Ingrédient|GUID|Nom|Quantité|Unité|Qualité min",
    rows,
)
lines("plans.jsonl", data)
lines(
    "pools-et-defauts.jsonl",
    (
        record(k, get(k))
        for s in ("BlueprintPoolRecord", "CraftingGlobalParams", "ResourceType")
        for k in types[s]
    ),
)
csvout(
    "index.csv",
    "Enregistrement|GUID|Chemin interne|Décalage décimal dans DCB|Taille structure",
    (
        [k, ids[k], paths[k], base[i] + j * size(i), size(i)]
        for k, (i, j) in rec.items()
    ),
)
csvout(
    "rangs.csv",
    "Piste|GUID|Ordre|Rang|GUID rang|Libellé|Seuil|Plafond piste",
    (
        [
            k,
            ids[k],
            i,
            r,
            ids[r],
            tr(get(r)["displayName"]),
            get(r)["minReputation"],
            get(k)["standingMap"]["reputationCeiling"],
        ]
        for k in types["SReputationScopeParams"]
        for i, r in enumerate(get(k)["standingMap"]["standings"])
        if r in rec
    ),
)
