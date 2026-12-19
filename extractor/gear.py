"""Index items, compatible ports and default equipment independently of ownership."""

from base import comps, csvout, key, lines, record, save, sub
from db import get, ids, paths, tr, types, walk

items = []
ports = []
loot = []
links = []
ships = {}
profile_rows = []
ammo = []
index = {key(k).lower(): k for k in types["EntityClassDefinition"]}
for k in types["EntityClassDefinition"]:
    for j, x in comps(
        k,
        {
            "SAttachableComponentParams",
            "SEntityComponentDefaultLoadoutParams",
            "SItemPortContainerComponentParams",
            "LootGenerationComponentParams",
            "VehicleComponentParams",
            "SAmmoContainerComponentParams",
        },
    ):
        p = f"Components[{j}]"
        if x["_"] == "SAttachableComponentParams":
            a = x["AttachDef"]
            n = a["Localization"]["Name"]
            items.append(
                [
                    k,
                    ids[k],
                    paths[k],
                    p + ".AttachDef",
                    n,
                    tr(n),
                    a["Type"],
                    a["SubType"],
                    a["Size"],
                    a["Grade"],
                    a["Manufacturer"],
                    a["Tags"],
                ]
            )
        if x["_"] == "VehicleComponentParams":
            ships[k] = (p, x["vehicleDefinition"])
            profile_rows.append(
                [
                    k,
                    p,
                    x.get("manufacturer"),
                    tr(x.get("vehicleName")),
                    tr(x.get("vehicleDescription")),
                    x.get("crewSize"),
                    tr(x.get("vehicleCareer")),
                    tr(x.get("vehicleRole")),
                    x.get("vehicleCareerRef"),
                    x.get("vehicleRoleRef"),
                    x.get("modification"),
                ]
            )
        if x["_"] == "SAmmoContainerComponentParams":
            ammo.append(
                [
                    k,
                    p,
                    x.get("ammoParamsRecord"),
                    x.get("initialAmmoCount"),
                    x.get("maxAmmoCount"),
                    x.get("lowAmmoWarningPercentage"),
                ]
            )
        if x["_"] == "SEntityComponentDefaultLoadoutParams":
            for path, entry in walk(x, p):
                if type(entry) == dict and (
                    entry.get("entityClassName") or entry.get("entityClassReference")
                ):
                    ref = entry.get("entityClassReference")
                    name0 = entry.get("entityClassName") or key(ref)
                    ref = ref or index.get(name0.lower())
                    links.append(
                        [k, path, entry.get("itemPortName"), name0, ref, ids.get(ref)]
                    )
        if x["_"] == "SItemPortContainerComponentParams":
            for i, port in enumerate(x["Ports"]):
                ports.append(
                    [
                        k,
                        p + f".Ports[{i}]",
                        sub(
                            port,
                            "Name",
                            "DisplayName",
                            "MinSize",
                            "MaxSize",
                            "Types",
                            "Flags",
                            "RequiredPortTags",
                            "Tags",
                            "PortTags",
                            "itemPortRules",
                            "AttachmentImplementation",
                        ),
                    ]
                )
        if x["_"] == "LootGenerationComponentParams":
            loot.append(record(k, {p: x}))
print(
    "items,loadouts,ports,loot,ships",
    len(items),
    len(links),
    len(ports),
    len(loot),
    len(ships),
)
csvout(
    "fiches.csv",
    "Entité|GUID|Chemin|Champ|Clé|Nom|Type|Sous-type|Taille|Grade|Fabricant|Tags",
    items,
)
csvout(
    "montages.csv",
    "Parent|Champ|Port|entityClassName|Entité résolue par nom|GUID cible",
    links,
)
csvout("ports-dcb.csv", "Parent|Champ|Définition", ports)
lines("conteneurs.jsonl", loot)
loots = [
    record(k, get(k))
    for s in (
        "LootTableV3Record",
        "LootArchetypeV3Record",
        "LootTable",
        "LootArchetype",
        "ShopFranchise",
        "GlobalShopBuyingParams",
        "GlobalShopSellingParams",
        "GlobalShopCommodityParams",
    )
    for k in types[s]
]
lines("butin-et-boutiques.jsonl", loots)

save("vehicules.json", ships)

csvout(
    "vehicle_profiles.csv",
    "Record|Field|Manufacturer|Name|Description|Crew|Career|Role|CareerRef|RoleRef|Modification",
    profile_rows,
)
csvout("ammo_containers.csv", "Record|Field|Ammunition|Initial|Maximum|Warning", ammo)
