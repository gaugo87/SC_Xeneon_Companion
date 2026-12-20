//! One allowlisted action per deliberate tap. The current frame and the server's
//! ListTriggerableActions reply are authoritative, including at release time.
use sc_telemetry_proto::v1::*;
use serde::Serialize;
use std::collections::HashSet;
pub type Available = HashSet<String>;
type S = &'static str;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Control {
    pub group: S,
    pub label: S,
    pub state: S,
    pub lit: bool,
    pub confirm_ms: u64,
    pub action: Option<S>,
}
#[derive(Default)]
struct Panel<'a> {
    available: Option<&'a Available>,
    items: Vec<Control>,
    group: S,
}
// Inspect the current hierarchy only. A QT target or the previous inventory
// location may be far away. Station IDs also work with translated names.
fn station_area(location: &ActorLocation) -> bool {
    location.armistice_zone
        || location.hierarchy.iter().any(|place| {
            let key = place.id.to_ascii_lowercase();
            let id = key.strip_prefix("starmapobject.").unwrap_or(&key);
            if id.starts_with("rr_")
                || id.starts_with("asteroidclusterbase_nyx_social_keeger_")
                || id.contains("spaceport")
                || id.contains("hangar")
                || matches!(
                    id,
                    "nyx_levski"
                        | "grimhex"
                        | "stanton1_lorville"
                        | "stanton2_orison"
                        | "stanton3_area18"
                        | "stanton4_newbabbage"
                )
            {
                return true;
            }
            let name = place.display_name.to_ascii_lowercase();
            name.split(|ch: char| !ch.is_alphanumeric())
                .any(|word| matches!(word, "station" | "hangar" | "spaceport" | "spatioport"))
        })
}

impl Panel<'_> {
    fn group(&mut self, group: S) {
        self.group = group;
    }
    fn add(&mut self, label: S, state: S, lit: bool, guard: bool, names: &[S]) {
        let action = names
            .iter()
            .copied()
            .find(|&n| !n.is_empty() && self.available.is_none_or(|a| a.contains(n)));
        if action.is_none() && !names.is_empty() && self.group != "Quick" {
            return;
        }
        self.items.push(Control {
            group: self.group,
            label,
            state,
            lit,
            confirm_ms: match (guard, label) {
                (false, _) => 0,
                (true, "Power" | "Engines") => 1000,
                (true, _) => 2000,
            },
            action,
        });
    }
    fn tap(&mut self, label: S, name: S) {
        self.add(label, "", false, false, &[name])
    }
    fn marked(&mut self, label: S, name: S, active: bool) {
        self.add(label, "", active, false, &[name])
    }
    fn toggle(&mut self, label: S, active: bool, ids: [S; 3]) {
        let [on, off, toggle] = ids;
        self.add(
            label,
            if active { "ON" } else { "OFF" },
            active,
            false,
            &[if active { off } else { on }, toggle],
        );
    }
    fn power(&mut self, label: S, active: Option<bool>, ids: [S; 3], sensitive: bool) {
        let Some(active) = active else {
            self.add(label, "—", false, false, &[]);
            return;
        };
        self.add(
            label,
            if active { "ON" } else { "OFF" },
            active,
            sensitive && active,
            &[ids[usize::from(active)], ids[2]],
        )
    }
    fn deploy(&mut self, label: S, value: Option<i32>, ids: [S; 3]) {
        let [on, off, toggle] = ids;
        match value {
            Some(1) => self.add(label, "RETRACTED", false, false, &[on, toggle]),
            Some(3) => self.add(label, "DEPLOYED", true, false, &[off, toggle]),
            Some(2) => self.add(label, "DEPLOYING", false, false, &[]),
            Some(4) => self.add(label, "RETRACTING", false, false, &[]),
            _ => {
                if self.group == "Quick" {
                    self.add(label, "—", false, false, &[])
                }
            }
        }
    }
    fn assist(&mut self, label: S, value: &Option<Availability>, inverse: bool, ids: [S; 3]) {
        // As in StarDeck's state_toggle, enabled is the pilot's selection.
        // Active can change as a temporary effect of the flight conditions.
        // A disabled selection still needs its button to turn it back on.
        let Some(a) = value else { return };
        let on = a.enabled != inverse;
        let [enable, disable, toggle] = ids;
        self.add(
            label,
            if on { "ON" } else { "OFF" },
            on,
            false,
            &[toggle, if on { disable } else { enable }],
        );
    }
    fn personal(&mut self) {
        self.group("Personal");
        for (label, id) in [
            ("Helmet", "toggleEquipHelmet"),
            ("Flashlight", "toggle_flashlight"),
            ("Wipe visor", "visor_wipe"),
            ("mobiGlas", "mobiglas"),
            ("Star map", "v_starmap"),
            ("Inventory", "pc_pit_inventory"),
        ] {
            self.tap(label, id)
        }
        self.group("Gestures");
        for (label, id) in [
            ("Agree", "emote_agree"),
            ("Angry", "emote_angry"),
            ("At ease", "emote_atease"),
            ("Attention", "emote_attention"),
            ("Blah blah", "emote_blah"),
            ("Bored", "emote_bored"),
            ("Bow", "emote_bow"),
            ("Burp", "emote_burp"),
            ("Cheer", "emote_cheer"),
            ("Chicken", "emote_chicken"),
            ("Clap", "emote_clap"),
            ("Come here", "emote_come"),
            ("Cry", "emote_cry"),
            ("Dance", "emote_dance"),
            ("Disagree", "emote_disagree"),
            ("Failure", "emote_failure"),
            ("Flex", "emote_flex"),
            ("Flirt", "emote_flirt"),
            ("Gasp", "emote_gasp"),
            ("Gloat", "emote_gloat"),
            ("Greet", "emote_greet"),
            ("Laugh", "emote_laugh"),
            ("Launch", "emote_launch"),
            ("Point", "emote_point"),
            ("Rude", "emote_rude"),
            ("Salute", "emote_salute"),
            ("Sit", "emote_sit"),
            ("Sleep", "emote_sleep"),
            ("Smell", "emote_smell"),
            ("Taunt", "emote_taunt"),
            ("Threaten", "emote_threaten"),
            ("Wait", "emote_wait"),
            ("Wave", "emote_wave"),
            ("Whistle", "emote_whistle"),
        ] {
            self.tap(label, id)
        }
        self.group("Tracking & comms");
        for (label, id) in [
            ("Head track", "headtrack_enabled"),
            ("Recenter", "headtrack_recenter_device"),
            ("VR center", "hmd_recenter"),
            ("Theater", "hmd_theater_mode_toggle"),
            ("VR", "hmd_toggle"),
            ("Channel", "foip_cyclechannel"),
            ("FOIP", "foip_viewownplayer"),
        ] {
            self.tap(label, id)
        }
    }
    fn weapons(&mut self, f: &TelemetryStreamResponse) {
        if let Some(w) = f.weapons.as_ref().and_then(|v| v.settings.as_ref()) {
            self.toggle(
                "Gimbal lock",
                w.gimbals_locked,
                [
                    "v_weapon_gimbals_state_set_locked",
                    "v_weapon_gimbals_state_set_unlocked",
                    "v_weapon_gimbals_state_toggle",
                ],
            );
            self.toggle(
                "Stagger",
                w.staggered_fire,
                [
                    "v_weapon_staggered_fire_on",
                    "v_weapon_staggered_fire_off",
                    "v_weapon_staggered_fire_toggle",
                ],
            );
            self.toggle(
                "Single PIP",
                w.use_single_pips,
                [
                    "v_weapon_pip_combination_type_set_single",
                    "v_weapon_pip_combination_type_set_combined_weapon_group",
                    "v_weapon_pip_combination_type_toggle",
                ],
            );
            self.toggle(
                "Lag PIP",
                w.use_lag_pips,
                [
                    "v_weapon_pip_set_lag",
                    "v_weapon_pip_set_lead",
                    "v_weapon_pip_toggle_lead_lag",
                ],
            );
            self.toggle(
                "PIP fade",
                w.use_fading_pips,
                [
                    "v_weapon_pip_fade_on",
                    "v_weapon_pip_fade_off",
                    "v_weapon_pip_fade_toggle",
                ],
            );
            self.toggle(
                "PIP lines",
                w.precision_lines,
                [
                    "v_weapon_pip_prec_line_on",
                    "v_weapon_pip_prec_line_off",
                    "v_weapon_pip_prec_line_toggle",
                ],
            );
            self.toggle(
                "UI scale",
                w.magnified_ui,
                [
                    "v_weapon_ui_scale_on",
                    "v_weapon_ui_scale_off",
                    "v_weapon_ui_scale_toggle",
                ],
            );
        }
    }
    fn work_shortcuts(&mut self, op: i32) {
        match op {
            7 => {
                self.tap("Laser type", "v_toggle_mining_laser_type");
                self.tap("Module", "v_mining_use_permanent_modifier");
                self.tap("Consum. 1", "v_mining_use_consumable1");
                self.tap("Consum. 2", "v_mining_use_consumable2");
                self.tap("Consum. 3", "v_mining_use_consumable3");
                self.add("Jettison", "", false, true, &["v_jettison_volatile_cargo"]);
            }
            11 => {
                self.tap("Left", "v_salvage_focus_left");
                self.tap("Right", "v_salvage_focus_right");
                self.tap("Fracture", "v_salvage_focus_fracture");
                self.tap("Disintegrate", "v_salvage_focus_disintegrate");
                self.tap("All heads", "v_salvage_focus_all_heads");
            }
            _ => {}
        }
    }

    fn salvage_tools(&mut self) {
        self.group("Salvage tools");
        for (id, label) in [
            ("v_salvage_cycle_modifiers_left", "Left mod"),
            ("v_salvage_cycle_modifiers_right", "Right mod"),
            ("v_salvage_cycle_modifiers_focused", "Focus mod"),
            ("v_salvage_cycle_modifiers_structural", "Hull mod"),
            ("v_salvage_toggle_gimbal_mode", "Gimbal"),
            ("v_salvage_reset_gimbal", "Recenter"),
            ("v_salvage_toggle_beam_spacing_axis", "Axis"),
            ("v_salvage_decrease_beam_spacing", "Space −"),
            ("v_salvage_increase_beam_spacing", "Space +"),
            ("tractor_beam_vehicle_decrease_distance", "Tractor −"),
            ("tractor_beam_vehicle_increase_distance", "Tractor +"),
        ] {
            self.tap(label, id)
        }
    }

    fn light_amp(&mut self, active: bool) {
        self.toggle(
            "Light amp",
            active,
            [
                "v_light_amplification_on",
                "v_light_amplification_off",
                "v_light_amplification_toggle",
            ],
        );
    }

    fn docking_request(&mut self) {
        self.add("Docking", "REQUEST", false, false, &["v_toggle_docking_request"]);
    }

    fn combat_power(&mut self, power: Option<&VehiclePowerState>) {
        self.power(
            "Weapons",
            power.map(|p| p.weapons),
            [
                "v_power_set_weapons_on",
                "v_power_set_weapons_off",
                "v_power_toggle_weapons",
            ],
            false,
        );
        self.power(
            "Shields",
            power.map(|p| p.shield_generators),
            [
                "v_power_set_shields_on",
                "v_power_set_shields_off",
                "v_power_toggle_shields",
            ],
            false,
        );
    }

    fn pilot(&mut self, f: &TelemetryStreamResponse, s: &VehicleState, op: i32, combat: bool) {
        let flight = s.flight.as_ref();
        let state = flight.and_then(|v| v.state.as_ref());
        let power = s.power.as_ref();
        let doors = s.doors.as_ref();
        let mode = s.master_mode.as_ref().map(|m| m.mode);
        self.group("Quick");
        // On seat entry generators can still report ON while the cockpit reports OFF.
        // Never send a toggle in that case, as it could switch a running ship off.
        if s.annunciators.as_ref().is_some_and(|a| a.pwr == 2)
            && power.is_none_or(|p| p.powerplants)
        {
            self.add("Power", "OFF", false, false, &["v_power_set_on"]);
        } else {
            self.power(
                "Power",
                power.map(|p| p.powerplants),
                ["v_power_set_on", "v_power_set_off", "v_power_toggle"],
                true,
            );
        }
        if op != 7 {
            self.power(
                "Engines",
                power.map(|p| p.engines),
                [
                    "v_power_set_thrusters_on",
                    "v_power_set_thrusters_off",
                    "v_power_toggle_thrusters",
                ],
                true,
            );
        }
        if matches!(op, 7 | 11) {
            self.work_shortcuts(op);
            if op == 11 {
                self.salvage_tools();
            }
        } else {
            if combat {
                self.combat_power(power);
            }
            self.deploy(
                "Gear",
                state.and_then(|v| v.gear),
                [
                    "v_deploy_landing_system",
                    "v_retract_landing_system",
                    "v_toggle_landing_system",
                ],
            );
            match doors.map(|d| d.open_state) {
                Some(1) => self.add(
                    "Doors",
                    "OPEN",
                    true,
                    false,
                    &["v_close_all_doors", "v_toggle_all_doors"],
                ),
                Some(2) => self.add(
                    "Doors",
                    "CLOSED",
                    false,
                    false,
                    &["v_open_all_doors", "v_toggle_all_doors"],
                ),
                _ => self.add("Doors", "TOGGLE", false, false, &["v_toggle_all_doors"]),
            }
            if op == 9 {
                self.docking_request();
            } else if combat {
                if let Some(settings) = flight.and_then(|v| v.settings.as_ref()) {
                    self.light_amp(settings.flight_light_amplification);
                } else {
                    self.add("Light amp", "—", false, false, &[]);
                }
            } else {
                self.add("ATC", "CALL", false, false, &["v_atc_request"]);
                self.add(
                    "Cargo ATC",
                    "REQUEST",
                    false,
                    false,
                    &["v_atc_loading_area_request"],
                );
                self.docking_request();
            }
        }
        self.group("Flight assists");
        if let Some(a) = flight.and_then(|v| v.settings.as_ref()) {
            self.assist(
                "Stability",
                &a.ifcs_stability,
                false,
                [
                    "v_ifcs_stability_on",
                    "v_ifcs_stability_off",
                    "v_ifcs_stability_toggle",
                ],
            );
            self.assist(
                "G-Safe",
                &a.ifcs_g_safe,
                false,
                [
                    "v_ifcs_gsafe_on",
                    "v_ifcs_gsafe_off",
                    "v_ifcs_toggle_gforce_safety",
                ],
            );
            self.assist("ESP", &a.ifcs_esp, false, ["", "", "v_ifcs_toggle_esp"]);
            self.assist(
                "Proximity",
                &a.ifcs_proximity_assist,
                false,
                [
                    "v_ifcs_proximity_assist_on",
                    "v_ifcs_proximity_assist_off",
                    "v_ifcs_proximity_assist_toggle",
                ],
            );
            self.assist(
                "Gravity",
                &a.ifcs_gravity_compensation,
                false,
                [
                    "v_ifcs_gravity_compensation_on",
                    "v_ifcs_gravity_compensation_off",
                    "v_ifcs_gravity_compensation_toggle",
                ],
            );
            self.assist(
                "Wind",
                &a.ifcs_wind_compensation,
                false,
                [
                    "v_ifcs_wind_compensation_on",
                    "v_ifcs_wind_compensation_off",
                    "v_ifcs_wind_compensation_toggle",
                ],
            );
            self.assist(
                "IFCS",
                &a.ifcs_core,
                false,
                ["v_ifcs_core_on", "v_ifcs_core_off", "v_ifcs_core_toggle"],
            );
            self.assist(
                "IFCS cmd",
                &a.ifcs_command_behaviour,
                false,
                [
                    "v_ifcs_command_on",
                    "v_ifcs_command_off",
                    "v_ifcs_command_toggle",
                ],
            );
            self.assist(
                "Decouple",
                &a.ifcs_coupled,
                true,
                [
                    "v_ifcs_vector_decoupling_on",
                    "v_ifcs_vector_decoupling_off",
                    "v_ifcs_vector_decoupling_toggle",
                ],
            );
            self.assist(
                "Throttle",
                &a.ifcs_cruise_mode,
                false,
                ["", "", "v_ifcs_throttle_swap_mode"],
            );
            self.tap("Reset G", "v_ifcs_reset_gmeter_max");
            self.assist(
                "Limiter",
                &a.ifcs_speed_limiter,
                false,
                [
                    "v_ifcs_speed_limiter_on",
                    "v_ifcs_speed_limiter_off",
                    "v_ifcs_speed_limiter_toggle",
                ],
            );
            if a.ifcs_speed_limiter.is_some() {
                self.tap("Limit −", "v_ifcs_speed_limiter_down");
                self.tap("Limit +", "v_ifcs_speed_limiter_up");
            }
            if matches!(mode, Some(1 | 2)) {
                self.toggle(
                    "Adv. HUD",
                    if mode == Some(1) {
                        a.advanced_hud_enabled_nav
                    } else {
                        a.advanced_hud_enabled_scm
                    },
                    [
                        "v_flight_advanced_hud_on",
                        "v_flight_advanced_hud_off",
                        "v_flight_advanced_hud_toggle",
                    ],
                );
            }
            if !combat || op == 9 {
                self.light_amp(a.flight_light_amplification);
            }
        }
        self.tap("Flight ready", "v_flightready");
        self.deploy(
            "VTOL",
            state.and_then(|v| v.vtol),
            ["v_vtol_on", "v_vtol_off", "v_vtol_toggle"],
        );
        self.group("Modes & scanning");
        match mode {
            Some(1) => self.add(
                "NAV → SCM",
                "",
                false,
                false,
                &["v_master_mode_set_scm", "v_master_mode_cycle"],
            ),
            Some(2) => self.add(
                "SCM → NAV",
                "",
                false,
                false,
                &["v_master_mode_set_nav", "v_master_mode_cycle"],
            ),
            _ => self.tap("Cycle mode", "v_master_mode_cycle"),
        }
        for (label, id, n) in [
            ("Flight", "v_set_flight_mode", 2),
            ("Guns", "v_set_guns_mode", 3),
            ("Quantum", "v_set_quantum_mode", 8),
            ("Scan", "v_set_scan_mode", 6),
        ] {
            self.marked(label, id, op == n)
        }
        self.add("Jump", "", false, true, &["v_toggle_qdrive_engagement"]);
        self.tap("Mode −", "v_operator_mode_cycle_back");
        self.tap("Mode +", "v_operator_mode_cycle_forward");
        self.tap("Ping", "v_invoke_ping");
        self.tap("Scan beam", "v_scanning_trigger_scan");
        self.tap("Focus −", "v_dec_scan_focus_level");
        self.tap("Focus +", "v_inc_scan_focus_level");
        self.group(if matches!(op, 7 | 11) {
            "Ship systems"
        } else {
            "Systems & weapons"
        });
        self.toggle(
            "Lights",
            s.lights_enabled,
            ["v_lights_on", "v_lights_off", "v_lights"],
        );
        // Keep one reachable ATC action even if the current location is vague
        // or the industrial shortcuts occupy the whole strip.
        if combat || matches!(op, 7 | 11) {
            self.tap("ATC", "v_atc_request");
        }
        if op != 11 {
            match doors.map(|d| d.lock_state) {
                Some(1 | 2) => self.toggle(
                    "Door lock",
                    doors.is_some_and(|d| d.lock_state == 2),
                    [
                        "v_lock_all_doors",
                        "v_unlock_all_doors",
                        "v_toggle_all_doorlocks",
                    ],
                ),
                _ => self.tap("Door lock", "v_toggle_all_doorlocks"),
            }
            self.tap("Port lock", "v_toggle_all_portlocks");
            self.tap("Map", "v_starmap");
            self.tap("mobiGlas", "mobiglas");
            self.tap("Hail target", "v_target_hail");
            if !combat {
                self.combat_power(power);
            }
        }
        if !matches!(op, 7 | 11) {
            self.weapons(f);
        }
        self.deploy(
            "Transform",
            state.and_then(|v| v.transformation),
            [
                "v_transform_deploy",
                "v_transform_retract",
                "v_transform_cycle",
            ],
        );
        self.marked("Mining", "v_set_mining_mode", op == 7);
        self.marked("Salvage", "v_set_salvage_mode", op == 11);
        self.marked("Refuel", "v_set_refuel_mode", op == 9);
        self.group("Emergency");
        self.add("Emergency exit", "", false, true, &["v_emergency_exit"]);
        self.add("Eject", "", false, true, &["v_eject"]);
        self.add("Self-destruct", "", false, true, &["v_self_destruct"]);
    }
}

pub fn role(f: &TelemetryStreamResponse) -> S {
    let Some(a) = f.actor.as_ref().and_then(|a| a.state.as_ref()) else {
        return "Standby";
    };
    match (a.locomotion, a.crew_role) {
        (1, _) => "On foot",
        (2, _) => "EVA",
        (3, 1) => "Pilot",
        (3, 2) => "Gunner",
        (3, 3) => "Crew",
        _ => "Standby",
    }
}

pub fn seat(f: &TelemetryStreamResponse) -> (S, &str, &str, i32) {
    let a = f.actor.as_ref().and_then(|v| v.state.as_ref());
    let ship = f.vehicle.as_ref().and_then(|v| v.state.as_ref());
    (
        role(f),
        ship.map_or("", |s| &s.class_name),
        a.map_or("", |s| &s.seat_name),
        a.and_then(|s| s.operator_mode).unwrap_or_default(),
    )
}

pub fn active(f: &TelemetryStreamResponse) -> bool {
    f.game
        .as_ref()
        .is_some_and(|g| g.state == 3 && !g.menu_open)
        && role(f) != "Standby"
}

pub fn controls(f: &TelemetryStreamResponse, available: &Available) -> Vec<Control> {
    build(f, Some(available))
}
pub(crate) fn pilot_mode(f: &TelemetryStreamResponse) -> S {
    match seat(f).3 {
        7 => "mining",
        9 => "refueling",
        11 => "salvage",
        _ if f
            .actor
            .as_ref()
            .and_then(|a| a.state.as_ref()?.location.as_ref())
            .is_some_and(|location| !station_area(location)) =>
        {
            "normal"
        }
        _ => "station",
    }
}

// Build the optional ship keys from the same frame and server allowlist as
// the default strip. Never synthesize industrial actions for another mode.
pub(crate) fn extra_ship_keys(
    f: &TelemetryStreamResponse,
    available: Option<&Available>,
) -> Vec<Control> {
    let mut p = Panel {
        available,
        ..Default::default()
    };
    if let Some(ship) = f.vehicle.as_ref().and_then(|s| s.state.as_ref()) {
        p.pilot(f, ship, 2, false);
    }
    p.items
}

pub(crate) fn shortcut_example(mode: &str) -> Vec<Control> {
    let mut f = fixture(false);
    let a = f.actor.as_mut().unwrap().state.as_mut().unwrap();
    a.operator_mode = Some(match mode {
        "mining" => 7,
        "refueling" => 9,
        "salvage" => 11,
        _ => 2,
    });
    a.location = Some(ActorLocation {
        armistice_zone: mode == "station",
        ..Default::default()
    });
    let state = f
        .vehicle
        .as_mut()
        .unwrap()
        .state
        .as_mut()
        .unwrap()
        .flight
        .as_mut()
        .unwrap()
        .state
        .as_mut()
        .unwrap();
    state.vtol = Some(1);
    state.transformation = Some(1);
    build(&f, None)
}

fn build(f: &TelemetryStreamResponse, available: Option<&Available>) -> Vec<Control> {
    let mut p = Panel {
        available,
        ..Default::default()
    };
    let (role, _, _, op) = seat(f);
    match role {
        "On foot" | "EVA" => p.personal(),
        "Pilot" => {
            if let Some(ship) = f
                .vehicle
                .as_ref()
                .and_then(|v| v.state.as_ref())
                .filter(|s| !s.class_name.is_empty() && s.r#type == 1)
            {
                p.pilot(f, ship, op, matches!(pilot_mode(f), "normal" | "refueling"));
            }
        }
        "Gunner" | "Crew" => {
            // Some manned turrets report Crew + Combat, even while the player
            // is operating the guns. The turret frame is an explicit seat signal.
            let turret = role == "Gunner" || f.turret.is_some() || op == 4;
            if matches!(op, 7 | 11) {
                p.group("Quick");
                p.work_shortcuts(op);
                if op == 11 {
                    p.salvage_tools();
                }
            } else if turret {
                p.group("Quick");
                p.weapons(f);
            }
            p.group("Seat controls");
            p.tap("mobiGlas", "mobiglas");
            p.tap("Star map", "v_starmap");
            p.tap("Hail target", "v_target_hail");
            if let Some(t) = &f.turret {
                p.light_amp(t.light_amplification);
            }
            if role == "Gunner" && matches!(op, 7 | 11) {
                p.weapons(f)
            }
        }
        _ => {}
    }
    p.items
}

// Synthetic states are only used by the local preview. The dispatch path
// always rebuilds its choices from a live frame and the server's allowlist.
pub fn fixture(walking: bool) -> TelemetryStreamResponse {
    let flag = |active| {
        Some(Availability {
            active,
            enabled: active,
        })
    };
    let settings = VehicleFlightSettings {
        ifcs_g_safe: flag(true),
        ifcs_coupled: flag(true),
        ifcs_core: flag(true),
        ifcs_esp: flag(true),
        ifcs_cruise_mode: flag(false),
        ifcs_proximity_assist: flag(false),
        ifcs_speed_limiter: flag(true),
        ifcs_stability: flag(true),
        ifcs_gravity_compensation: flag(true),
        ifcs_wind_compensation: flag(true),
        ifcs_command_behaviour: flag(true),
        ..Default::default()
    };
    let ship = VehicleState {
        class_name: "Preview".into(),
        r#type: 1,
        power: Some(VehiclePowerState {
            powerplants: true,
            engines: true,
            shield_generators: true,
            weapons: true,
            ..Default::default()
        }),
        master_mode: Some(VehicleMasterModeState {
            mode: 2,
            ..Default::default()
        }),
        doors: Some(VehicleDoorState {
            open_state: 2,
            lock_state: 2,
        }),
        flight: Some(VehicleFlight {
            settings: Some(settings),
            state: Some(VehicleFlightState {
                gear: Some(1),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    TelemetryStreamResponse {
        vehicle: (!walking).then_some(VehicleFrame { state: Some(ship) }),
        weapons: Some(WeaponsFrame {
            settings: Some(WeaponsSettings::default()),
            ..Default::default()
        }),
        actor: Some(ActorFrame {
            state: Some(ActorState {
                locomotion: if walking { 1 } else { 3 },
                crew_role: if walking { 0 } else { 1 },
                operator_mode: Some(2),
                ..Default::default()
            }),
            ..Default::default()
        }),
        game: Some(GameFrame {
            state: 3,
            ..Default::default()
        }),
        ..Default::default()
    }
}
#[tauri::command]
pub fn preview_controls(walking: bool) -> Vec<Control> {
    let f = fixture(walking);
    let items = build(&f, None);
    crate::shortcuts::apply(&f, None, items)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ids(names: &[&str]) -> Available {
        names.iter().map(|n| n.to_string()).collect()
    }
    #[test]
    fn turret_seat_has_seven_live_controls_without_granting_pilot_actions() {
        let mut f = fixture(false);
        let actor = f.actor.as_mut().unwrap().state.as_mut().unwrap();
        actor.crew_role = 3;
        actor.operator_mode = Some(3);
        assert_eq!(build(&f, None).len(), 3);
        f.turret = Some(TurretFrame::default());
        f.weapons
            .as_mut()
            .unwrap()
            .settings
            .as_mut()
            .unwrap()
            .precision_lines = true;
        let keys = build(&f, None);
        assert_eq!(keys.iter().take_while(|c| c.group == "Quick").count(), 7);
        assert_eq!(keys[5].state, "ON");
        assert_eq!(keys[5].action, Some("v_weapon_pip_prec_line_off"));
        assert!(keys
            .iter()
            .all(|c| c.group == "Quick" || c.group == "Seat controls"));
        let allowed = ids(&[
            "v_weapon_staggered_fire_on",
            "v_light_amplification_on",
            "v_eject",
        ]);
        let actions: Vec<_> = controls(&f, &allowed)
            .iter()
            .filter_map(|c| c.action)
            .collect();
        assert_eq!(
            actions,
            ["v_weapon_staggered_fire_on", "v_light_amplification_on"]
        );
        f.turret = None;
        assert!(controls(&f, &allowed).is_empty());
        f.actor
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .operator_mode = Some(4);
        assert_eq!(build(&f, None)[0].group, "Quick");
        f.weapons = None;
        assert_eq!(build(&f, None).len(), 3);
    }
    #[test]
    fn only_declared_intents() {
        let mut f = fixture(false);
        let list = ids(&[
            "v_lights",
            "v_lights_on",
            "v_lights_off",
            "v_deploy_landing_system",
            "unknown_action",
        ]);
        let items = controls(&f, &list);
        let commands: Vec<_> = items.iter().filter_map(|c| c.action).collect();
        assert_eq!(commands, ["v_deploy_landing_system", "v_lights_on"]);
        let ship = f.vehicle.as_mut().unwrap().state.as_mut().unwrap();
        ship.lights_enabled = true;
        ship.flight.as_mut().unwrap().state.as_mut().unwrap().gear = Some(2);
        let result = controls(&f, &list);
        assert!(result.iter().any(|c| c.action == Some("v_lights_off")));
        assert!(result
            .iter()
            .any(|c| c.label == "Gear" && c.action.is_none()));
        assert!(controls(&f, &Available::new())
            .iter()
            .all(|c| c.action.is_none()))
    }
    #[test]
    fn gate_by_seat_and_mode() {
        let mut f = fixture(false);
        for (movement, role) in [(1, 1), (2, 0), (3, 2), (3, 3), (3, 0)] {
            let a = f.actor.as_mut().unwrap().state.as_mut().unwrap();
            a.locomotion = movement;
            a.crew_role = role;
            assert!(
                controls(&f, &ids(&["v_lights", "v_eject", "v_atc_request"]))
                    .iter()
                    .all(|c| c.action.is_none())
            )
        }
        let mut f = fixture(false);
        f.game.as_mut().unwrap().menu_open = true;
        assert!(!active(&f));
        let mut f = fixture(false);
        f.vehicle.as_mut().unwrap().state.as_mut().unwrap().r#type = 2;
        assert!(build(&f, None).is_empty());
        assert_eq!(
            preview_controls(true)
                .iter()
                .filter(|c| c.group == "Personal")
                .count(),
            6
        );
        assert_eq!(
            preview_controls(true)
                .iter()
                .filter(|c| c.group == "Gestures")
                .count(),
            34
        );
    }
    #[test]
    fn work_modes_are_contextual() {
        let mut f = fixture(false);
        for op in [2, 7, 11] {
            f.actor
                .as_mut()
                .unwrap()
                .state
                .as_mut()
                .unwrap()
                .operator_mode = Some(op);
            let controls = build(&f, None);
            assert_eq!(
                controls
                    .iter()
                    .any(|c| c.action == Some("v_jettison_volatile_cargo") && c.confirm_ms > 0),
                op == 7
            );
            assert_eq!(
                controls
                    .iter()
                    .any(|c| c.action == Some("v_salvage_focus_left")),
                op == 11
            );
            assert_eq!(controls.iter().filter(|c| c.group == "Quick").count(), 7);
            assert!(controls
                .iter()
                .all(|c| controls.iter().filter(|d| d.label == c.label).count() == 1))
        }
    }
    #[test]
    fn industrial_shortcuts_follow_mode_without_moving_power() {
        let mut f = fixture(false);
        for (op, row) in [
            (
                2,
                [
                    "Power",
                    "Engines",
                    "Gear",
                    "Doors",
                    "ATC",
                    "Cargo ATC",
                    "Docking",
                ],
            ),
            (
                7,
                [
                    "Power",
                    "Laser type",
                    "Module",
                    "Consum. 1",
                    "Consum. 2",
                    "Consum. 3",
                    "Jettison",
                ],
            ),
            (
                11,
                [
                    "Power",
                    "Engines",
                    "Left",
                    "Right",
                    "Fracture",
                    "Disintegrate",
                    "All heads",
                ],
            ),
        ] {
            f.actor
                .as_mut()
                .unwrap()
                .state
                .as_mut()
                .unwrap()
                .operator_mode = Some(op);
            let all = build(&f, None);
            assert_eq!(
                all.iter()
                    .take_while(|c| c.group == "Quick")
                    .map(|c| c.label)
                    .collect::<Vec<_>>(),
                row
            );
            assert_eq!(
                all.iter().filter(|c| c.group == "Salvage tools").count(),
                if op == 11 { 11 } else { 0 }
            );
            let limited = controls(
                &f,
                &ids(&[
                    "v_salvage_focus_fracture",
                    "tractor_beam_vehicle_increase_distance",
                ]),
            );
            assert_eq!(
                limited.iter().filter(|c| c.action.is_some()).count(),
                if op == 11 { 2 } else { 0 }
            );
            assert!(limited.iter().take(7).all(|c| c.group == "Quick"));
        }
        for role in [2, 3] {
            f.actor.as_mut().unwrap().state.as_mut().unwrap().crew_role = role;
            let controls = build(&f, None);
            assert!(controls.iter().any(|c| c.label == "All heads"));
            assert!(!controls
                .iter()
                .any(|c| matches!(c.label, "Power" | "Engines" | "Gear")));
        }
    }
    #[test]
    fn armistice_switch_keeps_seven_keys_and_respects_work_modes() {
        let mut f = fixture(false);
        for (in_zone, op, expected) in [
            (true, 2, ["ATC", "Cargo ATC", "Docking"]),
            (false, 2, ["Gear", "Doors", "Light amp"]),
            (false, 7, ["Consum. 2", "Consum. 3", "Jettison"]),
            (true, 11, ["Fracture", "Disintegrate", "All heads"]),
        ] {
            let a = f.actor.as_mut().unwrap().state.as_mut().unwrap();
            a.location = Some(ActorLocation {
                armistice_zone: in_zone,
                ..Default::default()
            });
            a.operator_mode = Some(op);
            let all = build(&f, None);
            let keys = all
                .iter()
                .take_while(|c| c.group == "Quick")
                .map(|c| c.label)
                .collect::<Vec<_>>();
            assert_eq!(keys.len(), 7);
            assert_eq!(keys[4..], expected);
            if !in_zone && op == 2 {
                assert_eq!(
                    keys,
                    [
                        "Power",
                        "Engines",
                        "Weapons",
                        "Shields",
                        "Gear",
                        "Doors",
                        "Light amp"
                    ]
                );
            }
            assert!(all
                .iter()
                .all(|c| all.iter().filter(|d| d.label == c.label).count() == 1));
        }
        let a = f.actor.as_mut().unwrap().state.as_mut().unwrap();
        a.location.as_mut().unwrap().armistice_zone = false;
        a.operator_mode = Some(2);
        let allowed = ids(&[
            "v_light_amplification_on",
            "v_light_amplification_off",
            "v_power_set_weapons_off",
            "v_power_set_shields_off",
        ]);
        let items = controls(&f, &allowed);
        assert_eq!(items[2].action, Some("v_power_set_weapons_off"));
        assert_eq!(items[3].action, Some("v_power_set_shields_off"));
        assert_eq!(items[6].action, Some("v_light_amplification_on"));
        let flight = f
            .vehicle
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .flight
            .as_mut()
            .unwrap();
        flight.settings.as_mut().unwrap().flight_light_amplification = true;
        let items = controls(&f, &allowed);
        assert_eq!(
            (items[6].action, items[6].lit),
            (Some("v_light_amplification_off"), true)
        );
        f.vehicle.as_mut().unwrap().state.as_mut().unwrap().flight = None;
        let items = controls(&f, &allowed);
        assert_eq!((items[6].state, items[6].action), ("—", None));
    }
    #[test]
    fn station_access_uses_current_location_even_when_airborne_outside_armistice() {
        let mut f = fixture(false);
        let allowed = ids(&[
            "v_atc_request",
            "v_atc_loading_area_request",
            "v_toggle_docking_request",
        ]);
        for (id, name, op, central) in [
            (
                "AsteroidClusterBase_Nyx_Social_Keeger_003",
                "Translated",
                3,
                true,
            ),
            ("StarMapObject.RR_HUR_LEO", "Everus Harbor", 2, true),
            ("RR_P2_L4", "Checkmate", 2, true),
            ("Nyx_Levski", "Levski", 3, true),
            ("", "People's Service Station Theta", 3, true),
            ("NyxStar", "Nyx", 3, false),
            ("Stanton3", "ArcCorp", 3, false),
            ("NyxStar", "Stationary rock", 3, false),
            ("RR_HUR_LEO", "Everus Harbor", 7, false),
            ("RR_HUR_LEO", "Everus Harbor", 11, false),
        ] {
            let actor = f.actor.as_mut().unwrap().state.as_mut().unwrap();
            actor.operator_mode = Some(op);
            actor.location = Some(ActorLocation {
                armistice_zone: false,
                hierarchy: vec![
                    LocationName {
                        id: id.into(),
                        display_name: name.into(),
                    },
                    LocationName {
                        id: "Interior".into(),
                        display_name: "".into(),
                    },
                ],
                ..Default::default()
            });
            let items = controls(&f, &allowed);
            let atc = items
                .iter()
                .filter(|c| c.action == Some("v_atc_request"))
                .collect::<Vec<_>>();
            assert_eq!(atc.len(), 1);
            assert_eq!(atc[0].group == "Quick", central, "{id}");
            if central {
                assert_eq!(
                    [items[4].label, items[5].label, items[6].label],
                    ["ATC", "Cargo ATC", "Docking"]
                );
            }
        }
    }
    #[test]
    fn cockpit_off_takes_precedence_over_generator_on() {
        let mut f = fixture(false);
        f.vehicle
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .annunciators = Some(VehicleAnnunciator {
            pwr: 2,
            ..Default::default()
        });
        let options = controls(
            &f,
            &ids(&["v_power_toggle", "v_power_set_off", "v_power_set_on"]),
        );
        let p = &options[0];
        assert_eq!(
            (p.label, p.state, p.lit, p.confirm_ms, p.action),
            ("Power", "OFF", false, 0, Some("v_power_set_on"))
        );
        assert!(controls(&f, &ids(&["v_power_toggle"]))[0].action.is_none());
        let ship = f.vehicle.as_mut().unwrap().state.as_mut().unwrap();
        ship.annunciators = None;
        ship.power = None;
        let p = &build(&f, None)[0];
        assert_eq!((p.state, p.action), ("—", None));
    }
    #[test]
    fn disabled_assists_can_be_reenabled_and_active_is_independent() {
        let ids = ids(&[
            "v_ifcs_toggle_esp",
            "v_ifcs_toggle_gforce_safety",
            "v_ifcs_gsafe_on",
            "v_ifcs_gsafe_off",
            "v_ifcs_vector_decoupling_toggle",
            "v_ifcs_gravity_compensation_toggle",
            "v_ifcs_speed_limiter_toggle",
            "v_ifcs_throttle_swap_mode",
        ]);
        for enabled in [false, true] {
            for active in [false, true] {
                let mut f = fixture(false);
                let a = f
                    .vehicle
                    .as_mut()
                    .unwrap()
                    .state
                    .as_mut()
                    .unwrap()
                    .flight
                    .as_mut()
                    .unwrap()
                    .settings
                    .as_mut()
                    .unwrap();
                let flag = Some(Availability { enabled, active });
                a.ifcs_esp = flag;
                a.ifcs_g_safe = flag;
                a.ifcs_coupled = flag;
                a.ifcs_speed_limiter = flag;
                a.ifcs_gravity_compensation = flag;
                a.ifcs_cruise_mode = flag;
                let choices = controls(&f, &ids);
                for (key, name) in [
                    ("ESP", "v_ifcs_toggle_esp"),
                    ("G-Safe", "v_ifcs_toggle_gforce_safety"),
                    ("Limiter", "v_ifcs_speed_limiter_toggle"),
                    ("Gravity", "v_ifcs_gravity_compensation_toggle"),
                    ("Throttle", "v_ifcs_throttle_swap_mode"),
                    ("Decouple", "v_ifcs_vector_decoupling_toggle"),
                ] {
                    let c = choices.iter().find(|c| c.label == key).unwrap();
                    assert_eq!(c.action, Some(name));
                    assert_eq!(c.lit, enabled != (key == "Decouple"))
                }
            }
        }
        let mut f = fixture(false);
        let a = f
            .vehicle
            .as_mut()
            .unwrap()
            .state
            .as_mut()
            .unwrap()
            .flight
            .as_mut()
            .unwrap()
            .settings
            .as_mut()
            .unwrap();
        a.ifcs_g_safe = None;
        assert!(controls(&f, &ids).iter().all(|c| c.label != "G-Safe"));
        assert!(controls(&f, &Available::new())
            .iter()
            .all(|c| c.action.is_none()));
    }
    #[test]
    fn missing_equipment_and_shutdown() {
        let mut f = fixture(false);
        let s = f.vehicle.as_mut().unwrap().state.as_mut().unwrap();
        let a = s.flight.as_mut().unwrap().settings.as_mut().unwrap();
        a.ifcs_g_safe.as_mut().unwrap().enabled = false;
        let items = build(&f, None);
        assert!(!items.iter().any(|c| c.label == "VTOL"));
        assert!(items.iter().any(|c| c.label == "G-Safe"
            && c.action == Some("v_ifcs_toggle_gforce_safety")
            && !c.lit));
        for name in [
            "Eject",
            "Emergency exit",
            "Self-destruct",
            "Power",
            "Engines",
            "Jump",
        ] {
            assert!(items.iter().any(|c| c.label == name && c.confirm_ms > 0));
        }
    }
}
