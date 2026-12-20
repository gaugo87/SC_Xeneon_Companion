//! Project the official SDK frame onto the fields required by this panel.
//! Player identifiers, handles and debug data stay out of the webview.
use sc_telemetry_proto::v1::{Gauge, TelemetryStreamResponse};
use serde_json::{json, Value};
fn gun_class(name: &str) -> Option<&str> {
    let key = match name.rsplit_once('_') {
        Some((base, suffix)) if suffix.len() >= 6 && suffix.bytes().all(|c| c.is_ascii_digit()) => base,
        _ => name,
    };
    (!key.is_empty() && key.len() <= 150 && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')).then_some(key)
}
fn gauge(g: &Option<Gauge>) -> Option<Value> {
    g.as_ref().map(|g| json!({"current":g.current,"max":g.max}))
}
// A rover can report only the occupant. Keep the seat class for a catalogue
// lookup, never its per-instance number or a synthetic vehicle state.
fn seat_class(locomotion: i32, seat: &str) -> Option<&str> {
    if locomotion != 3 || seat.len() > 200 {
        return None;
    }
    let class = match seat.rsplit_once('_') {
        Some((base, id)) if !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()) => base,
        _ => seat,
    };
    let lower = class.to_ascii_lowercase();
    (class
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && (lower.contains("_seat_") || lower.contains("_seatdashboard_")))
    .then_some(class)
}

pub fn display(f: &TelemetryStreamResponse) -> Value {
    let ship=f.vehicle.as_ref().and_then(|v|v.state.as_ref()).map(|s|{
        let instruments=s.flight.as_ref().and_then(|v|v.instruments.as_ref()).map(|i|json!({
            "speed":i.speed,"hydrogen_fuel":i.hydrogen_fuel,"quantum_fuel":i.quantum_fuel,
            "g_meter":gauge(&i.g_meter),"boost":i.boost.as_ref().map(|b|json!({"reserves":b.reserves})),
            "radar_altitude":i.radar_altitude,"vertical_speed_indicator":i.vertical_speed_indicator,
            "heading":i.heading
        }));
        json!({"state":{
            "quantum":s.quantum_travel.as_ref().map(|q|json!({
                "state":q.state,"target":q.destination.as_ref().map(|d|&d.display_name),
                "eta":q.eta_seconds,"remaining":q.remaining_distance_m
            })),
            "signals":s.annunciators.as_ref().map(|v|json!({
                "missile":v.misl,"radar":v.radr,"power":v.pwr,"weapons":v.wpn,
                "thrusters":v.thr,"shields":v.shld,"cooling":v.cool,"drive":v.qdrv
            })),
            "class_name":s.class_name,"manufacturer":s.manufacturer,"lights_enabled":s.lights_enabled,
            "health":s.health,"shields":s.shields.as_ref().map(|a|json!({"level":a.level,"faces":a.faces})),
            "master_mode":s.master_mode.as_ref().map(|a|json!({"mode":a.mode})),
            "power":s.power.as_ref().map(|p|json!({"life_support":p.life_support})),
            "flight":{"instruments":instruments}
        }})
    });
    let actor=f.actor.as_ref().map(|a|{
        let vitals=a.vitals.as_ref().map(|v|json!({
            "health":gauge(&v.health),"oxygen":gauge(&v.oxygen),"hunger":gauge(&v.hunger),
            "thirst":gauge(&v.thirst),"body_temperature":gauge(&v.body_temperature),
            "heart_rate":v.heart_rate,"pressure":v.pressure,"gravity":v.gravity
        }));
        let state=a.state.as_ref().map(|s|json!({
            "seat_class":seat_class(s.locomotion, &s.seat_name),
            "locomotion":s.locomotion,"crew_role":s.crew_role,"operator_mode":s.operator_mode,"uec_balance":s.uec_balance,"crime":s.crime_stat,
            "location":s.location.as_ref().map(|l|json!({
                "armistice_zone":l.armistice_zone,"jurisdiction":l.jurisdiction.as_ref().map(|j|&j.display_name),
                "hierarchy":l.hierarchy.iter().map(|p|json!({"id":p.id,"display_name":p.display_name})).collect::<Vec<_>>()
            }))
        }));
        json!({"state":state,"vitals":vitals,"environment":a.environment.as_ref().map(|e|json!({
            "external_temperature":e.external_temperature,"breathable_atmosphere":e.breathable_atmosphere,
            "ambient_radiation_rate":e.ambient_radiation_rate
        }))})
    });
    let weapons=f.weapons.as_ref().map(|w|json!({
        "guns":w.weapons.iter().map(|g|json!({
            "key":gun_class(&g.name),"powered":g.is_powered,
            "ready":g.ready_to_fire,"selected":g.contained_in_preset
        })).collect::<Vec<_>>(),
        "countermeasures":w.countermeasures.iter().map(|c|json!({"kind":c.r#type,"amount":c.amount})).collect::<Vec<_>>()
    }));
    json!({"actor":actor,"vehicle":ship,"weapons":weapons,
        "game":f.game.as_ref().map(|g|json!({"state":g.state,"menu_open":g.menu_open}))})
}

#[cfg(test)]
mod tests {
    #[test]
    fn ambient_radiation_is_independent_of_air_and_missing_environment() {
        let mut frame = crate::controls::fixture(true);
        frame.actor.as_mut().unwrap().environment = None;
        assert!(super::display(&frame)["actor"]["environment"].is_null());
        for (rate, air) in [(0.0, false), (0.75, true)] {
            frame.actor.as_mut().unwrap().environment = Some(sc_telemetry_proto::v1::ActorEnvironment {
                ambient_radiation_rate: rate,
                breathable_atmosphere: air,
                ..Default::default()
            });
            let view = super::display(&frame);
            let env = &view["actor"]["environment"];
            assert_eq!(env["ambient_radiation_rate"], rate as f64);
            assert_eq!(env["breathable_atmosphere"], air);
        }
    }

    #[test]
    fn gun_class_keeps_the_size_without_the_instance() {
        assert_eq!(super::gun_class("KLWE_LaserRepeater_S5_1008735770743"), Some("KLWE_LaserRepeater_S5"));
        assert_eq!(super::gun_class("Weapon_3"), Some("Weapon_3"));
        assert_eq!(super::gun_class("not a class"), None);
    }
    #[test]
    fn ground_seat_omits_instance_and_never_invents_telemetry() {
        let mut frame = crate::controls::fixture(false);
        frame.vehicle = None;
        let actor = frame.actor.as_mut().unwrap().state.as_mut().unwrap();
        actor.locomotion = 3;
        actor.seat_name = "RSI_Ursa_Rover_SCItem_Seat_Pilot_12345678901".into();
        let view = super::display(&frame);
        assert!(view["vehicle"].is_null());
        assert_eq!(
            view["actor"]["state"]["seat_class"],
            "RSI_Ursa_Rover_SCItem_Seat_Pilot"
        );
        assert!(!view.to_string().contains("12345678901"));
        assert_eq!(
            super::seat_class(3, "TMBL_Cyclone_SCItem_Seat_Driver_AA_234"),
            Some("TMBL_Cyclone_SCItem_Seat_Driver_AA")
        );
        assert_eq!(
            super::seat_class(3, "GRIN_MXC_SCItem_SeatDashboard_Pilot"),
            Some("GRIN_MXC_SCItem_SeatDashboard_Pilot")
        );
        assert_eq!(super::seat_class(1, "GRIN_ROC_Seat_Driver_1"), None);
        assert_eq!(
            super::seat_class(3, "RSI_Ursa_Rover_SCItem_SeatAccess_1"),
            None
        );
        assert_eq!(super::seat_class(3, "invalid/seat_Seat_Driver_1"), None);
    }
    #[test]
    fn alerts_and_quantum_preserve_optionals() {
        let mut frame = crate::controls::fixture(false);
        let state = frame.vehicle.as_mut().unwrap().state.as_mut().unwrap();
        state.quantum_travel = Some(sc_telemetry_proto::v1::VehicleQuantumTravel {
            state: 4,
            eta_seconds: Some(73.5),
            ..Default::default()
        });
        state.annunciators = Some(sc_telemetry_proto::v1::VehicleAnnunciator {
            radr: 3,
            misl: 5,
            cool: 4,
            ..Default::default()
        });
        let view = super::display(&frame);
        let ship = &view["vehicle"]["state"];
        assert_eq!(ship["quantum"]["eta"], 73.5);
        assert!(ship["quantum"]["remaining"].is_null());
        assert_eq!(ship["signals"]["missile"], 5);
        assert_eq!(ship["signals"]["cooling"], 4);
        assert_eq!(ship["signals"]["radar"], 3);
    }
    #[test]
    fn shield_faces_keep_sdk_order() {
        let mut frame = crate::controls::fixture(false);
        let state = frame.vehicle.as_mut().unwrap().state.as_mut().unwrap();
        state.shields = Some(sc_telemetry_proto::v1::VehicleShields {
            level: 0.625,
            faces: vec![0.25, 1.0, 0.5, 0.75],
        });
        let view = super::display(&frame);
        assert_eq!(
            view["vehicle"]["state"]["shields"],
            serde_json::json!({"level":0.625,"faces":[0.25,1.0,0.5,0.75]})
        );
    }
}
