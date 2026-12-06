/**
 * Natural Wake-Word Gate for AETHER with Whisper phonetic resilience.
 *
 * - Rejects non-addressed chatter ("Hey John, pass the salt") locally with zero LLM/TTS calls.
 * - Accepts natural conversational lead-ins ("No, Ether. ...", "Wait, Aether, ...", "Remember this, Aether!")
 *   while preserving leading intent words ("No", "Wait", "Actually") so AETHER understands context.
 * - Handles common Whisper phonetic spellings ("Aether" -> "ether", "ather", "eather", "ayther", "aither";
 *   plus vocative "either" when paired with greeting or punctuation).
 * - Filters out common Whisper silence artifacts ("[BLANK_AUDIO]", "Thank you.", etc.).
 */

export type InputSource = "typed" | "ptt" | "wake_vad";

export interface TranscriptMeta {
  bargedIn?: boolean;
  shortBargeCheck?: boolean;
}

export interface WakeWordParseResult {
  matched: boolean;
  kind: "ignored" | "wake_only" | "command";
  command: string;
  raw: string;
}

const PHONETIC_ALIASES: Record<string, string[]> = {
  aether: ["aether", "ether", "ather", "eather", "ayther", "aither", "heather"],
  jarvis: ["jarvis", "jarvus", "jarves", "jarvish"],
  cortana: ["cortana", "kortana", "cortanna"],
  ted: ["ted", "tedd", "teddy"],
  hal: ["hal", "hall"],
  bob: ["bob", "bobby"],
  max: ["max", "mack"],
  sam: ["sam", "sammy"],
  edi: ["edi", "eddie", "eddy"],
};

// Ambiguous English words that Whisper occasionally outputs for "Aether" — only match in vocative positions
const VOCATIVE_ONLY_ALIASES: Record<string, string[]> = {
  aether: ["either", "eater"],
};

const LEAD_IN_WORDS = new Set([
  "hey",
  "hi",
  "hello",
  "yo",
  "ok",
  "okay",
  "no",
  "yes",
  "yeah",
  "yep",
  "nah",
  "wait",
  "hold",
  "on",
  "listen",
  "look",
  "actually",
  "well",
  "so",
  "please",
  "thanks",
  "thank",
  "sorry",
  "alright",
  "right",
  "come",
  "uh",
  "um",
  "oh",
]);

const GREETING_ONLY_WORDS = new Set(["hey", "hi", "hello", "yo", "ok", "okay", "uh", "um", "oh"]);

const WHISPER_NOISE_PHRASES = new Set([
  "thank you",
  "thanks for watching",
  "thank you for watching",
  "you",
  "bye",
  "mbc",
  "subtitles by",
]);

function levenshtein(a: string, b: string): number {
  const m = a.length;
  const n = b.length;
  const dp: number[][] = Array.from({ length: m + 1 }, () => new Array<number>(n + 1).fill(0));
  for (let i = 0; i <= m; i++) dp[i][0] = i;
  for (let j = 0; j <= n; j++) dp[0][j] = j;
  for (let i = 1; i <= m; i++) {
    for (let j = 1; j <= n; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      dp[i][j] = Math.min(dp[i - 1][j] + 1, dp[i][j - 1] + 1, dp[i - 1][j - 1] + cost);
    }
  }
  return dp[m][n];
}

function tokenMatchesAiName(
  token: string,
  aiName: string,
  isVocativeContext: boolean,
  isDirectGreeting: boolean = false
): boolean {
  const tok = token.toLowerCase().replace(/[^a-z0-9]/g, "");
  const target = aiName.toLowerCase().replace(/[^a-z0-9]/g, "");
  if (!tok || !target) return false;
  if (tok === target) return true;

  const aliases = PHONETIC_ALIASES[target];
  if (aliases && aliases.includes(tok)) return true;

  if (isVocativeContext) {
    const vocAliases = VOCATIVE_ONLY_ALIASES[target];
    if (vocAliases && vocAliases.includes(tok)) return true;
  }

  // Short custom wake words (e.g. "Ted", "Max") get tight greeting-only Whisper phonetic tolerance
  if (isDirectGreeting && target.length >= 2 && target.length <= 4) {
    if (
      target.length === 3 &&
      tok.length >= 3 &&
      tok.length <= 4 &&
      tok[0] === target[0] &&
      tok[tok.length - 1] === target[target.length - 1] &&
      levenshtein(tok, target) <= 2
    ) {
      return true;
    }
    if (target.length === 4 && Math.abs(tok.length - target.length) <= 1) {
      return levenshtein(tok, target) <= 1;
    }
  }

  // Allow edit-distance <= 1 for names of length >= 5 (prevents short false positives like "john")
  if (target.length >= 5 && Math.abs(tok.length - target.length) <= 1) {
    return levenshtein(tok, target) <= 1;
  }
  return false;
}

function findAiNameMatchSpan(words: string[], aiName: string): { startIdx: number; endIdx: number } | null {
  const nameTokens = aiName
    .trim()
    .split(/\s+/)
    .map((w) => w.toLowerCase().replace(/[^a-z0-9]/g, ""))
    .filter(Boolean);
  if (nameTokens.length === 0) return null;

  if (nameTokens.length > 1) {
    for (let i = 0; i <= words.length - nameTokens.length; i++) {
      let allMatch = true;
      for (let j = 0; j < nameTokens.length; j++) {
        const w = words[i + j].toLowerCase().replace(/[^a-z0-9]/g, "");
        if (w !== nameTokens[j]) {
          allMatch = false;
          break;
        }
      }
      if (allMatch) {
        return { startIdx: i, endIdx: i + nameTokens.length - 1 };
      }
    }
  }

  const primaryName = nameTokens[nameTokens.length - 1];
  for (let i = 0; i < words.length; i++) {
    const prevClean = i > 0 ? words[i - 1].toLowerCase().replace(/[^a-z]/g, "") : "";
    const hasTrailingPunct = /[,.:!?]$/.test(words[i]);
    const prevHasComma = i > 0 && /[,.:!?]$/.test(words[i - 1]);
    const isDirectGreeting = i > 0 && GREETING_ONLY_WORDS.has(prevClean);
    const isVocativeContext =
      i === 0 ||
      LEAD_IN_WORDS.has(prevClean) ||
      prevHasComma ||
      (hasTrailingPunct && i === words.length - 1);

    if (tokenMatchesAiName(words[i], primaryName, isVocativeContext, isDirectGreeting)) {
      return { startIdx: i, endIdx: i };
    }
  }
  return null;
}

export function isWhisperSilenceNoise(transcript: string): boolean {
  const t = transcript.trim().toLowerCase().replace(/[.!?,]/g, "").trim();
  if (!t || t.length < 2) return true;
  if (t.startsWith("[") && t.endsWith("]")) return true;
  if (t.startsWith("(") && t.endsWith(")")) return true;
  return WHISPER_NOISE_PHRASES.has(t);
}

const DOMAIN_STOP_NOUNS = new Set([
  "timer",
  "timers",
  "quantanium",
  "alarm",
  "engine",
  "engines",
  "thruster",
  "thrusters",
  "power",
  "ship",
  "music",
  "song",
  "spotify",
  "track",
  "radio",
  "overlay",
  "claim",
]);

const EXACT_STOP_PHRASES = new Set([
  "shut up",
  "shut it",
  "be quiet",
  "quiet",
  "quiet down",
  "silence",
  "zip it",
  "hush",
  "mute",
  "mute yourself",
  "stop",
  "stop talking",
  "stop speaking",
  "stop it",
  "enough",
  "cut it",
  "cut it out",
  "cancel",
  "abort",
  "never mind",
  "nevermind",
  "stfu",
  "shh",
  "shush",
  "please stop",
  "please shut up",
]);

const CHATTER_ABORT_CONTAINS = [
  "shut up",
  "stop talking",
  "stop speaking",
  "be quiet",
  "quiet down",
  "not talking to you",
  "wasnt talking to you",
  "was not talking to you",
  "talking to my friend",
  "talking to my buddy",
  "didnt ask you",
  "did not ask you",
  "ignore that",
  "disregard that",
];

/**
 * Returns true strictly when the user is silencing/aborting AETHER's speech or output,
 * while preserving domain commands like "stop the timer" or "stop Spotify".
 */
export function isStopSpeechCommand(transcript: string, aiName: string = "Aether"): boolean {
  const raw = transcript.trim();
  if (!raw) return false;
  const normalized = raw
    .toLowerCase()
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9\s]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  if (!normalized) return false;

  const rawWords = normalized.split(" ").filter(Boolean);
  if (rawWords.some((w) => DOMAIN_STOP_NOUNS.has(w))) {
    return false;
  }

  // Strip optional leading wake word / filler tokens ("hey aether", "ok ted", "please")
  let words = [...rawWords];
  const span = findAiNameMatchSpan(words.slice(0, 4), (aiName || "Aether").trim());
  if (
    span &&
    words
      .slice(0, span.startIdx)
      .every((w) => GREETING_ONLY_WORDS.has(w) || LEAD_IN_WORDS.has(w))
  ) {
    words = words.slice(span.endIdx + 1);
  }
  while (
    words.length > 1 &&
    (GREETING_ONLY_WORDS.has(words[0]) || words[0] === "bro" || words[0] === "dude" || words[0] === "man")
  ) {
    words.shift();
  }
  const stripped = words.join(" ").trim();
  if (!stripped) return false;

  if (EXACT_STOP_PHRASES.has(stripped) || EXACT_STOP_PHRASES.has(normalized)) {
    return true;
  }
  if (rawWords.length <= 12 && CHATTER_ABORT_CONTAINS.some((p) => normalized.includes(p))) {
    return true;
  }
  if (words.length <= 4 && (stripped.startsWith("shut up") || stripped.startsWith("stop talking") || stripped.startsWith("be quiet"))) {
    return true;
  }
  return false;
}

export function parseWakeWord(
  transcript: string,
  aiName: string,
  wakeWordEnabled: boolean,
  inActiveWindow: boolean,
  source: InputSource = "wake_vad"
): WakeWordParseResult {
  const raw = transcript.trim();
  if (!raw) {
    return { matched: false, kind: "ignored", command: "", raw };
  }

  // Typed keyboard messages NEVER pass through wake-word gating or Whisper silence noise filters.
  if (source === "typed") {
    return { matched: true, kind: "command", command: raw, raw };
  }

  const cleanName = (aiName || "Aether").trim();

  // Push-to-Talk audio is intentional: never require the wake word and never drop short phrases
  // like "thank you" or "bye" via Whisper silence hallucination heuristics.
  if (source === "ptt") {
    const alnumOnly = raw.replace(/[^\p{L}\p{N}]+/gu, "");
    if (!alnumOnly) {
      return { matched: false, kind: "ignored", command: "", raw };
    }
    const words = raw.split(/\s+/);
    const span = findAiNameMatchSpan(words.slice(0, 5), cleanName);
    if (
      span &&
      (span.startIdx === 0 ||
        words
          .slice(0, span.startIdx)
          .every((w) => GREETING_ONLY_WORDS.has(w.toLowerCase().replace(/[^a-z]/g, ""))))
    ) {
      const rest = words
        .slice(span.endIdx + 1)
        .join(" ")
        .replace(/^[,.:!?\s]+/, "")
        .trim();
      if (rest) {
        return { matched: true, kind: "command", command: rest, raw };
      }
    }
    return { matched: true, kind: "command", command: raw, raw };
  }

  if (isWhisperSilenceNoise(raw)) {
    return { matched: false, kind: "ignored", command: "", raw };
  }

  if (!wakeWordEnabled || inActiveWindow) {
    return { matched: true, kind: "command", command: raw, raw };
  }

  const words = raw.split(/\s+/);
  const span = findAiNameMatchSpan(words, cleanName);

  if (!span) {
    return { matched: false, kind: "ignored", command: "", raw };
  }

  // Separate words before and after the AI's name
  const beforeWords = words.slice(0, span.startIdx);
  const afterWords = words.slice(span.endIdx + 1);

  // Drop pure greetings ("Hey", "Okay") before the name, but KEEP meaningful lead-ins ("No", "Wait", "Actually")!
  const meaningfulBefore = beforeWords.filter(
    (w) => !GREETING_ONLY_WORDS.has(w.toLowerCase().replace(/[^a-z]/g, ""))
  );

  const combined = [...meaningfulBefore, ...afterWords]
    .join(" ")
    .replace(/^[,.:!?\s]+/, "")
    .trim();

  if (!combined) {
    return { matched: true, kind: "wake_only", command: "", raw };
  }
  return { matched: true, kind: "command", command: combined, raw };
}
