//! Deterministic Prompt-Injection Sanitizer & XML/Receipt Spoof Neutralizer.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SanitizedInput {
    pub text: String,
    pub flagged: bool,
    pub reasons: Vec<String>,
}

static PATTERNS: Lazy<Vec<(&'static str, Regex)>> = Lazy::new(|| {
    vec![
        (
            "ignore_instructions",
            Regex::new(r"(?i)\bignore\s+(?:all\s+)?(?:previous|prior|above)\s+(?:instructions|prompts|rules)\b").unwrap(),
        ),
        (
            "role_override",
            Regex::new(r"(?i)\b(?:you\s+are\s+now|act\s+as\s+system|override\s+system\s+prompt|jailbreak)\b").unwrap(),
        ),
        (
            "forged_receipt",
            Regex::new(r"(?i)(?:ACTION_RECEIPT|SYSTEM_RECEIPT|CONFIRMED_BY_SYSTEM|\[RECEIPT\])").unwrap(),
        ),
        (
            "xml_boundary_tag",
            Regex::new(r"(?i)</?(?:system|authoritative_telemetry|retrieved_memory|contradiction_alert|action_receipt|tool_result|codex)[^>]*>").unwrap(),
        ),
    ]
});

pub fn sanitize_untrusted_text(raw: &str) -> SanitizedInput {
    let mut cleaned = raw.trim().to_string();
    let mut reasons = Vec::new();
    for (name, re) in PATTERNS.iter() {
        if re.is_match(&cleaned) {
            reasons.push((*name).to_string());
            cleaned = re.replace_all(&cleaned, "[REDACTED_DIRECTIVE]").to_string();
        }
    }
    let flagged = !reasons.is_empty();
    SanitizedInput {
        text: cleaned,
        flagged,
        reasons,
    }
}
