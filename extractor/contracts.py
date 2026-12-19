"""Extract source conditions, localized offers and per-outcome reward pools."""

from base import csvout, enum, js, label, lines, names, record, sub
from db import get, ids, paths, rec, tr, types, walk


def simplify(x):
    if type(x) == dict:
        return {
            k: simplify(v)
            for k, v in x.items()
            if v is not None
            and v != []
            and v != ""
            and k
            not in (
                "commsNotification",
                "notification",
                "musicWwiseEvent",
                "contractStartCommsNotification",
                "contractEndCommsNotifications",
            )
        }
    if type(x) == list:
        return [simplify(v) for v in x]
    return x


def human(v):
    if v is None:
        return ""
    return tr(v) if type(v) == str else js(v)


def overrides(o):
    return {a["param"]: a["value"] for a in o.get("stringParamOverrides", [])}


def ranking(r):
    if type(r) != dict:
        return None
    k = r.get("reward")
    return [
        r.get("factionReputation"),
        r.get("reputationScope"),
        k,
        get(k)["reputationAmount"] if k in rec else None,
    ]


rewards = []
acquisition = []
goods = []
contractlist = []
briefs = []
var = []
mb = []
poolmap = {k: get(k)["blueprintRewards"] for k in types["BlueprintPoolRecord"]}


def source(k, path, pool, kind, variant="", chance=None, result=None, flag=""):
    arr = poolmap.get(pool, [])
    for j, r in enumerate(arr):
        plan = r["blueprintRecord"]
        acquisition.append(
            [
                kind,
                k,
                ids[k],
                path,
                variant,
                flag,
                chance,
                result,
                pool,
                ids.get(pool),
                len(arr),
                j,
                r["weight"],
                plan,
                ids.get(plan),
            ]
        )


def scan(k, d):
    for p, v in walk(d):
        if type(v) != dict:
            continue
        if v.get("_") == "MissionModifier_TemporaryBlueprint" and v.get(
            "blueprintPool"
        ):
            source(
                k, p + ".blueprintPool", v["blueprintPool"], "Modificateur temporaire"
            )
        if v.get("_") == "STierReward":
            for j, w in enumerate(v["blueprintPool"]):
                source(
                    k,
                    p + f".blueprintPool[{j}]",
                    w,
                    "Scénario · minPoints " + str(v.get("minPoints")),
                )


def catalog():
    for typ in [
        "ContractTemplate",
        "MissionBrokerEntry",
        "ContractGenerator",
        "MissionGiver",
        "MissionOrganization",
        "MissionType",
        "ContractDifficultyProfile",
        "ScenarioProgress",
        "MissionScenario",
        "FactionReputation",
        "SReputationScopeParams",
        "SReputationStandingParams",
        "SReputationRewardAmount",
        "SReputationMissionRewardBonusParams",
        "SReputationStateMissionResultModifierParams",
    ]:
        for k in types[typ]:
            d = get(k)
            if typ in [
                "MissionBrokerEntry",
                "ContractTemplate",
                "ScenarioProgress",
                "ContractGenerator",
            ]:
                scan(k, d)
            if typ == "MissionBrokerEntry":
                rw = d["missionReward"]
                mb.append(
                    [
                        k,
                        ids[k],
                        paths[k],
                        d["notForRelease"],
                        d["onceOnly"],
                        d["showAsOffer"],
                        d["title"],
                        tr(d["title"]),
                        tr(d["missionGiver"]),
                        d["missionGiverRecord"],
                        d["type"],
                        rw["reward"],
                        rw["max"],
                        rw["currencyType"],
                        rw["plusBonuses"],
                        rw["reputationBonus"],
                        [
                            ranking(x)
                            for x in d["missionResultReputationRewards"][0][
                                "reputationAmounts"
                            ]
                        ],
                        simplify(
                            sub(
                                d,
                                "requiredMissions",
                                "requiredCompletedMissionTags",
                                "reputationRequirements",
                                "reputationPrerequisites",
                                "requiredJournalEntries",
                                "requiredAreaTags",
                                "excludedAreaTags",
                                "availableDateSchedule",
                                "locationMissionAvailable",
                                "localityAvailable",
                                "missionBuyInAmount",
                                "invitationMission",
                                "requestOnly",
                                "initiallyActive",
                            )
                        ),
                    ]
                )
            if typ == "ContractGenerator":
                for gi, g in enumerate(d["generators"]):
                    for field, vv in g.items():
                        if type(vv) != list:
                            continue
                        for ci, c in enumerate(vv):
                            if type(c) != dict or "contractResults" not in c:
                                continue

                            path = f"generators[{gi}].{field}[{ci}]"
                            uid = c["id"]
                            temp = c["template"]
                            old = c.get("missionBrokerEntry")
                            t = get(temp, 4) if temp in rec else {}
                            o = get(old, 2) if old in rec else {}
                            flags = [
                                f"{a}.{v}"
                                for a, y in [
                                    ("g", g),
                                    ("c", c),
                                    ("modèle", t),
                                    ("broker", o),
                                ]
                                for v in ("notForRelease", "workInProgress")
                                if y.get(v)
                            ]
                            av = g["defaultAvailability"] or {}
                            txt = {
                                **overrides(g["contractParams"]),
                                **overrides(c["paramOverrides"]),
                            }
                            strings = t.get("contractDisplayInfo", {}).get(
                                "displayString", []
                            )
                            title = (
                                txt.get("Title")
                                or o.get("title")
                                or (strings[0] if strings else "")
                            )
                            giver = (
                                txt.get("Contractor")
                                or o.get("missionGiver")
                                or (strings[3] if len(strings) > 3 else "")
                            )
                            description = txt.get("Description") or o.get("description")
                            if description:
                                briefs.append(
                                    [uid, k, path, description, human(description)]
                                )
                            cs = c["contractResults"]
                            fixed = []
                            calc = []
                            money = []
                            more = []
                            for ri, r in enumerate(cs["contractResults"]):
                                rp = path + f".contractResults.contractResults[{ri}]"
                                a = r["_"]
                                res = r["missionResults"]
                                success = res[0] if res else None
                                rewards.append([k, path, uid, rp, a, res, simplify(r)])
                                if a == "BlueprintRewards" and r.get("blueprintPool"):
                                    source(
                                        k,
                                        rp + ".blueprintPool",
                                        r["blueprintPool"],
                                        "Résultat de contrat",
                                        uid,
                                        r["chance"],
                                        res,
                                        flags,
                                    )
                                if (
                                    a == "ContractResult_Item"
                                    or a == "ContractResult_VehicleRental"
                                ):
                                    itemid = r.get("entityClass") or r.get(
                                        "vehicleEntityClass"
                                    )
                                    goods.append(
                                        [
                                            k,
                                            uid,
                                            rp,
                                            flags,
                                            res,
                                            a,
                                            itemid,
                                            ids.get(itemid),
                                            label(itemid),
                                            r.get("amount"),
                                            r.get("durationMinutes"),
                                            r.get("awardOnlyToMissionOwner"),
                                            r.get("targetLocation"),
                                            r.get("sendToPlayerHomeLocation"),
                                        ]
                                    )
                                if not success:
                                    continue
                                if a == "ContractResult_LegacyReputation":
                                    fixed.append(
                                        ranking(
                                            r.get("contractResultReputationAmounts")
                                        )
                                    )
                                elif a == "ContractResult_CalculatedReputation":
                                    calc.append(
                                        sub(r, "factionReputation", "reputationScope")
                                    )
                                elif a == "ContractResult_Reward":
                                    money.append(r["contractReward"])
                                elif a == "ContractResult_CalculatedReward":
                                    money.append("calculé")
                                else:
                                    more.append(a)
                            cond = simplify(
                                {
                                    "scenariosDuGenerateur": d[
                                        "required_active_scenarios"
                                    ],
                                    "scenariosDuGroupe": g["required_active_scenarios"],
                                    "scenariosDuContrat": c[
                                        "required_active_scenarios"
                                    ],
                                    "disponibilite": av,
                                    "autres": c["additionalPrerequisites"],
                                    "generation": c["generationParams"],
                                    "entree": cs.get("contractBuyInAmount"),
                                }
                            )
                            contractlist.append(
                                [
                                    k,
                                    ids[k],
                                    path,
                                    uid,
                                    flags,
                                    c["debugName"],
                                    temp,
                                    old,
                                    g["_"],
                                    title,
                                    human(title),
                                    giver,
                                    human(giver),
                                    g.get("factionReputation"),
                                    g.get("reputationScope"),
                                    c.get("minStanding"),
                                    c.get("maxStanding"),
                                    av.get("onceOnly"),
                                    len(c["subContracts"]),
                                    money,
                                    fixed,
                                    calc,
                                    more,
                                    cond,
                                ]
                            )
                            for vi, u in enumerate(c["subContracts"]):
                                var.append(
                                    [
                                        k,
                                        uid,
                                        path + f".subContracts[{vi}]",
                                        u["id"],
                                        simplify(u),
                                    ]
                                )
            obj0 = simplify(d)
            yield dict(**record(k, obj0), libelles=names(obj0))


assert enum("EMissionResult") == [
    "Completed",
    "InProgress",
    "Failed",
    "Abandoned",
    "Withdrawn",
]
lines("sources-contrats.jsonl", catalog())
csvout(
    "contrats.csv",
    "Générateur|GUID générateur|Champ|ID contrat|Réserves|Nom interne|Modèle|Broker lié|Famille|Clé titre|Titre ou jeton|Clé donneur|Donneur ou jeton|Faction|Piste|Rang min|Rang max|onceOnly groupe|Sous-variantes|Monnaie succès|Réputation de base succès [faction,piste,réf,valeur]|Réputation calculée succès|Autres résultats succès|Conditions explicites",
    contractlist,
)
csvout(
    "variantes.csv",
    "Générateur|ID parent|Champ|ID variante|Surcharges et prérequis",
    var,
)
csvout(
    "broker.csv",
    "Broker|GUID|Chemin|notForRelease|onceOnly|showAsOffer|Clé titre|Titre ou jeton|Donneur ou jeton|Réf donneur|Type|reward|max|Devise|plusBonuses|Bonus UEC|Réputation de base succès|Conditions",
    mb,
)
csvout(
    "resultats.csv",
    "Générateur|Contrat|ID|Champ|Type|Masque EMissionResult|Détail",
    rewards,
)
csvout(
    "recompenses-objets.csv",
    "Générateur|Contrat|Champ|Réserves|Masque EMissionResult|Type|Objet|GUID|Nom|Quantité|Location en minutes|Propriétaire seulement|Destination|Domicile",
    goods,
)
csvout(
    "obtention-plans.csv",
    "Origine|Source|GUID|Champ|ID contrat|Réserves|Chance brute|Masque EMissionResult|Pool|GUID pool|Taille|Indice|Poids|Plan|GUID plan",
    acquisition,
)

csvout("briefs.csv", "ID|Generator|Field|Key|Text", briefs)
