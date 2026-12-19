CREATE UNIQUE INDEX record_id ON records(record);
CREATE INDEX record_guid ON records(guid);
CREATE UNIQUE INDEX ship_id ON ships(class_name COLLATE NOCASE);
CREATE INDEX item_key ON items(record);
CREATE INDEX item_name ON items(name COLLATE NOCASE);
CREATE INDEX loadout_ship ON loadouts(parent,port);
CREATE INDEX item_port ON ports(parent);
CREATE INDEX recipe_key ON recipes(blueprint,tier);
CREATE INDEX recipe_name ON recipes(name COLLATE NOCASE);
CREATE INDEX recipe_input ON ingredients(blueprint,tier);
CREATE INDEX blueprint_search ON blueprint_rewards(blueprint);
CREATE INDEX contract_rewards ON blueprint_rewards(contract_id);
CREATE INDEX contract_id ON contracts(id);
CREATE INDEX variant_lookup ON variants(id);
CREATE INDEX missions_name ON contracts(title COLLATE NOCASE);
CREATE INDEX contract_effects ON contract_results(contract_id);
CREATE INDEX rank_key ON ranks(scope,position);
CREATE INDEX star_name ON locations(name COLLATE NOCASE);
CREATE INDEX star_key ON locations(record);
CREATE INDEX provider_refs ON mining_locations(location,provider);
CREATE INDEX harvest_resource ON mining(name COLLATE NOCASE);
CREATE INDEX harvest_signature ON mining(rs,mode);
CREATE INDEX harvest_site ON mining(provider,mode);
CREATE INDEX shop_item ON shop_stock(record);

-- Only unpack base rewards that are explicitly present under the success mask.
CREATE VIEW reputation_gains AS
 SELECT c.id,c.title,c.min_rank,c.flags,
 json_extract(j.value,'$[0]') AS faction,json_extract(j.value,'$[1]') AS scope,
 json_extract(j.value,'$[2]') AS reward_record,json_extract(j.value,'$[3]') AS amount
 FROM contracts c JOIN json_each(c.reputation) j WHERE j.type='array';
CREATE VIEW reputation_steps AS
 SELECT g.id,g.faction,g.amount,r.position,r.name,r.threshold,
 CAST((max(0,r.threshold)+g.amount-1)/g.amount AS INTEGER) AS successes_from_zero
 FROM reputation_gains g JOIN ranks r ON r.scope=g.scope WHERE g.amount>0;

-- Preserve pool weights and chance separately. Inactive records are still in the raw tables.
CREATE VIEW mission_blueprints AS
 SELECT c.id,c.title,c.giver,c.faction,c.min_rank,c.once_only,
 b.blueprint,b.blueprint_guid,b.pool,b.pool_size,b.chance,b.weight,b.source_field
 FROM blueprint_rewards b JOIN contracts c ON c.id=b.contract_id AND c.generator=b.source
 WHERE json_extract(b.outcomes,'$[0]')=1 AND c.flags='[]' AND coalesce(b.chance,1)>0 AND b.weight>0;

-- A cluster signature is a calculated candidate, distinct from a live scan.
CREATE VIEW signatures AS
 WITH multipliers AS (
 SELECT DISTINCT cluster,1 AS rocks FROM mining
 UNION SELECT cluster,rocks FROM cluster_sizes WHERE rocks>1)
 SELECT m.provider,m.mode,m.rock,m.name,m.resource,m.rs AS base_rs,
 s.rocks,round(m.rs*s.rocks,4) AS signature,m.cluster,m.probability,m.source_field
 FROM mining m JOIN multipliers s ON s.cluster IS m.cluster
 WHERE m.probability>0 AND m.max_percent>0 AND m.rs>0;
CREATE VIEW minerals_by_location AS
 SELECT l.name AS place,l.guid AS place_guid,r.relation,s.*
 FROM mining_locations r JOIN locations l ON l.record=r.location
 JOIN signatures s ON s.provider=r.provider WHERE l.name IS NOT NULL;
CREATE VIEW default_blueprints AS
 SELECT DISTINCT j.value AS blueprint FROM raw_records r,
 json_each(r.body,'$.data.defaultBlueprintSelection.blueprintRecords') j
 WHERE r.domain='resources_pools_defaults' AND r.record LIKE 'CraftingGlobalParams.%';


CREATE INDEX mission_brief_id ON mission_briefs(contract_id);
CREATE INDEX vehicle_profile_id ON vehicle_profiles(record);
CREATE INDEX ammo_item ON ammo_containers(record);
-- Factory loadout only. Live stock and pilot preferences are separate concerns.
CREATE VIEW factory_ammo AS
 SELECT s.class_name, l.port, l.source_field, l.item, a.ammo,
        a.initial_count, a.max_count, a.warning
 FROM ships s JOIN loadouts l ON s.record=l.parent
 JOIN ammo_containers a ON l.item=a.record;
