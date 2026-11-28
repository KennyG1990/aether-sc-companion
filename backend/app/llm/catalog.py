"""OpenRouter Full Model Catalog Retriever, Deterministic Capability Multi-Tagger & OAuth 2.0 PKCE Manager."""

from __future__ import annotations

import base64
import hashlib
import re
import secrets
import time
from typing import Any
from urllib.parse import urlencode

import httpx

from ..config import AetherConfig


FALLBACK_TAGGED_MODELS: list[dict[str, Any]] = [
    {
        "id": "google/gemini-2.5-flash",
        "name": "Google: Gemini 2.5 Flash",
        "context_length": 1048576,
        "pricing": {"prompt": "0.00000015", "completion": "0.00000060"},
        "supported_parameters": ["tools", "tool_choice", "temperature", "max_tokens"],
        "architecture": {"modality": "text+image->text", "input_modalities": ["text", "image"]},
        "description": "Ultra-fast low-latency multimodal workhorse with strong tool calling.",
    },
    {
        "id": "anthropic/claude-3.7-sonnet",
        "name": "Anthropic: Claude 3.7 Sonnet",
        "context_length": 200000,
        "pricing": {"prompt": "0.000003", "completion": "0.000015"},
        "supported_parameters": ["tools", "tool_choice", "temperature", "max_tokens"],
        "architecture": {"modality": "text+image->text", "input_modalities": ["text", "image"]},
        "description": "Flagship coding, reasoning, nuance, and character roleplay with elite tool calling.",
    },
    {
        "id": "anthropic/claude-3.5-haiku",
        "name": "Anthropic: Claude 3.5 Haiku",
        "context_length": 200000,
        "pricing": {"prompt": "0.0000008", "completion": "0.000004"},
        "supported_parameters": ["tools", "tool_choice", "temperature"],
        "architecture": {"modality": "text+image->text", "input_modalities": ["text", "image"]},
        "description": "Snappy, witty low-latency Anthropic model ideal for real-time voice companions.",
    },
    {
        "id": "openai/gpt-4o-mini",
        "name": "OpenAI: GPT-4o-mini",
        "context_length": 128000,
        "pricing": {"prompt": "0.00000015", "completion": "0.0000006"},
        "supported_parameters": ["tools", "tool_choice", "response_format"],
        "architecture": {"modality": "text+image->text", "input_modalities": ["text", "image"]},
        "description": "Fast, budget-friendly OpenAI model with reliable function calling.",
    },
    {
        "id": "openai/gpt-4o",
        "name": "OpenAI: GPT-4o",
        "context_length": 128000,
        "pricing": {"prompt": "0.0000025", "completion": "0.00001"},
        "supported_parameters": ["tools", "tool_choice", "response_format"],
        "architecture": {"modality": "text+image->text", "input_modalities": ["text", "image"]},
        "description": "Flagship multimodal OpenAI generalist with fast response times and tool use.",
    },
    {
        "id": "google/gemini-2.5-pro",
        "name": "Google: Gemini 2.5 Pro",
        "context_length": 1048576,
        "pricing": {"prompt": "0.00000125", "completion": "0.00001"},
        "supported_parameters": ["tools", "tool_choice", "reasoning"],
        "architecture": {"modality": "text+image->text", "input_modalities": ["text", "image"]},
        "description": "Frontier deep reasoning, coding, and 1M context analysis.",
    },
    {
        "id": "deepseek/deepseek-chat-v3-0324",
        "name": "DeepSeek: DeepSeek V3",
        "context_length": 128000,
        "pricing": {"prompt": "0.00000027", "completion": "0.0000011"},
        "supported_parameters": ["tools", "tool_choice", "temperature"],
        "architecture": {"modality": "text->text", "input_modalities": ["text"]},
        "description": "High-intelligence, low-cost general, coding, and roleplay model.",
    },
    {
        "id": "deepseek/deepseek-r1",
        "name": "DeepSeek: R1 (Reasoning)",
        "context_length": 128000,
        "pricing": {"prompt": "0.00000055", "completion": "0.00000219"},
        "supported_parameters": ["reasoning", "include_reasoning", "temperature"],
        "architecture": {"modality": "text->text", "input_modalities": ["text"]},
        "description": "Slow deep chain-of-thought reasoning specialist.",
    },
    {
        "id": "meta-llama/llama-3.3-70b-instruct",
        "name": "Meta: Llama 3.3 70B Instruct",
        "context_length": 131072,
        "pricing": {"prompt": "0.00000012", "completion": "0.0000003"},
        "supported_parameters": ["tools", "tool_choice", "temperature"],
        "architecture": {"modality": "text->text", "input_modalities": ["text"]},
        "description": "Fast open-weights 70B instruct model with tool support.",
    },
]

ALL_KNOWN_TAGS: tuple[str, ...] = (
    "voice-copilot",
    "tool-calling",
    "ultra-fast",
    "fast",
    "deep-thinking",
    "reasoning",
    "coding",
    "roleplay-persona",
    "vision",
    "long-context",
    "free",
    "budget",
    "frontier",
)


def _safe_per_million(val: Any) -> float:
    try:
        v = float(val or 0.0)
        return max(0.0, v * 1_000_000.0)
    except (TypeError, ValueError):
        return 0.0


def classify_openrouter_model(raw: dict[str, Any]) -> dict[str, Any]:
    """Deterministically categorize an OpenRouter model and stamp capability, speed, and cost tags."""
    mid = str(raw.get("id") or "").strip()
    name = str(raw.get("name") or mid).strip()
    desc = str(raw.get("description") or "").strip()
    ctx = int(raw.get("context_length") or 0)
    pricing = raw.get("pricing") or {}
    prompt_m = _safe_per_million(pricing.get("prompt"))
    comp_m = _safe_per_million(pricing.get("completion"))
    supp = {str(p).lower() for p in (raw.get("supported_parameters") or [])}
    arch = raw.get("architecture") or {}
    modality = str(arch.get("modality") or "").lower()
    in_mods = {str(x).lower() for x in (arch.get("input_modalities") or [])}

    blob = f"{mid} {name} {desc}".lower()
    slug = mid.lower()
    tags: list[str] = []

    # 1. Tool-calling capability (CRITICAL for AETHER's ship/voice/hologram actions!)
    supports_tools = ("tools" in supp or "tool_choice" in supp) or (
        not supp
        and any(k in slug for k in ("gpt-4", "claude-3", "gemini-2", "gemini-1.5", "mistral", "qwen", "llama-3.3", "command-r"))
        and ":free" not in slug
    )
    if supports_tools:
        tags.append("tool-calling")

    # 2. Speed / Thinking tier
    is_deep_thinker = (
        "reasoning" in supp
        and any(k in slug for k in ("-r1", "/o1", "/o3", "/o4", "qwq", "thinking", "reasoner"))
    ) or bool(re.search(r"(?:\br1\b|/o1\b|/o3\b|/o4\b|qwq|thinking|reasoner|opus)", slug))

    is_ultra_fast = (not is_deep_thinker) and (
        bool(re.search(r"(?:flash|haiku|mini|nano|\b3b\b|\b7b\b|\b8b\b|\b9b\b|\b12b\b|\b14b\b|small|instant|lite|nitro|turbo)", slug))
        or (0.0 < comp_m <= 0.45)
    )

    if is_deep_thinker:
        tags.append("deep-thinking")
    elif is_ultra_fast:
        tags.append("ultra-fast")
    else:
        tags.append("fast")

    # 3. Specialty strengths
    if supports_tools and not is_deep_thinker and (is_ultra_fast or comp_m <= 16.0):
        tags.append("voice-copilot")

    if is_deep_thinker or any(k in blob for k in ("reasoning", "math", "logic", "sonnet", "gpt-4o", "gpt-4.1", "gpt-5", "gemini-2.5-pro", "deepseek")):
        tags.append("reasoning")

    if any(k in blob for k in ("code", "coding", "coder", "codestral", "devstral", "sonnet", "gpt-4", "deepseek", "qwen")):
        tags.append("coding")

    if any(k in blob for k in ("roleplay", "character", "creative", "story", "hermes", "mytho", "euryale", "lumimaid", "claude", "mistral", "command-r")):
        tags.append("roleplay-persona")

    if "image" in in_mods or "image" in modality or any(k in slug for k in ("vision", "-vl", "pixtral", "gpt-4o", "claude-3", "gemini")):
        tags.append("vision")

    if ctx >= 128_000:
        tags.append("long-context")

    # 4. Pricing / Frontier tier
    is_free = ":free" in slug or (prompt_m == 0.0 and comp_m == 0.0 and raw.get("pricing") is not None)
    if is_free:
        tags.append("free")
    elif comp_m <= 0.65:
        tags.append("budget")

    if any(k in slug for k in ("claude-3.7-sonnet", "claude-sonnet-4", "claude-opus-4", "gpt-4o", "gpt-4.1", "gpt-5", "gemini-2.5-pro", "/o3", "grok-3", "deepseek-r1")):
        if "mini" not in slug and "nano" not in slug:
            tags.append("frontier")

    # Primary human-readable category badge
    if "voice-copilot" in tags and "ultra-fast" in tags:
        category = "Real-Time Voice Co-Pilot (Ultra-Fast + Tools)"
    elif "voice-copilot" in tags and "frontier" in tags:
        category = "Flagship Co-Pilot (Smart + Tools)"
    elif "deep-thinking" in tags:
        category = "Deep Reasoning (Slow Chain-of-Thought)"
    elif "coding" in tags and supports_tools:
        category = "Coding & Tool Specialist"
    elif "roleplay-persona" in tags:
        category = "Roleplay & Character Dialogue"
    else:
        category = "General Purpose LLM"

    price_str = "FREE" if is_free else f"${prompt_m:.2f}/${comp_m:.2f} per 1M"
    ctx_str = f"{ctx // 1000}k ctx" if ctx >= 1000 else ""
    detail = " · ".join(p for p in (category, price_str, ctx_str) if p)

    return {
        "id": mid,
        "name": name,
        "category": category,
        "tags": tags,
        "supports_tools": supports_tools,
        "context_length": ctx,
        "prompt_per_m": round(prompt_m, 4),
        "completion_per_m": round(comp_m, 4),
        "price_label": price_str,
        "detail": detail,
        "description": desc[:240],
    }


class OpenRouterCatalogAndAuth:
    """Retrieves & caches ALL OpenRouter models with deterministic tags + manages OpenRouter OAuth 2.0 PKCE."""

    def __init__(self, config: AetherConfig) -> None:
        self.config = config
        self._models_cache: list[dict[str, Any]] = []
        self._cached_at: float = 0.0
        self._pending_pkce: dict[str, tuple[str, float]] = {}  # state -> (verifier, created_at)

    async def get_catalog(self, force_refresh: bool = False) -> list[dict[str, Any]]:
        """Fetch all live models from OpenRouter (/api/v1/models) and categorize/tag every single one."""
        now = time.time()
        if not force_refresh and self._models_cache and (now - self._cached_at < 900.0):
            return self._models_cache

        raw_list: list[dict[str, Any]] = []
        try:
            async with httpx.AsyncClient(timeout=8.0) as client:
                resp = await client.get("https://openrouter.ai/api/v1/models")
                if resp.status_code == 200:
                    raw_list = resp.json().get("data") or []
        except Exception:
            raw_list = []

        if not raw_list:
            raw_list = list(FALLBACK_TAGGED_MODELS)

        classified = [classify_openrouter_model(m) for m in raw_list if m.get("id")]
        # Sort so AETHER-ready `voice-copilot` + `frontier`/`ultra-fast` models float cleanly to the top!
        classified.sort(
            key=lambda m: (
                0 if "voice-copilot" in m["tags"] else 1,
                0 if ("frontier" in m["tags"] or "ultra-fast" in m["tags"]) else 1,
                0 if m["supports_tools"] else 1,
                m["name"].lower(),
            )
        )
        self._models_cache = classified
        self._cached_at = now
        return classified

    async def search_best_candidates(
        self,
        query: str = "",
        desired_tags: list[str] | None = None,
        limit: int = 5,
    ) -> list[dict[str, Any]]:
        """Intelligently score & rank all 300+ OpenRouter models against natural-language intent & tags."""
        catalog = await self.get_catalog()
        q_low = (query or "").strip().lower()
        req_tags = {t.strip().lower() for t in (desired_tags or []) if t.strip()}

        # Infer implicit tags from natural-language phrasings ("faster model", "cheaper", "smarter", "free", "roleplay")
        if any(w in q_low for w in ("faster", "fast", "quick", "speed", "low latency", "snappy", "instant", "flash", "haiku", "mini")):
            req_tags.add("ultra-fast")
        if any(w in q_low for w in ("smart", "smarter", "smartest", "best", "flagship", "frontier")):
            req_tags.add("frontier")
        if any(w in q_low for w in ("think", "reasoning", "deep", "math", "logic")):
            req_tags.add("reasoning")
        if any(w in q_low for w in ("cheap", "cheaper", "budget", "low cost", "inexpensive")):
            req_tags.add("budget")
        if "free" in q_low:
            req_tags.add("free")
        if any(w in q_low for w in ("roleplay", "character", "creative", "funny", "banter")):
            req_tags.add("roleplay-persona")
        if any(w in q_low for w in ("code", "coding", "programming")):
            req_tags.add("coding")

        stopwords = {
            "change", "switch", "use", "pick", "choose", "model", "openrouter", "to", "a", "an", "the",
            "something", "faster", "fast", "quick", "smart", "smarter", "cheap", "cheaper", "free",
            "better", "good", "at", "for", "on", "your", "my", "please",
        }
        specific_tokens = [t for t in re.findall(r"[a-z0-9.\-]+", q_low) if len(t) >= 2 and t not in stopwords]

        scored: list[tuple[float, dict[str, Any]]] = []
        current_id = self.config.openrouter_model.strip().lower()

        for m in catalog:
            mid_low = m["id"].lower()
            name_low = m["name"].lower()
            m_tags = set(m["tags"])
            score = 0.0

            # Exact slug or model name match wins immediately
            if q_low and (q_low == mid_low or q_low == name_low):
                score += 60.0

            for tok in specific_tokens:
                if tok in mid_low:
                    score += 14.0
                elif tok in name_low:
                    score += 10.0
                elif tok in m["description"].lower():
                    score += 3.0

            for rt in req_tags:
                if rt in m_tags:
                    score += 12.0
                else:
                    score -= 4.0

            # Strongly prefer models with `tool-calling` so AETHER doesn't lose cockpit/voice tool control!
            if m["supports_tools"]:
                score += 9.0
            else:
                score -= 8.0

            if "voice-copilot" in m_tags:
                score += 4.5
            if any(mid_low.startswith(v) for v in ("google/gemini-2.5", "anthropic/claude-", "openai/gpt-4", "deepseek/", "meta-llama/llama-3.3", "x-ai/grok", "qwen/qwen")):
                score += 4.0
            if "ultra-fast" in req_tags or "budget" in req_tags:
                score += max(0.0, 2.0 - m["completion_per_m"])
            if "frontier" in m_tags and ("ultra-fast" not in req_tags and "free" not in req_tags and "budget" not in req_tags):
                score += 2.5

            # Avoid proposing the exact model already active unless explicitly named
            if mid_low == current_id and not specific_tokens:
                score -= 20.0

            scored.append((score, m))

        scored.sort(key=lambda pair: pair[0], reverse=True)
        return [m for _, m in scored[:limit]]

    # === OPENROUTER 1-CLICK OAUTH 2.0 PKCE LOGIN ===

    def build_oauth_start_url(self, callback_base: str = "http://127.0.0.1:8785/api/llm/openrouter/callback") -> dict[str, Any]:
        """Generate OpenRouter OAuth 2.0 PKCE S256 login URL (`https://openrouter.ai/auth?...`)."""
        now = time.time()
        # Clean expired PKCE states (> 15 min)
        self._pending_pkce = {k: v for k, v in self._pending_pkce.items() if now - v[1] < 900.0}

        state = secrets.token_urlsafe(16)
        verifier = secrets.token_urlsafe(48)
        challenge = (
            base64.urlsafe_b64encode(hashlib.sha256(verifier.encode("ascii")).digest())
            .decode("ascii")
            .rstrip("=")
        )
        self._pending_pkce[state] = (verifier, now)

        cb_with_state = f"{callback_base}?{urlencode({'state': state})}"
        auth_url = f"https://openrouter.ai/auth?{urlencode({'callback_url': cb_with_state, 'code_challenge': challenge, 'code_challenge_method': 'S256'})}"
        return {"ok": True, "auth_url": auth_url, "callback_url": cb_with_state}

    async def exchange_oauth_code(self, code: str, state: str) -> tuple[bool, str]:
        entry = self._pending_pkce.pop(state or "", None)
        if not entry:
            return False, "Invalid or expired OpenRouter OAuth PKCE state. Click 'Sign in with OpenRouter' again."
        verifier, _ = entry
        try:
            async with httpx.AsyncClient(timeout=12.0) as client:
                resp = await client.post(
                    "https://openrouter.ai/api/v1/auth/keys",
                    headers={"Content-Type": "application/json"},
                    json={
                        "code": code,
                        "code_verifier": verifier,
                        "code_challenge_method": "S256",
                    },
                )
                resp.raise_for_status()
                key = str(resp.json().get("key") or "").strip()
                if not key:
                    return False, "OpenRouter OAuth response did not contain an API key."
                self.config.openrouter_api_key = key
                self.config.llm_provider = "openrouter"
                self.config.save_to_disk()
                return True, "OpenRouter connected via OAuth 2.0 PKCE and encrypted locally with Windows DPAPI!"
        except Exception as exc:
            return False, f"OpenRouter PKCE key exchange failed ({exc.__class__.__name__})."

    async def probe_key_status(self) -> dict[str, Any]:
        """Verify saved OpenRouter API key against GET /api/v1/auth/key (returns credit usage & limit)."""
        if not self.config.openrouter_api_key:
            return {"connected": False, "note": "No OpenRouter API key configured."}
        try:
            async with httpx.AsyncClient(timeout=6.0) as client:
                r = await client.get(
                    "https://openrouter.ai/api/v1/auth/key",
                    headers={"Authorization": f"Bearer {self.config.openrouter_api_key}"},
                )
                if r.status_code == 200:
                    d = r.json().get("data") or {}
                    return {
                        "connected": True,
                        "label": d.get("label") or "Active Key",
                        "usage_usd": round(float(d.get("usage") or 0.0), 4),
                        "limit_usd": d.get("limit"),
                        "is_free_tier": bool(d.get("is_free_tier")),
                    }
                return {"connected": False, "note": f"OpenRouter rejected key (HTTP {r.status_code})."}
        except Exception as exc:
            return {"connected": False, "note": f"OpenRouter unreachable ({exc.__class__.__name__})."}
