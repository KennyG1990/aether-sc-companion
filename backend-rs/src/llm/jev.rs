//! Parallel OpenRouter `Jev` (`typesafe/jev-1.14`) System-1 Intent Decision Router.
//! Runs concurrently beside Player2 / OpenRouter via `POST https://openrouter.ai/api/alpha/decisions`
//! so domain intent classification guides tool routing before LLM tool drift can occur.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::env;
use std::time::Instant;

pub const DEFAULT_JEV_DECISIONS_URL: &str = "https://openrouter.ai/api/alpha/decisions";
pub const DEFAULT_JEV_MODEL: &str = "typesafe/jev-1.14";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JevIntentDecision {
    pub intent: String,
    pub confidence: f64,
    pub probabilities: Value,
    pub model_used: String,
    pub latency_ms: u64,
    pub cost_usd: f64,
}

pub fn effective_jev_url() -> String {
    if let Ok(u) = env::var("AETHER_JEV_DECISIONS_URL") {
        let trimmed = u.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    DEFAULT_JEV_DECISIONS_URL.to_string()
}

pub async fn classify_pilot_intent(
    http: &reqwest::Client,
    api_key: &str,
    model: &str,
    utterance: &str,
    active_ship: &str,
    current_planet: &str,
) -> Result<JevIntentDecision, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("OpenRouter API key not configured for parallel Jev decision router.".into());
    }
    let trimmed_utt = utterance.trim();
    if trimmed_utt.is_empty() {
        return Err("Empty utterance.".into());
    }
    let chosen_model = if model.trim().is_empty() {
        DEFAULT_JEV_MODEL
    } else {
        model.trim()
    };

    let endpoint = effective_jev_url();
    let payload = json!({
        "model": chosen_model,
        "state": {
            "utterance": trimmed_utt,
            "active_ship": if active_ship.trim().is_empty() { "None selected" } else { active_ship.trim() },
            "current_planet": if current_planet.trim().is_empty() { "Stanton" } else { current_planet.trim() },
        },
        "questions": {
            "intent": {
                "type": "choice",
                "instructions": "Classify the Star Citizen pilot's primary cockpit intent so AETHER invokes the exact subsystem.",
                "criteria": {
                    "universe_location": "Showing on map, locating, or asking what/where a star system, planet, moon, space station, Lagrange station, city, outpost, or POI is (e.g. 'show me Hurston', 'show me Everus Harbor', 'where is Grim HEX').",
                    "ship_capabilities_or_fitment": "Asking what ships or ground vehicles fit inside/on another ship's hangar, flight pads, or vehicle bay, or asking about carrier bays, cargo hold, medical bed tiers, dimensions, or flight-ready status (e.g. 'what ships fit in a Carrack', 'what fits on a Liberator', 'can an Arrow fit in an Idris').",
                    "ship_loadout_or_upgrades": "Inspecting, swapping, filtering, or shopping for ship hardpoint components (weapons, shields, quantum drive, power plant, coolers, missiles) on owned ships.",
                    "ship_power": "Viewing or redistributing ship power pips/percentages, throttle, directional shields, stealth power, or toggling weapons/thrusters/shields power.",
                    "party_and_friends": "Asking about AETHER's in-app party system, friend codes, invites, or live party map location sync.",
                    "industrial_mining_salvage": "Planning mining or salvage operations ('I want to go mining', 'where should I salvage') or analyzing mining rock mass/resistance.",
                    "trade_and_economy": "Checking commodity prices, logging buy/sell terminal prices, or optimizing cargo trade routes.",
                    "quantum_route": "Setting or plotting a quantum travel route to a destination planet, moon, or station.",
                    "general_chat": "General conversation, AI rename/persona adjustment, lore/trivia, tactical threat check, or cockpit keybind action."
                }
            }
        }
    });

    let started = Instant::now();
    let resp = http
        .post(&endpoint)
        .bearer_auth(key)
        .header("HTTP-Referer", "https://aether.starcitizen.local")
        .header("X-Title", "AETHER Star Citizen Co-Pilot")
        .json(&payload)
        .timeout(std::time::Duration::from_millis(1800))
        .send()
        .await
        .map_err(|e| format!("Jev request error: {e}"))?;

    let status = resp.status().as_u16();
    let latency_ms = started.elapsed().as_millis() as u64;
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Jev HTTP {status} JSON decode error: {e}"))?;

    if !(200..300).contains(&status) {
        let err_txt = body["error"]["message"]
            .as_str()
            .or_else(|| body["message"].as_str())
            .unwrap_or("Unknown error");
        return Err(format!("Jev HTTP {status}: {err_txt}"));
    }

    let intent_ans = &body["answers"]["intent"];
    let choice = intent_ans["choice"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Jev response missing answers.intent.choice: {body}"))?
        .to_string();
    let confidence = intent_ans["confidence"]
        .as_f64()
        .unwrap_or_else(|| {
            intent_ans["probabilities"][&choice]
                .as_f64()
                .unwrap_or(0.0)
        });
    let probabilities = intent_ans["probabilities"].clone();
    let model_used = body["model"]
        .as_str()
        .unwrap_or(chosen_model)
        .to_string();
    let cost_usd = body["usage"]["cost"].as_f64().unwrap_or(0.0);

    Ok(JevIntentDecision {
        intent: choice,
        confidence,
        probabilities,
        model_used,
        latency_ms,
        cost_usd,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn jev_decision_classifier_parses_mock_alpha_decisions_endpoint() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let resp_json = json!({
                    "model": "typesafe/jev-1.14",
                    "answers": {
                        "intent": {
                            "type": "choice",
                            "choice": "universe_location",
                            "confidence": 0.94,
                            "probabilities": {
                                "universe_location": 0.94,
                                "ship_loadout_or_upgrades": 0.04,
                                "general_chat": 0.02
                            }
                        }
                    },
                    "usage": { "cost": 0.0001 }
                })
                .to_string();
                let http_resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_json.len(),
                    resp_json
                );
                let _ = sock.write_all(http_resp.as_bytes()).await;
            }
        });

        env::set_var("AETHER_JEV_DECISIONS_URL", format!("http://{addr}/api/alpha/decisions"));
        let client = reqwest::Client::new();
        let res = classify_pilot_intent(
            &client,
            "sk-or-test-key",
            DEFAULT_JEV_MODEL,
            "Hey Aether, show me Everest Harbor",
            "Anvil Liberator",
            "Hurston",
        )
        .await;
        env::remove_var("AETHER_JEV_DECISIONS_URL");
        let _ = server.await;

        let dec = res.expect("mock jev call should succeed");
        assert_eq!(dec.intent, "universe_location");
        assert!(dec.confidence >= 0.90);
        assert_eq!(dec.model_used, "typesafe/jev-1.14");
    }
}
