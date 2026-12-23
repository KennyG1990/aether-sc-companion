//! Transition Authority: 22-Action Registry, Destructive + Model-Switch Safety Confirmation Gate & Receipts.

use crate::config::AetherConfig;
use crate::rag::store::MemoryStore;
use crate::telemetry::grpc_stream::{trigger_game_action_over_h2c, LiveGrpcTelemetryState};
use crate::telemetry::keybinds::ActionMapsProfile;
use crate::telemetry::simulator::TelemetrySimulator;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn is_registered_action(action_id: &str) -> bool {
    matches!(
        action_id,
        "toggle_landing_gear"
            | "set_master_mode_scm"
            | "set_master_mode_nav"
            | "toggle_lights"
            | "toggle_vtol"
            | "toggle_doors"
            | "request_landing"
            | "spool_quantum"
            | "toggle_cruise_control"
            | "power_focus_shields"
            | "power_focus_weapons"
            | "power_focus_thrusters"
            | "power_reset_focus"
            | "power_master_toggle"
            | "power_master_on"
            | "power_master_off"
            | "power_weapons_toggle"
            | "power_weapons_on"
            | "power_weapons_off"
            | "power_thrusters_toggle"
            | "power_thrusters_on"
            | "power_thrusters_off"
            | "power_shields_toggle"
            | "power_shields_on"
            | "power_shields_off"
            | "power_weapons_inc"
            | "power_weapons_dec"
            | "power_thrusters_inc"
            | "power_thrusters_dec"
            | "power_shields_inc"
            | "power_shields_dec"
            | "power_throttle_up"
            | "power_throttle_down"
            | "power_throttle_max"
            | "power_throttle_min"
            | "shield_raise_front"
            | "shield_raise_back"
            | "shield_raise_left"
            | "shield_raise_right"
            | "launch_decoy"
            | "launch_noise"
            | "equalize_shields"
            | "target_nearest_hostile"
            | "cycle_gimbal_mode"
            | "toggle_mining_mode"
            | "radar_ping"
            | "eject"
            | "self_destruct"
    )
}

pub fn is_destructive_action(action_id: &str) -> bool {
    matches!(action_id, "eject" | "self_destruct")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PendingConfirmation {
    pub token: String,
    pub kind: String,
    pub action_id: String,
    pub display_label: String,
    pub detail_badge: String,
    pub parameters: Value,
    pub created_at: f64,
}

pub struct ActionExecutor {
    store: Arc<MemoryStore>,
    pending: Mutex<HashMap<String, PendingConfirmation>>,
}

impl ActionExecutor {
    pub fn new(store: Arc<MemoryStore>) -> Self {
        Self {
            store,
            pending: Mutex::new(HashMap::new()),
        }
    }

    pub fn list_pending(&self) -> Vec<PendingConfirmation> {
        let now = now_epoch();
        let mut guard = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|_, v| now - v.created_at <= 120.0);
        let mut items: Vec<PendingConfirmation> = guard.values().cloned().collect();
        items.sort_by(|a, b| a.created_at.partial_cmp(&b.created_at).unwrap_or(std::cmp::Ordering::Equal));
        items
    }

    pub fn get_latest_pending(&self) -> Option<PendingConfirmation> {
        self.list_pending().into_iter().last()
    }

    pub fn queue_model_switch_confirmation(
        &self,
        provider: &str,
        model_id: &str,
        model_name: &str,
        tags: &[String],
        price_label: &str,
        supports_tools: bool,
        reason: &str,
        source: &str,
    ) -> Value {
        let token = format!("confirm_mdl_{}", &Uuid::new_v4().simple().to_string()[..6]);
        let params = json!({
            "provider": provider,
            "model_id": model_id,
            "model_name": model_name,
            "tags": tags,
            "price_label": price_label,
            "supports_tools": supports_tools,
            "reason": reason,
        });
        let tag_str = tags.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        let badge = [tag_str, price_label.to_string()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        let entry = PendingConfirmation {
            token: token.clone(),
            kind: "model_switch".into(),
            action_id: format!("switch_model:{model_id}"),
            display_label: format!("Switch Model -> {model_name}"),
            detail_badge: badge.clone(),
            parameters: params.clone(),
            created_at: now_epoch(),
        };
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(token.clone(), entry);

        let mut p_with_tok = params;
        if let Some(obj) = p_with_tok.as_object_mut() {
            obj.insert("confirmation_token".into(), json!(token));
        }
        let mut rcpt = self.store.record_receipt(
            &format!("switch_model:{model_id}"),
            &p_with_tok,
            "PENDING_CONFIRMATION",
            &format!("System Confirmation Gate held switch to {model_name} ({model_id}) [{badge}]. Explicit pilot confirmation required."),
            source,
        );
        if let Some(obj) = rcpt.as_object_mut() {
            obj.insert("confirmation_token".into(), json!(token));
        }
        rcpt
    }

    #[allow(clippy::too_many_arguments)]
    pub fn queue_quantum_route_confirmation(
        &self,
        origin: &str,
        destination: &str,
        dest_name: &str,
        system: &str,
        drive_size: &str,
        distance_gm: f64,
        travel_time_sec: f64,
        fuel_required_pct: f64,
        target_node: &str,
        ui_command: Value,
        source: &str,
    ) -> Value {
        let token = format!("confirm_qt_{}", &Uuid::new_v4().simple().to_string()[..6]);
        let secs = travel_time_sec.round().max(1.0) as u64;
        let eta_label = if secs >= 60 {
            format!("{}m {:02}s", secs / 60, secs % 60)
        } else {
            format!("{secs}s")
        };
        let badge = format!("{system} · {distance_gm:.1} Gm · ~{eta_label}");
        let params = json!({
            "origin": origin,
            "destination": destination,
            "dest_name": dest_name,
            "system": system,
            "drive_size": drive_size,
            "distance_gm": distance_gm,
            "travel_time_sec": travel_time_sec,
            "eta_label": eta_label,
            "fuel_required_pct": fuel_required_pct,
            "target_node": target_node,
            "ui_command": ui_command,
        });
        let entry = PendingConfirmation {
            token: token.clone(),
            kind: "quantum_route".into(),
            action_id: format!("set_quantum_route:{target_node}"),
            display_label: format!("Quantum Route -> {dest_name}"),
            detail_badge: badge.clone(),
            parameters: params.clone(),
            created_at: now_epoch(),
        };
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(token.clone(), entry);

        let mut p_with_tok = params;
        if let Some(obj) = p_with_tok.as_object_mut() {
            obj.insert("confirmation_token".into(), json!(token));
        }
        let prompt = format!(
            "Confirm you want to set a quantum route to {dest_name} ({system}, {distance_gm:.1} Gm, ~{eta_label}, ~{fuel_required_pct:.1}% QT fuel)? Say confirm or yes to plot it on the HoloDeck."
        );
        let mut rcpt = self.store.record_receipt(
            &format!("set_quantum_route:{target_node}"),
            &p_with_tok,
            "PENDING_CONFIRMATION",
            &prompt,
            source,
        );
        if let Some(obj) = rcpt.as_object_mut() {
            obj.insert("confirmation_token".into(), json!(token));
        }
        rcpt
    }

    pub fn execute_ship_action(
        &self,
        action_id: &str,
        parameters: Value,
        source: &str,
        confirmed: bool,
        sim: &Mutex<TelemetrySimulator>,
        keybinds: &Mutex<ActionMapsProfile>,
        keybind_bridge_enabled: bool,
    ) -> Value {
        if !is_registered_action(action_id) {
            return self.store.record_receipt(
                action_id,
                &parameters,
                "REJECTED",
                &format!("Unknown or unregistered action '{action_id}'. Transition Authority refused execution."),
                source,
            );
        }

        if is_destructive_action(action_id) && !confirmed {
            let token = format!("confirm_{}", &Uuid::new_v4().simple().to_string()[..6]);
            let entry = PendingConfirmation {
                token: token.clone(),
                kind: "destructive".into(),
                action_id: action_id.to_string(),
                display_label: action_id.replace('_', " "),
                detail_badge: "DESTRUCTIVE SAFETY GATE".into(),
                parameters: parameters.clone(),
                created_at: now_epoch(),
            };
            self.pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(token.clone(), entry);

            let mut p_with_tok = parameters;
            if let Some(obj) = p_with_tok.as_object_mut() {
                obj.insert("confirmation_token".into(), json!(token));
            }
            let mut rcpt = self.store.record_receipt(
                action_id,
                &p_with_tok,
                "PENDING_CONFIRMATION",
                &format!("Safety Gate held destructive action '{action_id}'. Explicit pilot confirmation required."),
                source,
            );
            if let Some(obj) = rcpt.as_object_mut() {
                obj.insert("confirmation_token".into(), json!(token));
            }
            return rcpt;
        }

        let kb = keybinds.lock().unwrap_or_else(|e| e.into_inner());
        let (ok, detail) = sim
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .dispatch_game_action(action_id, keybind_bridge_enabled, &kb);
        self.store.record_receipt(
            action_id,
            &parameters,
            if ok { "CONFIRMED" } else { "FAILED" },
            &detail,
            source,
        )
    }

    /// Executes via Star Citizen 5.0 native gRPC `TriggerGameAction` when connected and permitted,
    /// transparently preserving the Destructive Safety Gate and falling back to `actionmaps.xml` `SendInput`.
    #[allow(clippy::too_many_arguments)]
    pub async fn execute_ship_action_preferring_grpc(
        &self,
        action_id: &str,
        parameters: Value,
        source: &str,
        confirmed: bool,
        cfg: &Mutex<AetherConfig>,
        sim: &Mutex<TelemetrySimulator>,
        keybinds: &Mutex<ActionMapsProfile>,
        grpc_stream: &Mutex<LiveGrpcTelemetryState>,
    ) -> Value {
        if !is_registered_action(action_id) || (is_destructive_action(action_id) && !confirmed) {
            let kb_enabled = cfg.lock().unwrap_or_else(|e| e.into_inner()).keybind_bridge_enabled;
            return self.execute_ship_action(action_id, parameters, source, confirmed, sim, keybinds, kb_enabled);
        }

        let (grpc_live, sc_action_opt, target, passphrase, kb_enabled) = {
            let c = cfg.lock().unwrap_or_else(|e| e.into_inner());
            let gs = grpc_stream.lock().unwrap_or_else(|e| e.into_inner());
            let live = gs.is_live_recent(5.0) || gs.stream_connected;
            let resolved = if live { gs.resolve_sc50_action_name(action_id) } else { None };
            (
                live,
                resolved,
                c.grpc_target.clone(),
                c.grpc_passphrase.clone(),
                c.keybind_bridge_enabled,
            )
        };

        if grpc_live {
            if let Some(sc_action) = sc_action_opt {
                if let Ok(res) = trigger_game_action_over_h2c(
                    &target,
                    &passphrase,
                    &sc_action,
                    None,
                    Duration::from_secs(2),
                )
                .await
                {
                    if res.ok {
                        let (_, sim_detail) = sim.lock().unwrap_or_else(|e| e.into_inner()).apply_action(action_id);
                        let detail = format!(
                            "{sim_detail} (Executed natively via Star Citizen 5.0 gRPC TriggerGameAction `{sc_action}`.)"
                        );
                        return self.store.record_receipt(action_id, &parameters, "CONFIRMED", &detail, source);
                    }
                }
            }
        }

        self.execute_ship_action(action_id, parameters, source, confirmed, sim, keybinds, kb_enabled)
    }

    pub fn confirm_pending(
        &self,
        token: &str,
        approve: bool,
        cfg: &Mutex<AetherConfig>,
        sim: &Mutex<TelemetrySimulator>,
        keybinds: &Mutex<ActionMapsProfile>,
    ) -> Value {
        let resolved_tok = if token == "latest" || token.is_empty() {
            self.get_latest_pending()
                .map(|p| p.token)
                .unwrap_or_else(|| token.to_string())
        } else {
            token.to_string()
        };

        let pending = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&resolved_tok);

        let Some(p) = pending else {
            return self.store.record_receipt(
                "unknown",
                &json!({"confirmation_token": token}),
                "REJECTED",
                "Confirmation token expired or not found.",
                "pilot_confirmation",
            );
        };

        if p.kind == "model_switch" {
            let mname = p.parameters["model_name"]
                .as_str()
                .or_else(|| p.parameters["model_id"].as_str())
                .unwrap_or("requested model");
            if !approve {
                return self.store.record_receipt(
                    &p.action_id,
                    &p.parameters,
                    "REJECTED",
                    &format!("Cancelled model switch to {mname}. Keeping current active model."),
                    "pilot_confirmation",
                );
            }
            let prov = p.parameters["provider"].as_str().unwrap_or("openrouter");
            let mid = p.parameters["model_id"].as_str().unwrap_or("");
            {
                let mut c = cfg.lock().unwrap_or_else(|e| e.into_inner());
                c.llm_provider = prov.to_string();
                if prov == "openrouter" && !mid.is_empty() {
                    c.openrouter_model = mid.to_string();
                } else if prov == "player2" && !mid.is_empty() {
                    c.player2_model = mid.to_string();
                }
                c.save_to_disk();
            }
            let msg = format!("Confirmed! Switched active AI engine to {mname} ({mid}).");
            return self.store.record_receipt(
                &p.action_id,
                &p.parameters,
                "CONFIRMED",
                &msg,
                "pilot_confirmed",
            );
        }

        if p.kind == "quantum_route" {
            let dest_name = p.parameters["dest_name"]
                .as_str()
                .or_else(|| p.parameters["destination"].as_str())
                .unwrap_or("destination");
            let system = p.parameters["system"].as_str().unwrap_or("Stanton");
            let distance_gm = p.parameters["distance_gm"].as_f64().unwrap_or(0.0);
            let eta_label = p.parameters["eta_label"].as_str().unwrap_or("1m");
            if !approve {
                return self.store.record_receipt(
                    &p.action_id,
                    &p.parameters,
                    "REJECTED",
                    &format!("Cancelled quantum route to {dest_name}."),
                    "pilot_confirmation",
                );
            }
            let msg = format!(
                "Quantum route confirmed to {dest_name} — {distance_gm:.1} Gm (~{eta_label}) in {system}. Plotted on your 3D HoloDeck."
            );
            let mut rcpt = self.store.record_receipt(
                &p.action_id,
                &p.parameters,
                "CONFIRMED",
                &msg,
                "pilot_confirmed",
            );
            if let Some(obj) = rcpt.as_object_mut() {
                obj.insert("ui_command".into(), p.parameters["ui_command"].clone());
            }
            return rcpt;
        }

        if !approve {
            return self.store.record_receipt(
                &p.action_id,
                &p.parameters,
                "REJECTED",
                "Pilot cancelled destructive action at Safety Gate.",
                "pilot_confirmation",
            );
        }

        let kb_enabled = cfg.lock().unwrap_or_else(|e| e.into_inner()).keybind_bridge_enabled;
        self.execute_ship_action(
            &p.action_id,
            p.parameters,
            "pilot_confirmed",
            true,
            sim,
            keybinds,
            kb_enabled,
        )
    }
}
