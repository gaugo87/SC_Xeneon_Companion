"""Resolve geology, resource signatures and possible cluster sizes."""

import json
from pathlib import Path

from base import csvout, enum, lines, record, save
from db import ch, get, ids, offs, rec, tr, types

soc = json.loads(Path(ch + ".soc").read_text(encoding="utf8"))
locations = {
    offs.get(x["provider"].get("preset")): x for x in soc if x["child"] and x["star"]
}
refs = set()


def ref(k):
    refs.add(k)
    return get(k)


modes = {
    "SpaceShip_Mineables": "Vaisseau",
    "GroundVehicle_Mineables": "ROC / véhicule",
    "FPS_Mineables": "À pied",
}
rad = types["RadarSystemGlobalParams"][0]
idx = enum("ESignatureType").index("Resource")
rsname = ref(rad)["signatureSystemParams"]["signatureTypeParams"][idx]["displayName"]

rows = []
gaps = []
cluster_rows = set()
for k in sorted(types["HarvestableProviderPreset"]):
    x = locations.get(k)
    place = ""
    if x:
        place = tr(ref(x["star"])["name"]).strip()
    d = ref(k)
    for i, g in enumerate(d["harvestableGroups"]):
        if g["groupName"] not in modes:
            continue
        for j, a in enumerate(g["harvestables"]):
            path = f"harvestableGroups[{i}].harvestables[{j}]"
            hp = a["harvestable"]
            entity = ref(hp)["entityClass"] if hp else a["harvestableEntityClass"]
            if not entity or entity not in rec:
                gaps.append([k, path, entity])
                continue
            co = {x["_"]: (n, x) for n, x in enumerate(get(entity)["Components"])}
            if "MineableParams" not in co or "SSCSignatureSystemParams" not in co:
                gaps.append([k, path, entity])
                continue
            mi, mc = co["MineableParams"]
            si, sc = co["SSCSignatureSystemParams"]
            cp = mc["composition"]
            if not cp:
                gaps.append([k, path, entity])
                continue
            sig = sc["radarProperties"]["baseSignatureParams"]
            rs = sig["signatures"][idx]
            cluster = a["clustering"]
            cl = ref(cluster) if cluster else {}
            sizes = sorted(
                {
                    n
                    for v in cl.get("clusterParamsArray", [])
                    if v["relativeProbability"] > 0
                    for n in range(v["minSize"], v["maxSize"] + 1)
                }
            )
            mat = ref(cp)["compositionArray"]
            ores = {}
            parts = []
            for m, part in enumerate(mat):
                el = part["mineableElement"]
                res = ref(el)["resourceType"]
                r = ref(res)
                if part["probability"] > 0 and part["maxPercentage"] > 0:
                    ores[res] = tr(r["displayName"])
                parts.append(
                    [
                        m,
                        el,
                        ids[el],
                        res,
                        ids[res],
                        tr(r["displayName"]),
                        part["minPercentage"],
                        part["maxPercentage"],
                        part["probability"],
                        r["refinedVersion"],
                    ]
                )
            sp = f"Components[{si}].radarProperties.baseSignatureParams.signatures[{idx}]"
            mpath = f"Components[{mi}].composition"
            row = [
                place,
                k,
                ids[k],
                path,
                g["groupName"],
                g["groupProbability"],
                a["relativeProbability"],
                len(d["areas"]),
                cluster,
                ids.get(cluster),
                hp,
                ids.get(hp),
                entity,
                ids[entity],
                mpath,
                cp,
                ids[cp],
                sp,
                rs,
            ]
            for part in parts:
                rows.append(row + part)
            for size0 in sizes:
                cluster_rows.add((cluster, size0))
save("ecarts-minage.json", gaps)
csvout(
    "minage.csv",
    "Lieu confirmé|Table|GUID table|Champ|Mode|Poids groupe|Poids relatif|Zones modifiées|Grappe|GUID grappe|Profil|GUID profil|Roche|GUID roche|Champ composition|Composition|GUID composition|Champ RS|RS|Indice partie|Élément|GUID élément|Ressource|GUID ressource|Nom|Min %|Max %|Probability|Produit raffiné",
    rows,
)
lines(
    "parametres-minage.jsonl",
    (
        record(k, get(k))
        for k in sorted(refs)
        if not k.startswith("EntityClassDefinition.")
    ),
)

csvout("clusters.csv", "Cluster|Size", sorted(cluster_rows))
