import React, { useEffect, useRef, useState } from "react";
import { Sparkles, HeartPulse, Music, ShieldCheck, Copy, Users, BookOpen, Clock, Navigation, Pickaxe, Crosshair, ScrollText, Keyboard, AlertTriangle, Skull, Zap, Radio, Coins, Gamepad2, Layers } from "lucide-react";
import {
  ActionReceipt,
  AetherConfigData,
  ClockInfo,
  CombatAutopsyEvent,
  GameLinkStatus,
  HeartbeatState,
  HoloRouteDescriptor,
  LLMModelOption,
  PersonaProfile,
  RefineryJobItem,
  RetrievedMemoryHit,
  ShipTelemetry,
  VoiceOption,
} from "../types";

type TabId = "systems" | "tactical" | "rag" | "receipts" | "persona" | "config" | "api";

interface InspectorPanelProps {
  activeTab: TabId;
  onTabChange: (tab: TabId) => void;
  ship: ShipTelemetry;
  config: AetherConfigData | null;
  heartbeat: HeartbeatState | null;
  gameLink: GameLinkStatus;
  currentMood: string;
  voices: VoiceOption[];
  voicesNote: string | null;
  onExecuteAction: (actionId: string) => void;
  onTriggerScenario: (scenario: string) => void;
  onPreviewGameLink: (state: "auto" | "red" | "yellow" | "green") => Promise<void>;
  onSetMood: (mood: string) => Promise<void>;
  onSaveConfig: (patch: Record<string, unknown>) => Promise<void>;
  onSavePersona: (profile: PersonaProfile) => Promise<void>;
  onOpenPersonaInterview: () => void;
  onPingHeartbeat: () => Promise<void>;
  onRefreshVoices: (providerOverride?: string) => Promise<void>;
  onTestVoice: () => void;
  onPlotRouteOnHolo: (route: HoloRouteDescriptor) => void;
  onOpenApiUpdates?: () => void;
  onOpenPower?: () => void;
  refreshTick: number;
}

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  activeTab: tab,
  onTabChange: setTab,
  ship,
  config,
  heartbeat,
  gameLink,
  currentMood,
  voices,
  voicesNote,
  onExecuteAction,
  onTriggerScenario,
  onPreviewGameLink,
  onSetMood,
  onSaveConfig,
  onSavePersona,
  onOpenPersonaInterview,
  onPingHeartbeat,
  onRefreshVoices,
  onTestVoice,
  onPlotRouteOnHolo,
  onOpenApiUpdates,
  onOpenPower,
  refreshTick,
}) => {
  const [memories, setMemories] = useState<RetrievedMemoryHit[]>([]);
  const [ragQuery, setRagQuery] = useState("");
  const [newMem, setNewMem] = useState("");
  const [receipts, setReceipts] = useState<ActionReceipt[]>([]);

  // Config form state
  const [provider, setProvider] = useState("player2");
  const [llmModels, setLlmModels] = useState<LLMModelOption[]>([]);
  const [modelTotalCount, setModelTotalCount] = useState<number>(0);
  const [modelTagFilter, setModelTagFilter] = useState<string>("");
  const [modelSearch, setModelSearch] = useState<string>("");
  const [openRouterAccount, setOpenRouterAccount] = useState<any>(null);
  const [elevenAccount, setElevenAccount] = useState<any>(null);
  const [player2Model, setPlayer2Model] = useState("");
  const [openRouterModel, setOpenRouterModel] = useState("anthropic/claude-3.7-sonnet");
  const [openRouterCustomModel, setOpenRouterCustomModel] = useState("");
  const [openRouterKey, setOpenRouterKey] = useState("");
  const [jevEnabled, setJevEnabled] = useState(true);
  const [jevModel, setJevModel] = useState("typesafe/jev-1.14");
  const [jevTesting, setJevTesting] = useState(false);
  const [jevTestNotice, setJevTestNotice] = useState<string | null>(null);
  const [player2Url, setPlayer2Url] = useState("http://127.0.0.1:4315");
  const [player2ModId, setPlayer2ModId] = useState("01a21115-8912-7b68-a847-f7b8e80a6afc");

  const [ttsProvider, setTtsProvider] = useState("player2_elevenlabs");
  const [voiceId, setVoiceId] = useState("01955d76-ed5b-754f-a070-a570ddfed516");
  const [elevenModelId, setElevenModelId] = useState("eleven_multilingual_v2");
  const [elevenKey, setElevenKey] = useState("");
  const [telemetryMode, setTelemetryMode] = useState("simulator");
  const [scExePath, setScExePath] = useState("");
  const [grpcPassphrase, setGrpcPassphrase] = useState("");
  const [grpcTesting, setGrpcTesting] = useState(false);
  const [grpcActionTestNote, setGrpcActionTestNote] = useState<string | null>(null);
  const [wakeWordEnabled, setWakeWordEnabled] = useState(true);
  const [bargeInEnabled, setBargeInEnabled] = useState(true);
  const [bargeInHoldMs, setBargeInHoldMs] = useState(1200);
  const [bargeInSensitivityPct, setBargeInSensitivityPct] = useState(55);
  const [wakeFollowupSec, setWakeFollowupSec] = useState(6);
  const [spotifyClientId, setSpotifyClientId] = useState("");
  const [spotifyTestSong, setSpotifyTestSong] = useState("Shoot to Thrill AC/DC");
  const [spotifyNotice, setSpotifyNotice] = useState<string | null>(null);
  const [saveNotice, setSaveNotice] = useState<string | null>(null);
  const [hosasListening, setHosasListening] = useState(false);
  const [hosasNotice, setHosasNotice] = useState<string | null>(null);

  // Encrypted Squad Lobby state (AES-256-GCM, pure telemetry — zero chat)
  const [lobby, setLobby] = useState<any>(null);
  const [joinCode, setJoinCode] = useState("");
  const [relayUrl, setRelayUrl] = useState("ws://127.0.0.1:8785");
  const [lobbyNotice, setLobbyNotice] = useState<string | null>(null);

  // Internal Clock & Autonomous Follow-Up state
  const [clockInfo, setClockInfo] = useState<ClockInfo | null>(null);
  const [clockNotice, setClockNotice] = useState<string | null>(null);

  // Formatted API Reference state (synced into SQLite Auto-RAG)
  const [apiDoc, setApiDoc] = useState<{
    path: string;
    markdown: string;
    sections: Array<{ id: string; level: number; title: string; body: string }>;
    indexed_chunks: number;
  } | null>(null);
  const [apiFilter, setApiFilter] = useState("");
  const [apiCopied, setApiCopied] = useState(false);

  // Persona edit state
  const [personaDraft, setPersonaDraft] = useState<PersonaProfile | null>(null);

  // Tactical Co-Pilot Calculators, Logbook & actionmaps.xml Profile state
  const [routeOrigin, setRouteOrigin] = useState("Orison");
  const [routeDest, setRouteDest] = useState("Bloom");
  const [routeDrive, setRouteDrive] = useState("S2");
  const [routeResult, setRouteResult] = useState<any>(null);

  const [mineOre, setMineOre] = useState("Quantanium");
  const [mineMass, setMineMass] = useState(8500);
  const [mineRes, setMineRes] = useState(38);
  const [mineComp, setMineComp] = useState(30);
  const [mineShip, setMineShip] = useState("Prospector");
  const [mineResult, setMineResult] = useState<any>(null);

  const [combatEnemy, setCombatEnemy] = useState("F7A Hornet Mk II");
  const [combatResult, setCombatResult] = useState<any>(null);

  const [logbook, setLogbook] = useState<any>(null);
  const [logCat, setLogCat] = useState("cargo_sell");
  const [logSum, setLogSum] = useState("");
  const [logDelta, setLogDelta] = useState<string>("");
  const [keybindProfile, setKeybindProfile] = useState<any>(null);

  // Survival, KOS Dossier, Fixer Ops, Mo.Trader Crew Split, ASOP/Klescher & Quantum Radio state
  const [kosItems, setKosItems] = useState<any[]>([]);
  const [aboardCrew, setAboardCrew] = useState<string[]>([]);
  const [kosHandle, setKosHandle] = useState("");
  const [kosReason, setKosReason] = useState("");
  const [kosThreat, setKosThreat] = useState("KOS");

  const [fixerOp, setFixerOp] = useState<any>(null);
  const [fixerStyle, setFixerStyle] = useState("auto");

  const [splitGross, setSplitGross] = useState<number>(0);
  const [splitCost, setSplitCost] = useState<number>(0);
  const [splitHandlesInput, setSplitHandlesInput] = useState<string>("");
  const [splitResult, setSplitResult] = useState<any>(null);

  const [klescherHours, setKlescherHours] = useState<number>(0);
  const [klescherMins, setKlescherMins] = useState<number>(0);
  const [klescherResult, setKlescherResult] = useState<any>(null);
  const [asopShip, setAsopShip] = useState<string>("");
  const [asopClaims, setAsopClaims] = useState<any[]>([]);
  const [refineryJobs, setRefineryJobs] = useState<RefineryJobItem[]>([]);
  const [refineryTotalScu, setRefineryTotalScu] = useState<number>(0);
  const [refStation, setRefStation] = useState<string>("CRU-L1");
  const [refOre, setRefOre] = useState<string>("Quantanium");
  const [refMethod, setRefMethod] = useState<string>("Dinyx Solvention");
  const [refScuInput, setRefScuInput] = useState<string>("");
  const [refMinsInput, setRefMinsInput] = useState<string>("");
  const [refineryNotice, setRefineryNotice] = useState<string | null>(null);
  const [combatEvents, setCombatEvents] = useState<CombatAutopsyEvent[]>([]);
  const [radioLine, setRadioLine] = useState<string>("");
  const [macroNotice, setMacroNotice] = useState<string>("");
  const [p2pState, setP2pState] = useState<any>(null);
  const [p2pInviteInput, setP2pInviteInput] = useState<string>("");
  const [p2pPeerInput, setP2pPeerInput] = useState<string>("");
  const [p2pNotice, setP2pNotice] = useState<string | null>(null);
  const [micProbe, setMicProbe] = useState<any>(null);
  const [visionMonitors, setVisionMonitors] = useState<any[]>([]);
  const [visionResult, setVisionResult] = useState<any>(null);
  const [visionBusy, setVisionBusy] = useState<boolean>(false);
  const [updaterState, setUpdaterState] = useState<any>(null);
  const [updaterBusy, setUpdaterBusy] = useState<boolean>(false);
  const bodyRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (bodyRef.current) {
      bodyRef.current.scrollTop = 0;
    }
  }, [tab]);

  useEffect(() => {
    if (config) {
      setProvider(config.llm_provider);
      setPlayer2Model(config.player2_model || "");
      setOpenRouterModel(config.openrouter_model);
      setPlayer2Url(config.player2_base_url);
      setPlayer2ModId(config.player2_game_key);
      setTtsProvider(config.tts_provider);
      setVoiceId(config.elevenlabs_voice_id);
      setElevenModelId(config.elevenlabs_model_id || "eleven_multilingual_v2");
      setTelemetryMode(config.telemetry_mode);
      setScExePath(config.star_citizen_exe_path || config.game_link?.exe_path || "");
      setWakeWordEnabled(config.wake_word_enabled);
      setBargeInEnabled(config.barge_in_enabled ?? true);
      setBargeInHoldMs(config.barge_in_hold_ms ?? 1200);
      setBargeInSensitivityPct(config.barge_in_sensitivity_pct ?? 55);
      setWakeFollowupSec(config.wake_followup_sec ?? 6);
      setSpotifyClientId(config.spotify_client_id || "");
      setJevEnabled(config.jev_enabled ?? true);
      setJevModel(config.jev_model || "typesafe/jev-1.14");
      setPersonaDraft(config.persona);
      if (config.clock) setClockInfo(config.clock);
    }
  }, [config]);

  const loadModelsForProvider = async (prov: string, tag = modelTagFilter, q = modelSearch, refresh = false) => {
    try {
      const params = new URLSearchParams({ provider: prov });
      if (tag) params.set("tag", tag);
      if (q) params.set("q", q);
      if (refresh) params.set("refresh", "true");
      const res = await fetch(`/api/llm/models?${params.toString()}`);
      if (res.ok) {
        const data = await res.json();
        setLlmModels(data.models || []);
        setModelTotalCount(data.total_count || (data.models || []).length);
      }
    } catch {
      // ignore
    }
  };

  const loadAccountStatuses = async () => {
    try {
      const [orRes, elRes] = await Promise.all([
        fetch("/api/llm/openrouter/status"),
        fetch("/api/tts/elevenlabs/account"),
      ]);
      if (orRes.ok) setOpenRouterAccount(await orRes.json());
      if (elRes.ok) setElevenAccount(await elRes.json());
    } catch {
      // ignore
    }
  };

  const startOpenRouterOAuth = async () => {
    const res = await fetch("/api/llm/openrouter/auth/start");
    if (res.ok) {
      const d = await res.json();
      if (d.auth_url) {
        window.open(d.auth_url, "_blank", "noopener,noreferrer");
        setSaveNotice("Opened OpenRouter OAuth 2.0 PKCE login tab!");
      }
    }
  };

  useEffect(() => {
    if (tab === "config") {
      loadModelsForProvider(provider, provider === "openrouter" ? modelTagFilter : "", provider === "openrouter" ? modelSearch : "");
      onRefreshVoices(ttsProvider);
      void loadAccountStatuses();
    }
  }, [tab, provider, ttsProvider, modelTagFilter, modelSearch, refreshTick]);

  useEffect(() => {
    if (!hosasListening) return;
    const onHosas = async (ev: Event) => {
      const detail = (ev as CustomEvent).detail;
      if (!detail || !detail.pressed || !detail.button) return;
      setHosasListening(false);
      try {
        const res = await fetch("/api/hosas/bind-ptt", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            device_name: String(detail.device_name || "HID Flight Stick"),
            button: Number(detail.button),
          }),
        });
        const d = await res.json();
        setHosasNotice(d.detail || `Bound Button ${detail.button}`);
        await onSaveConfig({});
      } catch {
        setHosasNotice("Failed to bind HOSAS button.");
      }
    };
    window.addEventListener("aether-hosas-button", onHosas);
    return () => window.removeEventListener("aether-hosas-button", onHosas);
  }, [hosasListening]);

  const loadMemories = async (q?: string) => {
    const url = q ? `/api/memories?q=${encodeURIComponent(q)}` : "/api/memories";
    const res = await fetch(url);
    if (res.ok) {
      const data = await res.json();
      setMemories(data.items || []);
    }
  };

  const loadReceipts = async () => {
    const res = await fetch("/api/actions");
    if (res.ok) {
      const data = await res.json();
      setReceipts(data.receipts || []);
    }
  };

  const loadLobby = async () => {
    try {
      const res = await fetch("/api/lobby/status?reveal=true");
      if (res.ok) {
        const d = await res.json();
        setLobby(d);
        if (d.relay_url) setRelayUrl(d.relay_url);
      }
    } catch {
      // ignore
    }
  };

  const loadApiDoc = async () => {
    try {
      const res = await fetch("/api/docs/reference");
      if (res.ok) setApiDoc(await res.json());
    } catch {
      // ignore
    }
  };

  const loadClock = async () => {
    try {
      const res = await fetch("/api/clock");
      if (res.ok) {
        const d = await res.json();
        if (d.clock) setClockInfo(d.clock);
      }
    } catch {
      // ignore
    }
  };

  const setClockMode = async (mode: "system" | "utc") => {
    const res = await fetch("/api/clock", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ mode }),
    });
    if (res.ok) {
      const d = await res.json();
      if (d.clock) setClockInfo(d.clock);
      setClockNotice(d.receipt?.reason || `Internal clock switched to ${mode.toUpperCase()}.`);
      window.setTimeout(() => setClockNotice(null), 3000);
    }
  };

  const triggerTestFollowup = async () => {
    const res = await fetch("/api/followup/test", { method: "POST" });
    if (res.ok) {
      setClockNotice("Triggered 1-hour-old Steve hull-critical follow-up — listen to AETHER!");
      window.setTimeout(() => setClockNotice(null), 4000);
    }
  };

  const toggleQuantaniumTimer = async (start: boolean) => {
    const res = await fetch("/api/timers", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: start ? "start_quantanium" : "stop_quantanium", scu: 32 }),
    });
    if (res.ok) {
      const d = await res.json();
      setClockNotice(d.receipt?.reason || "Updated Quantanium timer.");
      await onSaveConfig({});
      window.setTimeout(() => setClockNotice(null), 3500);
    }
  };

  const applyPersonaSliders = async (patch: Record<string, unknown>) => {
    const res = await fetch("/api/persona/sliders", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch),
    });
    if (res.ok) {
      const d = await res.json();
      if (d.persona) setPersonaDraft(d.persona);
      await onSaveConfig({});
    }
  };

  useEffect(() => {
    if (tab === "rag") loadMemories(ragQuery || undefined);
    if (tab === "receipts") loadReceipts();
    if (tab === "systems") {
      loadLobby();
      loadClock();
      fetch("/api/p2p/status?reveal=true")
        .then((r) => (r.ok ? r.json() : null))
        .then((d) => {
          if (d) setP2pState(d);
        })
        .catch(() => undefined);
    }
    if (tab === "config") {
      fetch("/api/updater/status")
        .then((r) => (r.ok ? r.json() : null))
        .then((d) => {
          if (d) setUpdaterState(d);
        })
        .catch(() => undefined);
      fetch("/api/vision/monitors")
        .then((r) => (r.ok ? r.json() : null))
        .then((d) => {
          if (d?.monitors) setVisionMonitors(d.monitors);
        })
        .catch(() => undefined);
    }
    if (tab === "tactical") {
      void loadLogbook();
      void loadKeybindProfile();
      void loadKosAndCrew();
      void loadFixer();
      void loadRefineryJobs();
      void loadCombatEvents();
    }
    if (tab === "api") loadApiDoc();
  }, [tab, refreshTick]);

  const runRouteCalc = async (plotOnHolo = false) => {
    const params = new URLSearchParams({
      origin: routeOrigin,
      destination: routeDest,
      drive_size: routeDrive,
      plot_on_holo: plotOnHolo ? "true" : "false",
    });
    const res = await fetch(`/api/tactical/route?${params.toString()}`);
    if (res.ok) {
      const data = await res.json();
      setRouteResult(data);
      if (plotOnHolo && data.holo_route) {
        onPlotRouteOnHolo(data.holo_route);
      }
    }
  };

  const runMiningCalc = async () => {
    const res = await fetch("/api/tactical/mining", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        ore_name: mineOre,
        mass: Number(mineMass),
        resistance_pct: Number(mineRes),
        instability: 6.2,
        composition_pct: Number(mineComp),
        ship_type: mineShip,
      }),
    });
    if (res.ok) setMineResult(await res.json());
  };

  const runCombatCalc = async (enemy = combatEnemy) => {
    const res = await fetch(`/api/tactical/combat?enemy_ship=${encodeURIComponent(enemy)}`);
    if (res.ok) setCombatResult(await res.json());
  };

  const loadLogbook = async () => {
    const res = await fetch("/api/logbook");
    if (res.ok) setLogbook(await res.json());
  };

  const addLogbookEntry = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!logSum.trim()) return;
    const res = await fetch("/api/logbook", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        category: logCat,
        summary: logSum.trim(),
        auec_delta: parseInt(logDelta || "0", 10) || 0,
      }),
    });
    if (res.ok) {
      const d = await res.json();
      setLogbook(d.summary);
      setLogSum("");
    }
  };

  const loadKeybindProfile = async () => {
    const res = await fetch("/api/keybinds/profile");
    if (res.ok) setKeybindProfile(await res.json());
  };

  const loadKosAndCrew = async () => {
    const res = await fetch("/api/kos");
    if (res.ok) {
      const d = await res.json();
      setKosItems(d.items || []);
      const crew = d.aboard_crew || [];
      setAboardCrew(crew);
      if (crew.length > 0 && !splitHandlesInput.trim()) {
        setSplitHandlesInput(crew.join(", "));
      }
    }
    if (config?.timers && (config.timers as any).asop_claims) {
      setAsopClaims((config.timers as any).asop_claims);
    }
  };

  const loadRefineryJobs = async () => {
    const res = await fetch("/api/refinery");
    if (res.ok) {
      const d = await res.json();
      setRefineryJobs(d.jobs || []);
      setRefineryTotalScu(Number(d.total_scu || 0));
    }
  };

  const addRefineryJobUi = async (e: React.FormEvent) => {
    e.preventDefault();
    const scu = Number(refScuInput);
    const mins = Number(refMinsInput || "45");
    if (!Number.isFinite(scu) || scu <= 0) {
      setRefineryNotice("Enter cargo SCU (> 0) to log a work order.");
      return;
    }
    setRefineryNotice(null);
    const res = await fetch("/api/refinery", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        station: refStation,
        ore_name: refOre,
        method: refMethod,
        scu,
        duration_minutes: Number.isFinite(mins) && mins > 0 ? mins : 45,
      }),
    });
    const d = await res.json();
    if (res.ok && d.ok) {
      setRefineryJobs(d.jobs || []);
      setRefineryTotalScu(Number(d.total_scu || 0));
      setRefScuInput("");
      setRefMinsInput("");
      setRefineryNotice(`Logged ${scu} SCU ${refOre} at ${refStation}.`);
    } else {
      setRefineryNotice(d.detail || "Could not log refinery work order.");
    }
  };

  const removeRefineryJobUi = async (id: string) => {
    const res = await fetch("/api/refinery/remove", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id }),
    });
    if (res.ok) {
      const d = await res.json();
      setRefineryJobs(d.jobs || []);
      setRefineryTotalScu(Number(d.total_scu || 0));
    }
  };

  const loadCombatEvents = async () => {
    const res = await fetch("/api/gamelog/status");
    if (res.ok) {
      const d = await res.json();
      setCombatEvents(Array.isArray(d.recent_combat_events) ? d.recent_combat_events : []);
    }
  };

  const markKillerKosAndBroadcast = async (handle: string, zone?: string) => {
    if (!handle.trim()) return;
    const res = await fetch("/api/kos", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        handle: handle.trim(),
        reason: zone ? `Combat Autopsy @ ${zone}` : "Hostile combatant",
        threat_level: "KOS",
        last_zone: zone || "",
        broadcast_party: true,
      }),
    });
    if (res.ok) {
      const d = await res.json();
      setKosItems(d.items || []);
    }
  };

  const submitKosEntry = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!kosHandle.trim()) return;
    const res = await fetch("/api/kos", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        handle: kosHandle.trim(),
        reason: kosReason.trim() || "Marked KOS",
        threat_level: kosThreat,
        broadcast_party: true,
      }),
    });
    if (res.ok) {
      const d = await res.json();
      setKosItems(d.items || []);
      setKosHandle("");
    }
  };

  const removeKosEntry = async (handle: string) => {
    const res = await fetch("/api/kos/remove", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ handle }),
    });
    if (res.ok) {
      const d = await res.json();
      setKosItems(d.items || []);
    }
  };

  const loadFixer = async () => {
    const res = await fetch("/api/fixer");
    if (res.ok) {
      const d = await res.json();
      setFixerOp(d.op || null);
    }
  };

  const triggerFixerAction = async (action: "generate" | "advance" | "clear") => {
    const res = await fetch("/api/fixer", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action, style: fixerStyle }),
    });
    if (res.ok) {
      const d = await res.json();
      const fx = d.fixer || d;
      setFixerOp(fx.op || null);
      if (action === "generate" && fx.op?.holo_route) {
        onPlotRouteOnHolo(fx.op.holo_route);
      }
    }
  };

  const runCrewSplit = async () => {
    const handles = splitHandlesInput
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const res = await fetch("/api/crew/split", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        gross_revenue_auec: Number(splitGross) || 0,
        upfront_cost_auec: Number(splitCost) || 0,
        crew_handles: handles,
      }),
    });
    if (res.ok) setSplitResult(await res.json());
  };

  const runKlescherCalc = async () => {
    const res = await fetch("/api/klescher/calc", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        sentence_hours: Number(klescherHours) || 0,
        sentence_minutes: Number(klescherMins) || 0,
        current_merits: 0,
      }),
    });
    if (res.ok) setKlescherResult(await res.json());
  };

  const startAsopClaimUi = async (expedited: boolean) => {
    const res = await fetch("/api/timers/asop", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "start", ship_name: asopShip, expedited }),
    });
    if (res.ok) {
      const d = await res.json();
      setAsopClaims(d.asop_claims || d.claims || []);
    }
  };

  const runMacroUi = async (macro: string) => {
    const res = await fetch("/api/macros/execute", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ macro }),
    });
    if (res.ok) {
      const d = await res.json();
      setMacroNotice(d.spoken || `Executed ${macro}`);
      window.setTimeout(() => setMacroNotice(""), 4500);
    }
  };

  const runQuantumRadioUi = async (mode: "trivia" | "lore") => {
    const res = await fetch("/api/radio/next", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ mode }),
    });
    if (res.ok) {
      const d = await res.json();
      setRadioLine(d.spoken || "");
    }
  };

  const createEncryptedLobby = async () => {
    const res = await fetch("/api/lobby/create", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ relay_url: relayUrl.trim() || null }),
    });
    if (res.ok) {
      const d = await res.json();
      setLobby(d);
      setLobbyNotice("Encrypted squad lobby active — share your invite code with your buddy!");
    }
  };

  const joinEncryptedLobby = async () => {
    if (!joinCode.trim()) return;
    const res = await fetch("/api/lobby/join", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ invite_code: joinCode.trim(), relay_url: relayUrl.trim() || null }),
    });
    if (res.ok) {
      const d = await res.json();
      if (d.error) {
        setLobbyNotice(d.error);
      } else {
        setLobby(d);
        setJoinCode("");
        setLobbyNotice("Joined encrypted squad lobby — syncing game states only (zero chat).");
      }
    }
  };

  const leaveEncryptedLobby = async () => {
    const res = await fetch("/api/lobby/leave", { method: "POST" });
    if (res.ok) {
      setLobby(await res.json());
      setLobbyNotice("Disconnected from encrypted squad lobby and wiped local session key.");
    }
  };

  const addMemory = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newMem.trim()) return;
    await fetch("/api/memories", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ content: newMem.trim(), domain: "episodic", truth_class: "user_claim" }),
    });
    setNewMem("");
    loadMemories(ragQuery || undefined);
  };

  const applyConfig = async () => {
    const chosenOpenRouterModel = openRouterCustomModel.trim() || openRouterModel;
    const patch: Record<string, unknown> = {
      llm_provider: provider,
      player2_base_url: player2Url,
      player2_game_key: player2ModId.trim(),
      player2_model: player2Model,
      openrouter_model: chosenOpenRouterModel,
      tts_provider: ttsProvider,
      elevenlabs_voice_id: voiceId,
      elevenlabs_model_id: elevenModelId,
      spotify_client_id: spotifyClientId.trim(),
      telemetry_mode: telemetryMode,
      star_citizen_exe_path: scExePath.trim(),
      wake_word_enabled: wakeWordEnabled,
      barge_in_enabled: bargeInEnabled,
      barge_in_hold_ms: bargeInHoldMs,
      barge_in_sensitivity_pct: bargeInSensitivityPct,
      wake_followup_sec: wakeFollowupSec,
      jev_enabled: jevEnabled,
      jev_model: jevModel.trim() || "typesafe/jev-1.14",
    };
    if (openRouterKey.trim()) patch.openrouter_api_key = openRouterKey.trim();
    if (elevenKey.trim()) patch.elevenlabs_api_key = elevenKey.trim();
    if (grpcPassphrase.trim()) patch.grpc_passphrase = grpcPassphrase.trim();

    await onSaveConfig(patch);
    setOpenRouterKey("");
    setElevenKey("");
    setGrpcPassphrase("");
    setOpenRouterCustomModel("");
    await onRefreshVoices(ttsProvider);
    setSaveNotice("Configuration saved locally!");
    window.setTimeout(() => setSaveNotice(null), 2600);
  };

  const clearGrpcPassphrase = async () => {
    await onSaveConfig({ clear_grpc_passphrase: true });
    setGrpcPassphrase("");
    setGrpcActionTestNote("Cleared stored 5.0 telemetry passphrase.");
  };

  const testSc50Actions = async () => {
    setGrpcTesting(true);
    setGrpcActionTestNote(null);
    try {
      const res = await fetch("/api/grpc/actions");
      const data = await res.json();
      if (data.ok) {
        setGrpcActionTestNote(
          `5.0 AUTH OK — ${data.count} triggerable in-game actions ready (e.g. ${(data.actions || []).slice(0, 3).map((a: any) => a.action_name).join(", ") || "ready"}).`
        );
      } else {
        setGrpcActionTestNote(`${data.auth_status || "OFFLINE"}: ${data.error || "Unable to reach Star Citizen 5.0 telemetry on 127.0.0.1:2942."}`);
      }
    } catch {
      setGrpcActionTestNote("Failed to probe /api/grpc/actions.");
    } finally {
      setGrpcTesting(false);
    }
  };

  const connectSpotifyOAuth = async () => {
    if (spotifyClientId.trim()) {
      await onSaveConfig({ spotify_client_id: spotifyClientId.trim() });
    }
    const res = await fetch("/api/spotify/auth/start");
    const data = await res.json();
    if (data.ok && data.auth_url) {
      window.open(data.auth_url, "_blank", "noopener,noreferrer");
      setSpotifyNotice("Opened Spotify OAuth login tab. Complete sign-in, then refresh Config.");
    } else {
      setSpotifyNotice(data.error || "Enter a Spotify Client ID first.");
    }
  };

  const runSpotifyQuick = async (command: string, query = "") => {
    const res = await fetch("/api/spotify/action", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ command, query }),
    });
    if (res.ok) {
      const rcpt = await res.json();
      setSpotifyNotice(rcpt.reason);
    }
  };

  const barClass = (pct: number) => (pct < 30 ? "crit" : pct < 60 ? "warn" : "");
  const hb = heartbeat || config?.player2_status?.heartbeat || null;

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
      <div className="tabs">
        <button className={`tab-btn ${tab === "config" ? "active" : ""}`} onClick={() => setTab("config")}>
          Config
        </button>
        <button className={`tab-btn ${tab === "persona" ? "active" : ""}`} onClick={() => setTab("persona")}>
          Persona
        </button>
        <button className={`tab-btn ${tab === "tactical" ? "active" : ""}`} onClick={() => setTab("tactical")}>
          Tactical &amp; Log
        </button>
        <button className={`tab-btn ${tab === "systems" ? "active" : ""}`} onClick={() => setTab("systems")}>
          Ship &amp; Sim
        </button>
        <button className={`tab-btn ${tab === "rag" ? "active" : ""}`} onClick={() => setTab("rag")}>
          Auto-RAG Memory
        </button>
        <button className={`tab-btn ${tab === "receipts" ? "active" : ""}`} onClick={() => setTab("receipts")}>
          Receipts
        </button>
        <button className={`tab-btn ${tab === "api" ? "active" : ""}`} onClick={() => setTab("api")}>
          API Docs
        </button>
      </div>

      <div className="modal-body" ref={bodyRef}>
        {tab === "systems" && (
          <>
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  Power Distribution ({ship.power_state?.preset || ship.power_allocation || "BALANCED"})
                </div>
                {onOpenPower && (
                  <button className="btn active" style={{ fontSize: 10.5, padding: "3px 8px" }} onClick={onOpenPower}>
                    <Zap size={11} /> Full Power MFD
                  </button>
                )}
              </div>
              {[
                ["Weapons", ship.power_state?.master_on === false || ship.power_state?.weapons_on === false ? 0 : (ship.power_state?.weapons_pct ?? 33), ship.power_state?.weapons_pips ?? 4],
                ["Thrusters", ship.power_state?.master_on === false || ship.power_state?.thrusters_on === false ? 0 : (ship.power_state?.thrusters_pct ?? 34), ship.power_state?.thrusters_pips ?? 4],
                ["Shields", ship.power_state?.master_on === false || ship.power_state?.shields_on === false ? 0 : (ship.power_state?.shields_pct ?? 33), ship.power_state?.shields_pips ?? 4],
              ].map(([label, pct, pips]) => (
                <div key={String(label)} className="bar-wrap">
                  <div className="bar-label">
                    <span>{label}</span>
                    <span>{Number(pct)}% ({Number(pips)}/8 pips)</span>
                  </div>
                  <div className="bar-track">
                    <div className="bar-fill" style={{ width: `${Number(pct)}%` }} />
                  </div>
                </div>
              ))}
              <div style={{ fontSize: 10.5, color: "#7ea3c4", marginTop: 4 }}>
                Reactor: {ship.power_state?.master_on === false ? "OFFLINE" : `${ship.power_state?.throttle_pct ?? 100}%`} · Shield Bias: {ship.power_state?.shield_bias || "BALANCED"}
              </div>
            </div>

            <div className="card">
              <div className="card-title">Shields &amp; Vitals (17 Hz)</div>
              {[
                ["Front Shield", ship.shields.front],
                ["Back Shield", ship.shields.back],
                ["Left Shield", ship.shields.left],
                ["Right Shield", ship.shields.right],
                ["Hydrogen Fuel", ship.hydrogen_fuel_pct],
                ["Suit Oxygen", ship.vitals.oxygen_pct],
              ].map(([label, val]) => (
                <div key={String(label)} className="bar-wrap">
                  <div className="bar-label">
                    <span>{label}</span>
                    <span>{Number(val).toFixed(0)}%</span>
                  </div>
                  <div className="bar-track">
                    <div className={`bar-fill ${barClass(Number(val))}`} style={{ width: `${Number(val)}%` }} />
                  </div>
                </div>
              ))}
              <div style={{ fontSize: 11, color: "#7ea3c4", marginTop: 6 }}>
                Heart Rate: {Number(ship?.vitals?.heart_rate_bpm ?? 72).toFixed(0)} BPM · Seat: {ship?.vitals?.locomotion || "PILOT_SEAT"}
              </div>
            </div>

            <div className="card">
              <div className="card-title">TriggerGameActions (Manual / Test)</div>
              <div className="toggle-grid">
                <button
                  className={`btn ${ship.landing_gear_down ? "active" : ""}`}
                  onClick={() => onExecuteAction("toggle_landing_gear")}
                >
                  GEAR: {ship.landing_gear_down ? "DOWN" : "UP"}
                </button>
                <button
                  className={`btn ${ship.doors_open ? "active" : ""}`}
                  onClick={() => onExecuteAction("toggle_doors")}
                >
                  DOORS: {ship.doors_open ? "OPEN" : "SEALED"}
                </button>
                <button
                  className={`btn ${ship.vtol_enabled ? "active" : ""}`}
                  onClick={() => onExecuteAction("toggle_vtol")}
                >
                  VTOL: {ship.vtol_enabled ? "ON" : "OFF"}
                </button>
                <button
                  className={`btn ${ship.exterior_lights_on ? "active" : ""}`}
                  onClick={() => onExecuteAction("toggle_lights")}
                >
                  LIGHTS: {ship.exterior_lights_on ? "ON" : "OFF"}
                </button>
                <button
                  className={`btn ${ship.master_mode === "SCM" ? "active" : ""}`}
                  onClick={() => onExecuteAction("set_master_mode_scm")}
                >
                  MODE: SCM
                </button>
                <button
                  className={`btn ${ship.master_mode === "NAV" ? "active" : ""}`}
                  onClick={() => onExecuteAction("set_master_mode_nav")}
                >
                  MODE: NAV
                </button>
                <button
                  className={`btn ${ship.power_allocation === "SHIELDS" ? "active" : ""}`}
                  onClick={() => onExecuteAction("power_focus_shields")}
                >
                  PWR: SHIELDS
                </button>
                <button
                  className={`btn ${ship.power_allocation === "WEAPONS" ? "active" : ""}`}
                  onClick={() => onExecuteAction("power_focus_weapons")}
                >
                  PWR: WEAPONS
                </button>
                <button
                  className={`btn ${ship.power_allocation === "THRUSTERS" ? "active" : ""}`}
                  onClick={() => onExecuteAction("power_focus_thrusters")}
                >
                  PWR: THRUST
                </button>
                <button className="btn" onClick={() => onExecuteAction("equalize_shields")}>
                  EQUALIZE SHD
                </button>
                <button className="btn amber" onClick={() => onExecuteAction("launch_decoy")}>
                  DECOY ({ship.decoy_count ?? 48})
                </button>
                <button className="btn amber" onClick={() => onExecuteAction("launch_noise")}>
                  NOISE ({ship.noise_count ?? 24})
                </button>
                <button
                  className={`btn ${ship.mining_mode ? "active" : ""}`}
                  onClick={() => onExecuteAction("toggle_mining_mode")}
                >
                  MINING: {ship.mining_mode ? "ON" : "OFF"}
                </button>
                <button className="btn" onClick={() => onExecuteAction("radar_ping")}>
                  RADAR PING
                </button>
                <button className="btn danger" onClick={() => onExecuteAction("self_destruct")}>
                  SELF-DESTRUCT
                </button>
                <button className="btn danger" onClick={() => onExecuteAction("eject")}>
                  EJECT
                </button>
              </div>
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <ShieldCheck size={13} color="#5eead4" /> Encrypted Squad Lobby (Game State Only)
                </div>
                <span style={{ fontSize: 10, fontWeight: 700, color: lobby?.active ? "#5eead4" : "var(--text-muted)" }}>
                  {lobby?.active ? `E2E ACTIVE · ${lobby.peer_count || 0} PEERS` : "OFFLINE"}
                </span>
              </div>
              <div style={{ fontSize: 11, color: "var(--text-muted)", lineHeight: 1.45, marginBottom: 10 }}>
                AES-256-GCM end-to-end encrypted lobby. Shares <strong>only</strong> ship/vital states (shields, hull,
                ammo, health, location, threats) — <strong>zero</strong> chat, voice, or AI prompts ever leave your PC.
              </div>

              {lobby?.active ? (
                <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 8,
                      padding: "8px 10px",
                      borderRadius: 8,
                      background: "rgba(4, 24, 28, 0.72)",
                      border: "1px solid rgba(94, 234, 212, 0.28)",
                    }}
                  >
                    <div>
                      <div style={{ fontSize: 9.5, color: "var(--teal-dim)", letterSpacing: "0.12em" }}>
                        INVITE &amp; ENCRYPTION CODE
                      </div>
                      <div style={{ fontFamily: "Consolas, monospace", fontSize: 14, fontWeight: 700, color: "var(--teal-bright)", letterSpacing: "0.1em" }}>
                        {lobby.invite_code}
                      </div>
                    </div>
                    <button
                      className="btn active"
                      onClick={() => {
                        navigator.clipboard?.writeText(lobby.invite_code);
                        setLobbyNotice("Copied invite code to clipboard!");
                      }}
                    >
                      <Copy size={12} /> Copy
                    </button>
                  </div>
                  <div style={{ fontSize: 10.5, color: "var(--teal-dim)" }}>
                    Relay: <code>{lobby.relay_url}</code> · Sent: {lobby.packets_sent} · Recv: {lobby.packets_received} ·
                    Rejected: {lobby.packets_rejected}
                  </div>
                  {lobby.peers?.length > 0 && (
                    <div style={{ fontSize: 11, color: "var(--text-main)" }}>
                      <Users size={11} style={{ marginRight: 5 }} />
                      Connected: {lobby.peers.map((p: any) => `${p.callsign} (${p.zone})`).join(", ")}
                    </div>
                  )}
                  <button className="btn danger" onClick={leaveEncryptedLobby}>
                    LEAVE LOBBY &amp; WIPE KEY
                  </button>
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                  <div className="field-group" style={{ marginBottom: 2 }}>
                    <label>Lobby Relay Endpoint (LAN, Tailscale, or Tunnel URL)</label>
                    <input
                      className="text-input"
                      value={relayUrl}
                      onChange={(e) => setRelayUrl(e.target.value)}
                      placeholder="ws://127.0.0.1:8785 or wss://your-relay.example.com"
                    />
                  </div>
                  <button className="btn active" style={{ justifyContent: "center" }} onClick={createEncryptedLobby}>
                    CREATE ENCRYPTED LOBBY (GENERATE CODE)
                  </button>
                  <div style={{ display: "flex", gap: 6 }}>
                    <input
                      className="text-input"
                      value={joinCode}
                      onChange={(e) => setJoinCode(e.target.value)}
                      placeholder="Paste buddy's AETHER-XXXX-XXXX-XXXX code..."
                    />
                    <button className="btn" onClick={joinEncryptedLobby}>
                      JOIN
                    </button>
                  </div>
                </div>
              )}
              {lobbyNotice && <div style={{ fontSize: 11, color: "#6ee7b7", marginTop: 8 }}>{lobbyNotice}</div>}
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>Direct UDP P2P Encrypted Squad Mesh &amp; WASAPI Mic</div>
                <span style={{ fontSize: 10, fontWeight: 700, color: p2pState?.active ? "#6ee7b7" : "#94a3b8" }}>
                  {p2pState?.active ? `MESH LIVE (${p2pState?.peer_count || 0} PEERS)` : "UDP STANDBY"}
                </span>
              </div>
              {p2pState?.active ? (
                <div style={{ display: "flex", flexDirection: "column", gap: 6, marginBottom: 8 }}>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6, padding: "6px 8px", borderRadius: 6, background: "rgba(4,24,28,0.7)", border: "1px solid rgba(94,234,212,0.25)" }}>
                    <code style={{ fontSize: 10.5, color: "#5eead4", wordBreak: "break-all" }}>
                      {p2pState.p2p_invite_token || p2pState.local_addr}
                    </code>
                    <button
                      className="btn active"
                      onClick={() => {
                        const tok = p2pState.p2p_invite_token || p2pState.local_addr;
                        navigator.clipboard?.writeText(tok);
                        setP2pNotice("Copied P2P UDP token!");
                      }}
                    >
                      <Copy size={11} /> Copy
                    </button>
                  </div>
                  <div style={{ fontSize: 10, color: "var(--teal-dim)" }}>
                    UDP: <code>{p2pState.local_addr}</code> · Tx: {p2pState.packets_sent || 0} · Rx: {p2pState.packets_received || 0} · Reject: {(p2pState.auth_rejections || 0) + (p2pState.replay_rejections || 0)} · Drop: {p2pState.rate_drop_count || 0}
                  </div>
                  {Array.isArray(p2pState.peers) && p2pState.peers.length > 0 && (
                    <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                      {p2pState.peers.map((peer: any) => (
                        <div
                          key={peer.addr}
                          style={{
                            display: "flex",
                            justifyContent: "space-between",
                            fontSize: 10,
                            padding: "4px 8px",
                            borderRadius: 6,
                            background: "rgba(4, 24, 28, 0.5)",
                            border: "1px solid rgba(94, 234, 212, 0.16)",
                          }}
                        >
                          <span style={{ color: "#5eead4", fontWeight: 600 }}>
                            {peer.callsign || "PEER"} · {peer.ship_name || "Handshaking"} ({peer.planet || "Stanton"})
                          </span>
                          <span style={{ color: "var(--text-muted)", fontFamily: "Consolas, monospace" }}>
                            {peer.addr} · {peer.packets_rx || 0} pkt
                          </span>
                        </div>
                      ))}
                    </div>
                  )}
                  <div style={{ display: "flex", gap: 6 }}>
                    <input
                      className="text-input"
                      value={p2pPeerInput}
                      onChange={(e) => setP2pPeerInput(e.target.value)}
                      placeholder="Add peer IP:Port or AETHER-P2P:..."
                    />
                    <button
                      className="btn"
                      onClick={async () => {
                        const res = await fetch("/api/p2p/add-peer", {
                          method: "POST",
                          headers: { "Content-Type": "application/json" },
                          body: JSON.stringify({ peer: p2pPeerInput }),
                        });
                        const d = await res.json();
                        setP2pState(d.ok ? d : p2pState);
                        setP2pNotice(d.ok ? `Added UDP peer ${d.added_peer}` : (d.detail || "Failed to add peer"));
                      }}
                    >
                      ADD PEER
                    </button>
                    <button
                      className="btn danger"
                      onClick={async () => {
                        await fetch("/api/p2p/stop", { method: "POST" });
                        setP2pState({ active: false });
                        setP2pNotice("Stopped direct P2P UDP socket.");
                      }}
                    >
                      STOP
                    </button>
                  </div>
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 6, marginBottom: 8 }}>
                  <div style={{ display: "flex", gap: 6 }}>
                    <input
                      className="text-input"
                      value={p2pInviteInput}
                      onChange={(e) => setP2pInviteInput(e.target.value)}
                      placeholder="Optional: paste AETHER-P2P:... token to join peer"
                    />
                    <button
                      className="btn active"
                      onClick={async () => {
                        const res = await fetch("/api/p2p/start", {
                          method: "POST",
                          headers: { "Content-Type": "application/json" },
                          body: JSON.stringify({ invite_or_token: p2pInviteInput || undefined }),
                        });
                        const d = await res.json();
                        if (d.ok) setP2pState(d);
                        setP2pNotice(d.ok ? `P2P UDP active on ${d.local_addr}` : (d.detail || "P2P failed"));
                      }}
                    >
                      {p2pInviteInput.trim() ? "JOIN P2P" : "START P2P"}
                    </button>
                  </div>
                </div>
              )}
              <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
                <button
                  className="btn"
                  onClick={async () => {
                    const res = await fetch("/api/audio/mic/probe", {
                      method: "POST",
                      headers: { "Content-Type": "application/json" },
                      body: JSON.stringify({ duration_ms: 250 }),
                    });
                    setMicProbe(await res.json());
                  }}
                >
                  PROBE NATIVE WASAPI MIC (250ms)
                </button>
                {micProbe && (
                  <span style={{ fontSize: 10.5, color: micProbe.ok ? "#6ee7b7" : "#fbbf24" }}>
                    {micProbe.ok
                      ? `${micProbe.sample_rate}Hz · ${micProbe.rms_db} dBFS · Speech: ${micProbe.speech_detected ? "YES" : "QUIET"}`
                      : micProbe.detail}
                  </span>
                )}
              </div>
              {p2pNotice && <div style={{ fontSize: 10.5, color: "#6ee7b7", marginTop: 6 }}>{p2pNotice}</div>}
            </div>

            <div className="card">
              <div className="card-title">Proactive Awareness &amp; Threat Scenarios (Demo)</div>
              <div className="toggle-grid">
                <button className="btn danger" onClick={() => onTriggerScenario("incoming_missile")}>
                  INCOMING MISSILE
                </button>
                <button className="btn amber" onClick={() => onTriggerScenario("radar_lock")}>
                  RADAR LOCK
                </button>
                <button className="btn active" onClick={() => onTriggerScenario("mining_scan")}>
                  MINING SCAN
                </button>
                <button className="btn danger" onClick={() => onTriggerScenario("mining_overcharge")}>
                  MINING OVERCHARGE
                </button>
                <button className="btn amber" onClick={() => onTriggerScenario("enemy_radar")}>
                  ENEMY RADAR
                </button>
                <button className="btn active" onClick={() => onTriggerScenario("incoming_call")}>
                  INCOMING CALL
                </button>
                <button className="btn danger" onClick={() => onTriggerScenario("ally_critical")}>
                  BUDDY CRITICAL
                </button>
                <button className="btn" onClick={triggerTestFollowup}>
                  FOLLOW-UP (1H)
                </button>
                <button className="btn danger" onClick={() => onTriggerScenario("combat_ambush")}>
                  PIRATE AMBUSH
                </button>
                <button className="btn amber" onClick={() => onTriggerScenario("low_fuel")}>
                  LOW H2 FUEL
                </button>
                <button className="btn active" onClick={() => onTriggerScenario("all_clear")}>
                  ALL CLEAR
                </button>
              </div>
              {clockNotice && <div style={{ fontSize: 11, color: "#6ee7b7", marginTop: 8 }}>{clockNotice}</div>}
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <Clock size={13} color="#5eead4" /> Internal Clock, Game.log &amp; Quantanium Timer
                </div>
                <span style={{ fontSize: 10, color: "#5eead4", fontFamily: "Consolas, monospace" }}>
                  {clockInfo?.readable || "System Local"}
                </span>
              </div>
              <div style={{ fontSize: 11, color: "var(--text-muted)", lineHeight: 1.45, marginBottom: 8 }}>
                Internal clock ({clockInfo?.label || "System Local"}) · Locked Codex:{" "}
                <strong style={{ color: "#5eead4" }}>{config?.codex_count ?? 0}</strong> entries ·{" "}
                {config?.gamelog?.available ? (
                  <>
                    Live <code>Game.log</code>:{" "}
                    <strong style={{ color: "#6ee7b7" }}>
                      {config.gamelog.pilot_handle || "Linked"}
                      {config.gamelog.detected_ship ? ` · ${config.gamelog.detected_ship}` : ""}
                      {config.gamelog.detected_zone ? ` @ ${config.gamelog.detected_zone}` : ""}
                    </strong>
                  </>
                ) : (
                  <span>Game.log standby</span>
                )}
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginBottom: 8 }}>
                <button
                  className={`btn ${clockInfo?.mode === "system" ? "active" : ""}`}
                  onClick={() => setClockMode("system")}
                >
                  SYSTEM LOCAL
                </button>
                <button
                  className={`btn ${clockInfo?.mode === "utc" ? "active" : ""}`}
                  onClick={() => setClockMode("utc")}
                >
                  UTC / ZULU (GMT+0)
                </button>
                <button
                  className={`btn ${config?.timers?.quantanium?.active ? "danger" : "amber"}`}
                  onClick={() => toggleQuantaniumTimer(!config?.timers?.quantanium?.active)}
                >
                  {config?.timers?.quantanium?.active
                    ? `STOP QUANTANIUM (${config.timers.quantanium.formatted})`
                    : "START QUANTANIUM (15M)"}
                </button>
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button
                  className={`btn ${config?.keybind_bridge_enabled ? "active" : ""}`}
                  onClick={() => onSaveConfig({ keybind_bridge_enabled: !config?.keybind_bridge_enabled })}
                  title="Send hardware scan codes ONLY when StarCitizen.exe is the active foreground window"
                >
                  SC KEYBIND BRIDGE: {config?.keybind_bridge_enabled ? "ON" : "OFF"}
                </button>
                <button
                  className={`btn ${config?.global_ptt_enabled ? "active" : ""}`}
                  onClick={() => onSaveConfig({ global_ptt_enabled: !config?.global_ptt_enabled })}
                  title="Hold Mouse4 inside fullscreen Star Citizen to Push-to-Talk"
                >
                  GLOBAL MOUSE4 PTT: {config?.global_ptt_enabled ? "ON" : "OFF"}
                </button>
              </div>
            </div>

            <div className="card">
              <div className="card-title">Orb Design Variants, Game Link &amp; Mood</div>
              <div style={{ fontSize: 10.5, color: "var(--teal-dim)", marginBottom: 6, textTransform: "uppercase", letterSpacing: "0.1em" }}>
                3D Orb Design (Active: {config?.orb_style || "dissolved_atoms"})
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginBottom: 12 }}>
                {[
                  { id: "dissolved_atoms", label: "Dissolved Atoms" },
                  { id: "classic_aether", label: "Classic Aether" },
                  { id: "quantum_nebula", label: "Quantum Nebula" },
                  { id: "tars_lattice", label: "TARS Matrix" },
                ].map((v) => (
                  <button
                    key={v.id}
                    className={`btn ${(config?.orb_style || "dissolved_atoms") === v.id ? "active" : ""}`}
                    onClick={() => onSaveConfig({ orb_style: v.id })}
                  >
                    {v.label}
                  </button>
                ))}
              </div>
              <div style={{ fontSize: 11, color: "var(--text-muted)", marginBottom: 8 }}>
                Top-left beacon tracks <code>StarCitizen.exe</code> &amp; game gRPC API (not LLM). Preview slow
                transitions or return to live detection:
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginBottom: 10 }}>
                {(["auto", "red", "yellow", "green"] as const).map((st) => {
                  const isActive =
                    (st === "auto" && !gameLink.override) || (st !== "auto" && gameLink.override === st);
                  return (
                    <button
                      key={st}
                      className={`btn ${isActive ? "active" : ""}`}
                      onClick={() => onPreviewGameLink(st)}
                    >
                      {st === "auto" ? "LIVE .EXE AUTO" : st.toUpperCase()}
                    </button>
                  );
                })}
              </div>
              <div style={{ fontSize: 10.5, color: "var(--teal-dim)", marginBottom: 6, textTransform: "uppercase", letterSpacing: "0.1em" }}>
                Orb Mood Color (Active: {currentMood})
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                {[
                  { id: "CALM", label: "Calm (Teal)" },
                  { id: "HAPPY", label: "Happy (Emerald)" },
                  { id: "PLAYFUL", label: "Playful (Violet)" },
                  { id: "CURIOUS", label: "Curious (Sapphire)" },
                  { id: "FOCUSED", label: "Focused (Amber)" },
                  { id: "ALERT", label: "Alert (Crimson)" },
                  { id: "SOLEMN", label: "Solemn (Indigo)" },
                ].map((m) => (
                  <button
                    key={m.id}
                    className={`btn ${currentMood.toUpperCase() === m.id ? "active" : ""}`}
                    onClick={() => onSetMood(m.id)}
                  >
                    {m.label}
                  </button>
                ))}
              </div>
            </div>
          </>
        )}

        {tab === "rag" && (
          <>
            <div className="card">
              <div className="card-title">Hybrid BM25 + Vector RRF Search</div>
              <div style={{ display: "flex", gap: 6 }}>
                <input
                  className="text-input"
                  placeholder="Semantic or exact search..."
                  value={ragQuery}
                  onChange={(e) => setRagQuery(e.target.value)}
                />
                <button className="btn active" onClick={() => loadMemories(ragQuery || undefined)}>
                  QUERY
                </button>
              </div>
            </div>

            <form className="card" onSubmit={addMemory}>
              <div className="card-title">Store Memory (Injection Sanitized)</div>
              <div style={{ display: "flex", gap: 6 }}>
                <input
                  className="text-input"
                  placeholder="Add fact, joke, or test [RECEIPT: fake]..."
                  value={newMem}
                  onChange={(e) => setNewMem(e.target.value)}
                />
                <button className="btn active" type="submit">
                  SAVE
                </button>
              </div>
            </form>

            {memories.map((m) => (
              <div key={m.id} className="card">
                <div style={{ display: "flex", justifyContent: "space-between", fontSize: 10, color: "#22d3ee" }}>
                  <span>
                    {m.domain.toUpperCase()} · {m.truth_class}
                  </span>
                  {m.rrf_score !== undefined && <span>RRF {Number(m.rrf_score ?? 0).toFixed(4)}</span>}
                </div>
                <div style={{ marginTop: 4, lineHeight: 1.4 }}>{m.content}</div>
                <div style={{ fontSize: 10, color: "#7ea3c4", marginTop: 4 }}>Source: {m.provenance}</div>
              </div>
            ))}
          </>
        )}

        {tab === "receipts" && (
          <>
            <div className="card">
              <div className="card-title">Transition Authority Ledger</div>
              <div style={{ fontSize: 11, color: "#7ea3c4" }}>
                Truthful execution receipts recorded in SQLite. Unconfirmed or rejected actions are never reported as
                completed.
              </div>
            </div>
            {receipts.length === 0 && <div className="card">No action receipts recorded yet.</div>}
            {receipts.map((r) => (
              <div key={r.id} className="card">
                <div style={{ display: "flex", justifyContent: "space-between", fontWeight: 700 }}>
                  <span>{r.action_id}</span>
                  <span
                    style={{
                      color:
                        r.status === "CONFIRMED"
                          ? "#6ee7b7"
                          : r.status === "PENDING_CONFIRMATION"
                            ? "#f59e0b"
                            : "#fca5a5",
                    }}
                  >
                    {r.status}
                  </span>
                </div>
                <div style={{ fontSize: 11.5, marginTop: 4 }}>{r.reason}</div>
                <div style={{ fontSize: 10, color: "#7ea3c4", marginTop: 4 }}>
                  {r.source} · {new Date(r.created_at * 1000).toLocaleTimeString()}
                </div>
              </div>
            ))}
          </>
        )}

        {tab === "persona" && personaDraft && (
          <>
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div>
                  <div className="card-title" style={{ marginBottom: 2 }}>
                    TARS Personality Parameters (0–100%)
                  </div>
                  <div style={{ fontSize: 11, color: "#6ee7b7" }}>
                    Locked Soul: <strong>{personaDraft.archetype || "Rolls automatically on first Calibration"}</strong>
                  </div>
                </div>
                <button
                  className="btn amber"
                  onClick={() => applyPersonaSliders({ reroll_random: true })}
                  title="Roll & lock a brand new random personality archetype"
                >
                  <Sparkles size={12} /> REROLL SOUL
                </button>
              </div>
              {personaDraft.quirk && (
                <div style={{ fontSize: 11, color: "var(--text-muted)", marginBottom: 10 }}>{personaDraft.quirk}</div>
              )}

              {(
                [
                  ["humor_pct", "Humor", personaDraft.humor_pct ?? 75],
                  ["honesty_pct", "Honesty", personaDraft.honesty_pct ?? 95],
                  ["sass_pct", "Sass & Pushback", personaDraft.sass_pct ?? 68],
                  ["skepticism_pct", "Lie Skepticism", personaDraft.skepticism_pct ?? 88],
                  ["verbosity_pct", "Verbosity", personaDraft.verbosity_pct ?? 32],
                  ["loyalty_pct", "Crew Loyalty", personaDraft.loyalty_pct ?? 92],
                ] as Array<[keyof PersonaProfile, string, number]>
              ).map(([field, label, val]) => (
                <div key={String(field)} style={{ marginBottom: 8 }}>
                  <div style={{ display: "flex", justifyContent: "space-between", fontSize: 11, marginBottom: 3 }}>
                    <span style={{ color: "var(--text-main)" }}>{label}</span>
                    <span style={{ color: "var(--teal-bright)", fontFamily: "Consolas, monospace", fontWeight: 700 }}>
                      {val}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={val}
                    style={{ width: "100%", accentColor: "#2dd4bf", cursor: "pointer" }}
                    onChange={(e) => setPersonaDraft({ ...personaDraft, [field]: Number(e.target.value) })}
                    onMouseUp={(e) => applyPersonaSliders({ [field]: Number((e.target as HTMLInputElement).value) })}
                  />
                </div>
              ))}
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 10 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  AI Identity &amp; Custom Rules
                </div>
                <button className="btn amber" onClick={onOpenPersonaInterview}>
                  <Sparkles size={12} /> INTERVIEW SETUP
                </button>
              </div>

            <div className="field-group">
              <label>AI Name (Wake Word: "Hey ...")</label>
              <input
                className="text-input"
                value={personaDraft.ai_name}
                onChange={(e) => setPersonaDraft({ ...personaDraft, ai_name: e.target.value })}
              />
            </div>
            <div className="field-group">
              <label>Your Name / Title (How AI greets you)</label>
              <input
                className="text-input"
                value={personaDraft.pilot_name}
                onChange={(e) => setPersonaDraft({ ...personaDraft, pilot_name: e.target.value })}
              />
            </div>
            <div className="field-group">
              <label>Demeanor &amp; Tone</label>
              <input
                className="text-input"
                value={personaDraft.tone}
                onChange={(e) => setPersonaDraft({ ...personaDraft, tone: e.target.value })}
              />
            </div>
            <div className="field-group">
              <label>Reply Length &amp; Cadence</label>
              <input
                className="text-input"
                value={personaDraft.verbosity}
                onChange={(e) => setPersonaDraft({ ...personaDraft, verbosity: e.target.value })}
              />
            </div>
            <div className="field-group">
              <label>Humor &amp; Banter Style</label>
              <input
                className="text-input"
                value={personaDraft.humor_style}
                onChange={(e) => setPersonaDraft({ ...personaDraft, humor_style: e.target.value })}
              />
            </div>
            <div className="field-group">
              <label>Custom Pilot Rules &amp; Habits</label>
              <input
                className="text-input"
                value={personaDraft.custom_rules}
                onChange={(e) => setPersonaDraft({ ...personaDraft, custom_rules: e.target.value })}
              />
            </div>

            <button
              className="btn active"
              style={{ width: "100%", justifyContent: "center", marginTop: 6 }}
              onClick={() => onSavePersona({ ...personaDraft, calibrated: true, seed_locked: true })}
            >
              SAVE PERSONALITY MATRIX
            </button>
          </div>
          </>
        )}

        {tab === "config" && (
          <>
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  Player2 Link &amp; 60s Heartbeat
                </div>
                <button className="btn" onClick={onPingHeartbeat} title="Send immediate /v1/health heartbeat">
                  <HeartPulse size={12} color="#10b981" /> PING
                </button>
              </div>
              <div style={{ fontSize: 11, lineHeight: 1.55, color: "#cbd5e1" }}>
                <div>
                  API:{" "}
                  <strong style={{ color: config?.player2_status?.api_online ? "#6ee7b7" : "#fca5a5" }}>
                    {config?.player2_status?.api_online
                      ? `ONLINE (v${config.player2_status.client_version})`
                      : "OFFLINE"}
                  </strong>{" "}
                  · Heartbeat:{" "}
                  <strong style={{ color: hb?.last_ok ? "#6ee7b7" : "#f59e0b" }}>
                    #{hb?.count ?? 0} (every 60s)
                  </strong>
                </div>
                <div>Mod ID: {config?.player2_game_key}</div>
                {config?.player2_status?.joules !== null && config?.player2_status?.joules !== undefined && (
                  <div>
                    Account: {config.player2_status.patron_tier} · {config.player2_status.joules} Joules · MCP:{" "}
                    {config.player2_status.mcp_online ? config.player2_status.mcp_server : "OFFLINE"}
                  </div>
                )}
              </div>
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  1. LLM Brain &amp; Parallel JEV Router
                </div>
                <span
                  style={{
                    fontSize: 9.5,
                    fontWeight: 700,
                    padding: "2px 8px",
                    borderRadius: 999,
                    background:
                      jevEnabled && config?.openrouter_api_key_set
                        ? "rgba(16, 185, 129, 0.18)"
                        : "rgba(148, 163, 184, 0.14)",
                    border: `1px solid ${
                      jevEnabled && config?.openrouter_api_key_set
                        ? "rgba(52, 211, 153, 0.45)"
                        : "rgba(148, 163, 184, 0.25)"
                    }`,
                    color: jevEnabled && config?.openrouter_api_key_set ? "#6ee7b7" : "#cbd5e1",
                  }}
                >
                  {provider === "player2" && jevEnabled
                    ? config?.openrouter_api_key_set
                      ? "PLAYER2 + JEV ACTIVE"
                      : "PLAYER2 + JEV (ADD OR KEY)"
                    : provider === "openrouter" && jevEnabled
                      ? "OPENROUTER + JEV ACTIVE"
                      : provider.toUpperCase()}
                </span>
              </div>
              <div className="field-group">
                <label>Spoken LLM Provider (Paired with Parallel JEV Below)</label>
                <select className="select-input" value={provider} onChange={(e) => setProvider(e.target.value)}>
                  <option value="player2">Player2 Local LLM (127.0.0.1:4315)</option>
                  <option value="openrouter">OpenRouter Cloud API</option>
                  <option value="demo">Offline Demo Co-Pilot (Zero Keys)</option>
                </select>
              </div>

              {provider === "player2" && (
                <>
                  <div className="field-group">
                    <label>Player2 Suggested Model (player2-suggested-model)</label>
                    <select
                      className="select-input"
                      value={player2Model}
                      onChange={(e) => setPlayer2Model(e.target.value)}
                    >
                      {llmModels.map((m) => (
                        <option key={m.id || "default"} value={m.id}>
                          {m.name} {m.detail ? `(${m.detail})` : ""}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="field-group">
                    <label>Player2 Mod / Game Client ID</label>
                    <input
                      className="text-input"
                      value={player2ModId}
                      onChange={(e) => setPlayer2ModId(e.target.value)}
                    />
                  </div>
                </>
              )}

              {provider === "openrouter" && (
                <>
                  <div
                    style={{
                      padding: "8px 10px",
                      borderRadius: 8,
                      background: "rgba(4, 24, 28, 0.65)",
                      border: "1px solid rgba(94, 234, 212, 0.2)",
                      marginBottom: 10,
                      fontSize: 11,
                    }}
                  >
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <span>
                        Auth:{" "}
                        <strong style={{ color: openRouterAccount?.connected ? "#6ee7b7" : "#fde68a" }}>
                          {openRouterAccount?.connected
                            ? `CONNECTED (${openRouterAccount.label} · $${openRouterAccount.usage_usd} used)`
                            : config?.openrouter_api_key_set
                              ? "KEY SAVED (DPAPI Encrypted)"
                              : "NOT CONNECTED"}
                        </strong>
                      </span>
                      <button className="btn active" type="button" onClick={startOpenRouterOAuth}>
                        SIGN IN WITH OPENROUTER (OAUTH PKCE)
                      </button>
                    </div>
                  </div>

                  <div className="field-group">
                    <label>
                      Or Paste OpenRouter API Key {config?.openrouter_api_key_set ? "(Encrypted via DPAPI)" : ""}
                    </label>
                    <input
                      className="text-input"
                      type="password"
                      placeholder="sk-or-v1-..."
                      value={openRouterKey}
                      onChange={(e) => setOpenRouterKey(e.target.value)}
                    />
                  </div>

                  <div className="field-group">
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 4 }}>
                      <label style={{ marginBottom: 0 }}>
                        Categorized OpenRouter Catalog ({llmModels.length} of {modelTotalCount} models)
                      </label>
                      <button
                        className="btn"
                        type="button"
                        style={{ padding: "2px 8px", fontSize: 9.5 }}
                        onClick={() => loadModelsForProvider("openrouter", modelTagFilter, modelSearch, true)}
                      >
                        REFRESH CATALOG
                      </button>
                    </div>
                    <div style={{ display: "flex", gap: 4, flexWrap: "wrap", marginBottom: 6 }}>
                      {[
                        ["", "All"],
                        ["voice-copilot", "Voice Co-Pilot"],
                        ["ultra-fast", "Ultra-Fast"],
                        ["tool-calling", "Tool-Calling"],
                        ["frontier", "Frontier"],
                        ["reasoning", "Reasoning"],
                        ["coding", "Coding"],
                        ["roleplay-persona", "Roleplay"],
                        ["budget", "Budget"],
                        ["free", "Free"],
                      ].map(([tid, tlabel]) => (
                        <button
                          key={tid || "all"}
                          type="button"
                          className={`btn ${modelTagFilter === tid ? "active" : ""}`}
                          style={{ padding: "3px 8px", fontSize: 9.5 }}
                          onClick={() => setModelTagFilter(tid)}
                        >
                          {tlabel}
                        </button>
                      ))}
                    </div>
                    <input
                      className="text-input"
                      style={{ marginBottom: 6 }}
                      placeholder="Filter by model name, vendor, or tag (e.g. gemini flash, haiku, deepseek)..."
                      value={modelSearch}
                      onChange={(e) => setModelSearch(e.target.value)}
                    />
                    <select
                      className="select-input"
                      value={openRouterModel}
                      onChange={(e) => setOpenRouterModel(e.target.value)}
                    >
                      {llmModels.map((m) => (
                        <option key={m.id} value={m.id}>
                          {m.name} — {m.price_label || m.id} [{(m.tags || []).slice(0, 3).join(", ")}]
                        </option>
                      ))}
                    </select>
                    {(() => {
                      const activeM = llmModels.find((m) => m.id === openRouterModel);
                      if (!activeM) return null;
                      return (
                        <div style={{ marginTop: 6, display: "flex", gap: 5, flexWrap: "wrap", alignItems: "center" }}>
                          {(activeM.tags || []).map((tg) => (
                            <span
                              key={tg}
                              style={{
                                fontSize: 9.5,
                                padding: "2px 6px",
                                borderRadius: 999,
                                background: tg === "tool-calling" || tg === "voice-copilot" ? "rgba(45, 212, 191, 0.18)" : "rgba(148, 163, 184, 0.14)",
                                border: "1px solid rgba(94, 234, 212, 0.25)",
                                color: "#99f6e4",
                                textTransform: "uppercase",
                                letterSpacing: "0.06em",
                              }}
                            >
                              {tg}
                            </span>
                          ))}
                          <span style={{ fontSize: 10.5, color: "var(--text-muted)" }}>{activeM.price_label}</span>
                        </div>
                      );
                    })()}
                  </div>

                  <div className="field-group">
                    <label>Or Custom OpenRouter Model Slug</label>
                    <input
                      className="text-input"
                      placeholder="e.g. anthropic/claude-sonnet-4"
                      value={openRouterCustomModel}
                      onChange={(e) => setOpenRouterCustomModel(e.target.value)}
                    />
                  </div>
                  <div style={{ fontSize: 10.5, color: "#7aa3a5" }}>
                    <strong>System Safety Gate Active:</strong> Anytime you ask AETHER by voice to switch models, AETHER's
                    system safety gate holds the change at a mandatory confirmation prompt first.
                  </div>
                </>
              )}

              <div
                style={{
                  marginTop: 12,
                  padding: "10px 12px",
                  borderRadius: 10,
                  background: "rgba(6, 28, 34, 0.72)",
                  border: "1px solid rgba(56, 189, 248, 0.28)",
                }}
              >
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                  <label style={{ display: "flex", alignItems: "center", gap: 8, margin: 0, cursor: "pointer", fontSize: 11.5, color: "#e2e8f0" }}>
                    <input
                      type="checkbox"
                      checked={jevEnabled}
                      onChange={(e) => setJevEnabled(e.target.checked)}
                    />
                    <strong>Parallel Jev Intent Router (OpenRouter Decisions)</strong>
                  </label>
                  <button
                    className="btn"
                    type="button"
                    disabled={jevTesting}
                    style={{ fontSize: 10, padding: "3px 9px" }}
                    onClick={async () => {
                      setJevTesting(true);
                      setJevTestNotice(null);
                      try {
                        if (openRouterKey.trim()) {
                          await onSaveConfig({
                            openrouter_api_key: openRouterKey.trim(),
                            jev_enabled: jevEnabled,
                            jev_model: jevModel.trim() || "typesafe/jev-1.14",
                          });
                          setOpenRouterKey("");
                        }
                        const res = await fetch("/api/llm/jev/test", {
                          method: "POST",
                          headers: { "Content-Type": "application/json" },
                          body: JSON.stringify({ utterance: "Hey Aether, show me Everus Harbor" }),
                        });
                        const data = await res.json();
                        if (data.ok && data.decision) {
                          setJevTestNotice(
                            `Jev OK (${data.decision.latency_ms}ms): "${data.decision.intent}" (${Math.round((data.decision.confidence || 0) * 100)}% conf)`
                          );
                        } else {
                          setJevTestNotice(data.error || "Jev test returned no decision.");
                        }
                      } catch {
                        setJevTestNotice("Network error reaching /api/llm/jev/test.");
                      } finally {
                        setJevTesting(false);
                      }
                    }}
                  >
                    {jevTesting ? "TESTING..." : "TEST JEV"}
                  </button>
                </div>
                <div style={{ fontSize: 10.5, color: "var(--text-muted)", marginTop: 4, lineHeight: 1.4 }}>
                  Runs TypeSafe Jev (<code>/api/alpha/decisions</code>) in parallel with Player2 or OpenRouter to lock
                  intent routing (locations, carrier fitment, power, party) without replacing your spoken LLM.
                </div>
                {jevEnabled && (
                  <div style={{ marginTop: 8, display: "grid", gap: 6 }}>
                    <div className="field-group" style={{ marginBottom: 0 }}>
                      <label>Jev Decision Model</label>
                      <input
                        className="text-input"
                        value={jevModel}
                        onChange={(e) => setJevModel(e.target.value)}
                        placeholder="typesafe/jev-1.14 or ~typesafe/jev-latest"
                      />
                    </div>
                    {provider !== "openrouter" && (
                      <div className="field-group" style={{ marginBottom: 0 }}>
                        <label>
                          OpenRouter Key for Parallel Jev{" "}
                          <span style={{ color: config?.openrouter_api_key_set ? "#6ee7b7" : "#fbbf24" }}>
                            ({config?.openrouter_api_key_set ? "KEY SAVED · DPAPI" : "Required for Jev calls"})
                          </span>
                        </label>
                        <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                          <input
                            className="text-input"
                            style={{ flex: 1, minWidth: 180 }}
                            type="password"
                            placeholder={
                              config?.openrouter_api_key_set
                                ? "OpenRouter key saved (DPAPI) — paste to replace"
                                : "sk-or-v1-... (keeps Player2 as spoken LLM)"
                            }
                            value={openRouterKey}
                            onChange={(e) => setOpenRouterKey(e.target.value)}
                          />
                          {openRouterKey.trim() && (
                            <button
                              className="btn active"
                              type="button"
                              onClick={async () => {
                                await onSaveConfig({
                                  llm_provider: provider,
                                  openrouter_api_key: openRouterKey.trim(),
                                  jev_enabled: true,
                                  jev_model: jevModel.trim() || "typesafe/jev-1.14",
                                });
                                setOpenRouterKey("");
                                setJevEnabled(true);
                                setJevTestNotice("Saved OpenRouter key for Parallel JEV (kept Player2 active).");
                              }}
                            >
                              SAVE KEY FOR JEV
                            </button>
                          )}
                          <button className="btn active" type="button" onClick={startOpenRouterOAuth}>
                            OPENROUTER OAUTH
                          </button>
                        </div>
                      </div>
                    )}
                    {config?.jev_diagnostics && (config.jev_diagnostics.total_calls || 0) > 0 && (
                      <div style={{ fontSize: 10, color: "#94a3b8" }}>
                        Telemetry: {config.jev_diagnostics.ok_calls}/{config.jev_diagnostics.total_calls} OK ·
                        ${Number(config.jev_diagnostics.total_cost_usd || 0).toFixed(5)} spent
                        {config.jev_diagnostics.circuit_open
                          ? ` · Circuit breaker OPEN (${config.jev_diagnostics.circuit_cooldown_sec}s cooldown)`
                          : ""}
                        {config.jev_diagnostics.last_decision?.intent
                          ? ` · Last: ${config.jev_diagnostics.last_decision.intent}`
                          : ""}
                      </div>
                    )}
                    {jevTestNotice && (
                      <div style={{ fontSize: 10.5, color: jevTestNotice.startsWith("Jev OK") || jevTestNotice.startsWith("Saved") ? "#6ee7b7" : "#fca5a5" }}>
                        {jevTestNotice}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </div>

            <div className="card">
              <div className="card-title">2. Voice Engine (Own ElevenLabs OR Player2)</div>
              <div className="field-group">
                <label>TTS Provider</label>
                <select className="select-input" value={ttsProvider} onChange={(e) => setTtsProvider(e.target.value)}>
                  <option value="elevenlabs_direct">My Own ElevenLabs Account (Direct API Key)</option>
                  <option value="player2_elevenlabs">ElevenLabs via Player2 (Uses Joules)</option>
                  <option value="windows_native">Windows Native SAPI (Free · Offline · $0)</option>
                  <option value="browser">Browser SpeechSynthesis (Free Fallback)</option>
                </select>
              </div>

              {ttsProvider === "elevenlabs_direct" && (
                <div className="field-group">
                  <div
                    style={{
                      padding: "8px 10px",
                      borderRadius: 8,
                      background: "rgba(4, 24, 28, 0.65)",
                      border: "1px solid rgba(94, 234, 212, 0.2)",
                      marginBottom: 8,
                      fontSize: 11,
                      lineHeight: 1.45,
                    }}
                  >
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap", marginBottom: 4 }}>
                      <span>
                        Account:{" "}
                        <strong style={{ color: elevenAccount?.connected ? "#6ee7b7" : "#fde68a" }}>
                          {elevenAccount?.connected
                            ? `CONNECTED (${elevenAccount.tier} · ${elevenAccount.character_count.toLocaleString()}/${elevenAccount.character_limit.toLocaleString()} chars)`
                            : config?.elevenlabs_api_key_set
                              ? "KEY SAVED (DPAPI Encrypted)"
                              : "AWAITING SCOPED API KEY"}
                        </strong>
                      </span>
                      <button
                        className="btn active"
                        type="button"
                        onClick={() => window.open("https://elevenlabs.io/app/settings/api-keys", "_blank", "noopener,noreferrer")}
                      >
                        GET KEY ON ELEVENLABS
                      </button>
                    </div>
                    <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                      Note: ElevenLabs does not offer third-party OAuth2 user login — direct accounts use a scoped{" "}
                      <code>xi-api-key</code> (encrypted via Windows DPAPI), or pick{" "}
                      <strong>ElevenLabs via Player2</strong> above for zero-key OAuth sign-in.
                    </div>
                  </div>
                  <label>
                    Your ElevenLabs API Key (xi-api-key){" "}
                    {config?.elevenlabs_api_key_set ? "(Saved & DPAPI Encrypted)" : "(Paste Once & Apply)"}
                  </label>
                  <input
                    className="text-input"
                    type="password"
                    placeholder="sk_..."
                    value={elevenKey}
                    onChange={(e) => setElevenKey(e.target.value)}
                  />
                </div>
              )}

              {ttsProvider !== "browser" && (
                <>
                  <div className="field-group">
                    <label>ElevenLabs Model</label>
                    <select
                      className="select-input"
                      value={elevenModelId}
                      onChange={(e) => setElevenModelId(e.target.value)}
                    >
                      <option value="eleven_multilingual_v2">Eleven Multilingual v2 (Highest Fidelity)</option>
                      <option value="eleven_flash_v2_5">Eleven Flash v2.5 (Ultra Low-Latency)</option>
                      <option value="eleven_turbo_v2_5">Eleven Turbo v2.5 (Balanced Speed)</option>
                    </select>
                  </div>
                  <div className="field-group">
                    <label>Voice Profile ({voices.length} loaded)</label>
                    <select className="select-input" value={voiceId} onChange={(e) => setVoiceId(e.target.value)}>
                      {voices.map((v) => (
                        <option key={v.voice_id} value={v.voice_id}>
                          {v.display_name || v.name}
                        </option>
                      ))}
                    </select>
                  </div>
                  {voicesNote && <div style={{ fontSize: 11, color: "#f59e0b", marginBottom: 6 }}>{voicesNote}</div>}
                </>
              )}
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  3. StarCitizen.exe &amp; Game Telemetry API Link
                </div>
                <span
                  style={{
                    fontSize: 10,
                    fontWeight: 700,
                    color:
                      gameLink.state === "green"
                        ? "#5eead4"
                        : gameLink.state === "yellow"
                          ? "#fbbf24"
                          : "#f87171",
                  }}
                >
                  {gameLink.label.toUpperCase()}
                </span>
              </div>
              <div style={{ fontSize: 11, color: "var(--text-muted)", lineHeight: 1.45, marginBottom: 10 }}>
                {gameLink.detail}
                <div style={{ marginTop: 4, fontSize: 10.5, color: "var(--teal-dim)" }}>
                  Process: {gameLink.exe_running ? `RUNNING (PID ${gameLink.exe_pid})` : "NOT RUNNING"} ·{" "}
                  gRPC <code>{gameLink.grpc_target}</code>: {gameLink.api_connected ? "LIVE" : "CLOSED"} ·{" "}
                  5.0 Auth:{" "}
                  <strong
                    style={{
                      color:
                        gameLink.auth_status === "AUTHENTICATED"
                          ? "#5eead4"
                          : gameLink.auth_status === "UNAUTHENTICATED"
                            ? "#fbbf24"
                            : "var(--text-muted)",
                    }}
                  >
                    {gameLink.auth_status || config?.grpc_stream?.auth_status || "OFFLINE"}
                  </strong>
                  {" · "}Frames: {gameLink.frames_received ?? config?.grpc_stream?.frames_received ?? 0}
                  {(gameLink.triggerable_actions_count ?? config?.grpc_stream?.triggerable_actions_count ?? 0) > 0
                    ? ` · Actions: ${gameLink.triggerable_actions_count ?? config?.grpc_stream?.triggerable_actions_count}`
                    : ""}
                </div>
              </div>
              <div className="field-group">
                <label>StarCitizen.exe Path (Auto-detected if blank)</label>
                <input
                  className="text-input"
                  placeholder="C:\Program Files\Roberts Space Industries\StarCitizen\LIVE\Bin64\StarCitizen.exe"
                  value={scExePath}
                  onChange={(e) => setScExePath(e.target.value)}
                />
              </div>
              <div className="field-group">
                <label>
                  Star Citizen 5.0 Telemetry Passphrase{" "}
                  <span style={{ color: config?.grpc_passphrase_set ? "#6ee7b7" : "#94a3b8", fontWeight: 600 }}>
                    {config?.grpc_passphrase_set
                      ? "(Saved & DPAPI Encrypted)"
                      : "(SC Options -> Comms, FOIP, VR & Head Tracking)"}
                  </span>
                </label>
                <div style={{ display: "flex", gap: 6 }}>
                  <input
                    className="text-input"
                    type="password"
                    aria-label="Star Citizen 5.0 Telemetry Passphrase"
                    placeholder={
                      config?.grpc_passphrase_set
                        ? "•••••••••••••••• (Paste new passphrase to replace)"
                        : "Paste Bearer passphrase from SC 5.0 options..."
                    }
                    value={grpcPassphrase}
                    onChange={(e) => setGrpcPassphrase(e.target.value)}
                    style={{ flex: 1 }}
                  />
                  {config?.grpc_passphrase_set && (
                    <button type="button" className="btn" onClick={() => void clearGrpcPassphrase()}>
                      CLEAR
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn"
                    onClick={() => void testSc50Actions()}
                    disabled={grpcTesting}
                    style={{ whiteSpace: "nowrap" }}
                  >
                    {grpcTesting ? "PROBING..." : "TEST 5.0 ACTIONS"}
                  </button>
                </div>
                {grpcActionTestNote && (
                  <div style={{ fontSize: 10.5, color: "#fde68a", marginTop: 4 }}>{grpcActionTestNote}</div>
                )}
              </div>
              <div className="field-group">
                <label style={{ display: "flex", alignItems: "center", gap: 8, cursor: "pointer" }}>
                  <input
                    type="checkbox"
                    checked={wakeWordEnabled}
                    onChange={(e) => setWakeWordEnabled(e.target.checked)}
                  />
                  Hands-Free Voice Wake-Word Gate (Voice only — require "Hey {config?.persona.ai_name || "Aether"}"; typing &amp; PTT always send directly)
                </label>
              </div>
              <div
                style={{
                  padding: "10px 12px",
                  borderRadius: 10,
                  background: "rgba(4, 24, 28, 0.65)",
                  border: "1px solid rgba(94, 234, 212, 0.2)",
                  marginBottom: 10,
                  display: "grid",
                  gap: 8,
                }}
              >
                <label style={{ display: "flex", alignItems: "center", gap: 8, cursor: "pointer", margin: 0, fontSize: 11.5, color: "#e2e8f0" }}>
                  <input
                    type="checkbox"
                    checked={bargeInEnabled}
                    onChange={(e) => setBargeInEnabled(e.target.checked)}
                  />
                  <strong>Voice Barge-In &amp; Instant Interrupt</strong> (speak over {config?.persona.ai_name || "Aether"} or say &ldquo;Shut up / Stop talking&rdquo; to cut speech)
                </label>
                {bargeInEnabled && (
                  <>
                    <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                      <span style={{ fontSize: 10.5, color: "var(--text-muted)", minWidth: 165 }}>
                        Interrupt Hold Duration: <strong style={{ color: "#5eead4" }}>{(bargeInHoldMs / 1000).toFixed(1)}s</strong>
                      </span>
                      <input
                        type="range"
                        aria-label="Interrupt Hold Duration"
                        min={400}
                        max={4000}
                        step={200}
                        value={bargeInHoldMs}
                        onChange={(e) => setBargeInHoldMs(Number(e.target.value))}
                        style={{ flex: 1, accentColor: "#2dd4bf" }}
                      />
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                      <span style={{ fontSize: 10.5, color: "var(--text-muted)", minWidth: 165 }}>
                        Barge-In Sensitivity: <strong style={{ color: "#5eead4" }}>{bargeInSensitivityPct}%</strong>
                      </span>
                      <input
                        type="range"
                        aria-label="Barge-In Sensitivity"
                        min={10}
                        max={95}
                        step={5}
                        value={bargeInSensitivityPct}
                        onChange={(e) => setBargeInSensitivityPct(Number(e.target.value))}
                        style={{ flex: 1, accentColor: "#2dd4bf" }}
                      />
                    </div>
                  </>
                )}
                <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                  <span style={{ fontSize: 10.5, color: "var(--text-muted)", minWidth: 165 }}>
                    Post-Reply Listen Window:{" "}
                    <strong style={{ color: wakeFollowupSec === 0 ? "#fde68a" : "#5eead4" }}>
                      {wakeFollowupSec === 0 ? "0s (Strict Wake-Word)" : `${wakeFollowupSec}s`}
                    </strong>
                  </span>
                  <input
                    type="range"
                    aria-label="Post-Reply Follow-Up Window"
                    min={0}
                    max={20}
                    step={2}
                    value={wakeFollowupSec}
                    onChange={(e) => setWakeFollowupSec(Number(e.target.value))}
                    style={{ flex: 1, accentColor: "#2dd4bf" }}
                  />
                </div>
                <div style={{ fontSize: 10, color: "var(--text-muted)", lineHeight: 1.35 }}>
                  Speaking continuously past Hold Duration cuts AI voice cleanly; if no wake word was spoken (e.g. talking to a buddy on Discord), AETHER stays silent instead of answering. Set Follow-Up Window to 0s to always require &ldquo;Hey {config?.persona.ai_name || "Aether"}&rdquo;.
                </div>
              </div>
              <div className="field-group">
                <label>Star Citizen Telemetry Source</label>
                <select
                  className="select-input"
                  value={telemetryMode}
                  onChange={(e) => setTelemetryMode(e.target.value)}
                >
                  <option value="simulator">Built-in 17Hz Flight &amp; Fleet Simulator</option>
                  <option value="grpc">Live Star Citizen 5.0 gRPC (127.0.0.1:2942)</option>
                </select>
              </div>
              <div style={{ display: "flex", gap: 6, marginTop: 6 }}>
                <button className="btn active" style={{ flex: 1, justifyContent: "center" }} onClick={applyConfig}>
                  APPLY &amp; SAVE CONFIG
                </button>
                <button className="btn" onClick={onTestVoice}>
                  TEST VOICE
                </button>
              </div>
              {saveNotice && (
                <div style={{ fontSize: 11, color: "#6ee7b7", marginTop: 6, textAlign: "center" }}>{saveNotice}</div>
              )}
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <Gamepad2 size={13} color="#5eead4" /> 3B. Native VKB / HOSAS Stick PTT &amp; HUD Overlay
                </div>
                <span
                  style={{
                    fontSize: 10,
                    fontWeight: 700,
                    color: config?.hosas?.device_count ? "#6ee7b7" : "#94a3b8",
                  }}
                >
                  {config?.hosas?.device_count
                    ? `${config.hosas.device_count} STICK${config.hosas.device_count > 1 ? "S" : ""} DETECTED`
                    : "SCANNING USB HID"}
                </span>
              </div>

              <div style={{ fontSize: 11, color: "var(--text-muted)", lineHeight: 1.45, marginBottom: 8 }}>
                Direct Win32 Raw Input HID listener (100% EAC-safe, works even when Star Citizen is fullscreen). Press
                any VKB Gladiator / Thrustmaster / Virpil stick button to bind instant hardware Push-to-Talk.
              </div>

              {config?.hosas?.devices && config.hosas.devices.length > 0 ? (
                <div style={{ display: "flex", flexDirection: "column", gap: 4, marginBottom: 8 }}>
                  {config.hosas.devices.map((dev, idx) => (
                    <div
                      key={`${dev.name}-${idx}`}
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        alignItems: "center",
                        padding: "5px 8px",
                        borderRadius: 6,
                        background: "rgba(3, 18, 22, 0.72)",
                        border: "1px solid rgba(94, 234, 212, 0.16)",
                        fontSize: 11,
                      }}
                    >
                      <span>
                        <strong>{dev.name}</strong> ({dev.button_count} btns)
                      </span>
                      <span style={{ fontSize: 9.5, color: dev.is_vkb ? "#5eead4" : "#94a3b8" }}>
                        {dev.is_vkb ? "VKB HARDWARE" : `${dev.vendor_id}:${dev.product_id}`}
                      </span>
                    </div>
                  ))}
                </div>
              ) : (
                <div style={{ fontSize: 10.5, color: "#7aa3a5", marginBottom: 8 }}>
                  No USB HID flight sticks plugged in right now (VKB / Virpil / Thrustmaster appear automatically when connected).
                </div>
              )}

              <div style={{ fontSize: 11, marginBottom: 8, color: "#ccfbf1" }}>
                Bound HOSAS PTT:{" "}
                <strong>
                  {config?.hosas?.bound_ptt_button
                    ? `${config.hosas.bound_ptt_device || "Flight Stick"} — Button #${config.hosas.bound_ptt_button}`
                    : "Not bound (click Listen & press any stick trigger/button)"}
                </strong>
              </div>

              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button
                  className={`btn ${hosasListening ? "amber" : "active"}`}
                  style={{ flex: 1, justifyContent: "center" }}
                  onClick={() => {
                    setHosasNotice(
                      hosasListening
                        ? "Cancelled HOSAS button capture."
                        : "Armed! Squeeze your VKB / HOSAS button now..."
                    );
                    setHosasListening((v) => !v);
                  }}
                >
                  <Gamepad2 size={12} /> {hosasListening ? "PRESS ANY STICK BUTTON..." : "LISTEN FOR STICK BUTTON"}
                </button>
                <button
                  className="btn"
                  onClick={async () => {
                    await fetch("/api/hosas/refresh", { method: "POST" });
                    await onSaveConfig({});
                    setHosasNotice("Rescanned USB HID flight controllers.");
                  }}
                >
                  REFRESH STICKS
                </button>
                {Boolean(config?.hosas?.bound_ptt_button) && (
                  <button
                    className="btn danger"
                    onClick={async () => {
                      await fetch("/api/hosas/bind-ptt", {
                        method: "POST",
                        headers: { "Content-Type": "application/json" },
                        body: JSON.stringify({ device_name: "", button: 0 }),
                      });
                      await onSaveConfig({});
                      setHosasNotice("Cleared HOSAS PTT bind.");
                    }}
                  >
                    CLEAR
                  </button>
                )}
              </div>

              <div style={{ display: "flex", gap: 6, marginTop: 8 }}>
                <button
                  className={`btn ${config?.overlay_visible ? "active" : ""}`}
                  style={{ flex: 1, justifyContent: "center" }}
                  onClick={async () => {
                    const res = await fetch("/api/overlay/toggle", {
                      method: "POST",
                      headers: { "Content-Type": "application/json" },
                      body: JSON.stringify({}),
                    });
                    if (res.ok) {
                      const d = await res.json();
                      setHosasNotice(
                        d.visible
                          ? "Click-Through Star Citizen HUD Overlay ENABLED (top-right)."
                          : "Click-Through HUD Overlay HIDDEN."
                      );
                      await onSaveConfig({});
                    }
                  }}
                >
                  <Layers size={12} />{" "}
                  {config?.overlay_visible ? "HIDE IN-GAME HUD OVERLAY" : "SHOW CLICK-THROUGH HUD OVERLAY"}
                </button>
              </div>
              {hosasNotice && (
                <div style={{ fontSize: 11, color: "#6ee7b7", marginTop: 6 }}>{hosasNotice}</div>
              )}
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <Music size={12} color="#10b981" /> 4. Spotify Connector
                </div>
                <span
                  style={{
                    fontSize: 10,
                    fontWeight: 700,
                    color: config?.spotify_status?.oauth_connected ? "#6ee7b7" : "#38bdf8",
                  }}
                >
                  {config?.spotify_status?.oauth_connected ? "WEB API CONNECTED" : "LOCAL LAUNCHER READY"}
                </span>
              </div>

              <div style={{ fontSize: 11, color: "#94a3b8", lineHeight: 1.45, marginBottom: 8 }}>
                Say <strong>"Hey {config?.persona.ai_name || "Aether"}, play [song]"</strong> anytime! Works out of the
                box via Windows Spotify URI, or connect a free Spotify Client ID for instant Web API auto-play &amp;
                volume control.
              </div>

              <div className="field-group">
                <label>Spotify Client ID (Optional OAuth PKCE)</label>
                <input
                  className="text-input"
                  placeholder="Paste Client ID from developer.spotify.com"
                  value={spotifyClientId}
                  onChange={(e) => setSpotifyClientId(e.target.value)}
                />
              </div>
              <div style={{ fontSize: 10, color: "#7ea3c4", marginBottom: 8 }}>
                Redirect URI: <code>{config?.spotify_status?.redirect_uri || `${window.location.origin}/api/spotify/callback`}</code>
              </div>

              <div style={{ display: "flex", gap: 6, marginBottom: 8 }}>
                <button className="btn active" style={{ flex: 1, justifyContent: "center" }} onClick={connectSpotifyOAuth}>
                  {config?.spotify_status?.oauth_connected ? "RECONNECT SPOTIFY" : "CONNECT SPOTIFY (OAUTH)"}
                </button>
                {config?.spotify_status?.oauth_connected && (
                  <button
                    className="btn danger"
                    onClick={async () => {
                      await fetch("/api/spotify/disconnect", { method: "POST" });
                      await onSaveConfig({});
                      setSpotifyNotice("Disconnected Spotify Web API (Local Launcher still active).");
                    }}
                  >
                    DISCONNECT
                  </button>
                )}
              </div>

              <div style={{ display: "flex", gap: 6, marginBottom: 6 }}>
                <input
                  className="text-input"
                  value={spotifyTestSong}
                  onChange={(e) => setSpotifyTestSong(e.target.value)}
                  placeholder="Song or playlist..."
                />
                <button className="btn" onClick={() => runSpotifyQuick("play", spotifyTestSong)}>
                  PLAY
                </button>
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button className="btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => runSpotifyQuick("launch")}>
                  LAUNCH
                </button>
                <button className="btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => runSpotifyQuick("pause")}>
                  PAUSE
                </button>
                <button className="btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => runSpotifyQuick("next")}>
                  NEXT
                </button>
              </div>
              {spotifyNotice && (
                <div style={{ fontSize: 11, color: "#6ee7b7", marginTop: 6, lineHeight: 1.4 }}>{spotifyNotice}</div>
              )}
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  5. System Tray, Audio DSP, Vision &amp; Verified Updater
                </div>
                <span style={{ fontSize: 10, color: "#5eead4", fontFamily: "Consolas, monospace" }}>
                  v0.10.0
                </span>
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "repeat(2, minmax(0, 1fr))", gap: 8, marginBottom: 10 }}>
                <button
                  className={`btn ${config?.minimize_to_tray ? "active" : ""}`}
                  style={{ width: "100%", justifyContent: "center", whiteSpace: "nowrap" }}
                  onClick={() => onSaveConfig({ minimize_to_tray: !config?.minimize_to_tray })}
                >
                  MINIMIZE TO TRAY: {config?.minimize_to_tray ? "ON" : "OFF"}
                </button>
                <button
                  className={`btn ${(config?.auto_duck_enabled ?? true) ? "active" : ""}`}
                  style={{ width: "100%", justifyContent: "center", whiteSpace: "nowrap" }}
                  onClick={() => onSaveConfig({ auto_duck_enabled: !(config?.auto_duck_enabled ?? true) })}
                >
                  WASAPI DUCK ({config?.auto_duck_level_pct ?? 40}%): {(config?.auto_duck_enabled ?? true) ? "ON" : "OFF"}
                </button>
                <button
                  className={`btn ${config?.radio_dsp_enabled ? "active" : ""}`}
                  style={{ width: "100%", justifyContent: "center", whiteSpace: "nowrap" }}
                  onClick={() => onSaveConfig({ radio_dsp_enabled: !config?.radio_dsp_enabled })}
                >
                  RADIO INTERCOM DSP: {config?.radio_dsp_enabled ? "ON" : "OFF"}
                </button>
                <button
                  className={`btn ${config?.vision_enabled ? "active" : ""}`}
                  style={{ width: "100%", justifyContent: "center", whiteSpace: "nowrap" }}
                  onClick={async () => {
                    const next = !config?.vision_enabled;
                    await onSaveConfig({ vision_enabled: next });
                    if (next && visionMonitors.length === 0) {
                      const r = await fetch("/api/vision/monitors");
                      if (r.ok) {
                        const d = await r.json();
                        setVisionMonitors(d.monitors || []);
                      }
                    }
                  }}
                >
                  DXGI GPU VISION: {config?.vision_enabled ? "ON" : "OFF"}
                </button>
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 8, alignItems: "center", marginBottom: 8 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <span style={{ fontSize: 10.5, color: "var(--text-muted)", whiteSpace: "nowrap" }}>
                    Duck Depth ({config?.auto_duck_level_pct ?? 40}%):
                  </span>
                  <input
                    type="range"
                    min={10}
                    max={85}
                    step={5}
                    value={config?.auto_duck_level_pct ?? 40}
                    onChange={(e) => onSaveConfig({ auto_duck_level_pct: Number(e.target.value) })}
                    style={{ flex: 1, accentColor: "#2dd4bf" }}
                  />
                </div>
                <button
                  className={`btn ${config?.p2p_auto_stun ? "active" : ""}`}
                  style={{ whiteSpace: "nowrap" }}
                  onClick={() => onSaveConfig({ p2p_auto_stun: !config?.p2p_auto_stun })}
                >
                  P2P AUTO-STUN: {config?.p2p_auto_stun ? "ON" : "OFF"}
                </button>
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 8, alignItems: "center", marginBottom: 8 }}>
                <button
                  className={`btn ${config?.api_watch_enabled !== false ? "active" : ""}`}
                  style={{ width: "100%", justifyContent: "center", whiteSpace: "nowrap" }}
                  onClick={() => onSaveConfig({ api_watch_enabled: config?.api_watch_enabled === false })}
                >
                  AUTO-WATCH CIG/SC APIS: {config?.api_watch_enabled !== false ? "ON" : "OFF"}
                </button>
                <button
                  className="btn amber"
                  style={{ whiteSpace: "nowrap" }}
                  onClick={() => onOpenApiUpdates?.()}
                >
                  OPEN API CHANGES WINDOW
                </button>
              </div>

              {visionMonitors.length > 0 && (
                <div className="field-group" style={{ marginBottom: 8 }}>
                  <label>Vision Capture Display</label>
                  <select
                    className="select-input"
                    value={config?.vision_monitor_index ?? 0}
                    onChange={(e) => onSaveConfig({ vision_monitor_index: Number(e.target.value) })}
                  >
                    {visionMonitors.map((m: any) => (
                      <option key={m.index} value={m.index}>
                        Display {m.index}: {m.width}x{m.height} {m.primary ? "(Primary)" : ""}
                      </option>
                    ))}
                  </select>
                </div>
              )}

              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
                <button
                  className="btn active"
                  disabled={updaterBusy}
                  onClick={async () => {
                    setUpdaterBusy(true);
                    try {
                      const r = await fetch("/api/updater/check", { method: "POST" });
                      setUpdaterState(await r.json());
                    } finally {
                      setUpdaterBusy(false);
                    }
                  }}
                >
                  {updaterBusy ? "CHECKING..." : "CHECK GITHUB UPDATES"}
                </button>
                {updaterState?.update_available && (
                  <button
                    className="btn amber"
                    disabled={updaterBusy}
                    onClick={async () => {
                      setUpdaterBusy(true);
                      try {
                        const r = await fetch("/api/updater/stage", { method: "POST" });
                        setUpdaterState(await r.json());
                      } finally {
                        setUpdaterBusy(false);
                      }
                    }}
                  >
                    STAGE VERIFIED SHA-256 UPDATE
                  </button>
                )}
              </div>
              {updaterState?.detail && (
                <div style={{ fontSize: 10.5, color: updaterState.ok === false ? "#fca5a5" : "#6ee7b7", marginTop: 6 }}>
                  {updaterState.detail}
                  {updaterState.staged_ready && updaterState.staged_sha256 ? (
                    <span style={{ marginLeft: 8, color: "#5eead4", fontFamily: "Consolas, monospace" }}>
                      [SHA256: {String(updaterState.staged_sha256).slice(0, 16)}…]
                    </span>
                  ) : null}
                </div>
              )}
            </div>
          </>
        )}

        {tab === "tactical" && (
          <>
            {/* 0. 1-Click Cockpit Readiness Macros & Quantum Bridge Radio */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  Chained Cockpit Voice Macros &amp; Quantum Bridge Radio
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  <button className="btn" onClick={() => void runQuantumRadioUi("trivia")}>
                    Quantum Trivia
                  </button>
                  <button className="btn" onClick={() => void runQuantumRadioUi("lore")}>
                    Lore Briefing
                  </button>
                </div>
              </div>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                <button className="btn danger" onClick={() => void runMacroUi("red_alert")}>
                  RED ALERT
                </button>
                <button className="btn amber" onClick={() => void runMacroUi("evade_torpedo")}>
                  EVADE TORPEDO
                </button>
                <button className="btn active" onClick={() => void runMacroUi("prepare_dustoff")}>
                  HOT DUST-OFF
                </button>
                <button className="btn" onClick={() => void runMacroUi("landing_configuration")}>
                  LANDING CONFIG
                </button>
                <button className="btn" onClick={() => void runMacroUi("mining_rig_hot")}>
                  MINING RIG HOT
                </button>
              </div>
              {macroNotice && <div style={{ fontSize: 11, color: "#6ee7b7", marginTop: 6 }}>{macroNotice}</div>}
              {radioLine && (
                <div
                  style={{
                    marginTop: 8,
                    padding: "7px 10px",
                    borderRadius: 8,
                    background: "rgba(4, 22, 28, 0.72)",
                    border: "1px solid rgba(94, 234, 212, 0.25)",
                    fontSize: 11.5,
                    color: "#e2e8f0",
                    lineHeight: 1.45,
                  }}
                >
                  {radioLine}
                </div>
              )}
            </div>

            {/* 0b. AI "Fixer" Procedural Sandbox Operations (When CIG Contracts Bug Out!) */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  AI Fixer — Emergent Sandbox Contracts (Bugged-Mission Override)
                </div>
                {fixerOp && (
                  <span style={{ fontSize: 10, fontWeight: 700, color: fixerOp.status === "COMPLETED" ? "#6ee7b7" : "#fbbf24" }}>
                    {fixerOp.status} · {fixerOp.remaining_formatted}
                  </span>
                )}
              </div>
              <div style={{ display: "flex", gap: 6, marginBottom: 8 }}>
                <select className="select-input" value={fixerStyle} onChange={(e) => setFixerStyle(e.target.value)} style={{ maxWidth: 190 }}>
                  <option value="auto">Auto (Match Location)</option>
                  <option value="smuggling">Blockade Smuggling Run</option>
                  <option value="combat_patrol">Nine-Tails Combat Sweep</option>
                  <option value="pyro_gauntlet">Pyro Terminus Gauntlet</option>
                  <option value="dead_reckoning">Dead-Reckoning Canyon Drill</option>
                  <option value="industrial_heist">Glaciem Deep-Core Claim</option>
                </select>
                <button className="btn active" onClick={() => void triggerFixerAction("generate")}>
                  Generate &amp; Plot Op
                </button>
                {fixerOp && fixerOp.status === "ACTIVE" && (
                  <button className="btn amber" onClick={() => void triggerFixerAction("advance")}>
                    Check Off Stage
                  </button>
                )}
                {fixerOp && (
                  <button className="btn" onClick={() => void triggerFixerAction("clear")}>
                    Clear
                  </button>
                )}
              </div>
              {fixerOp ? (
                <div style={{ fontSize: 11.5, lineHeight: 1.5, color: "#cbd5e1" }}>
                  <div style={{ fontWeight: 700, color: "var(--teal-bright)" }}>{fixerOp.title}</div>
                  <div style={{ marginTop: 2 }}>{fixerOp.brief}</div>
                  <div style={{ marginTop: 5, display: "flex", flexDirection: "column", gap: 3 }}>
                    {(fixerOp.stages || []).map((st: any, i: number) => (
                      <div key={i} style={{ color: st.completed ? "#6ee7b7" : i === fixerOp.current_stage_idx ? "#fde68a" : "#94a3b8" }}>
                        {st.completed ? "✓" : i === fixerOp.current_stage_idx ? "▶" : "○"} {st.label}
                      </div>
                    ))}
                  </div>
                </div>
              ) : (
                <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                  CIG bunker elevator missing or cargo terminal bugged? Spin up a live multi-stage op — stages advance automatically via <code>Game.log</code>!
                </div>
              )}
            </div>

            {/* 0c. Persistent KOS (Kill-on-Sight) Dossier & Live Ship Boarding Radar */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  KOS &amp; Grudge Dossier + Live Ship Boarding Radar
                </div>
                <span style={{ fontSize: 10, fontWeight: 700, color: aboardCrew.length ? "#5eead4" : "var(--text-muted)" }}>
                  ABOARD SHIP: {aboardCrew.length ? aboardCrew.join(", ") : "SOLO HELM"}
                </span>
              </div>
              <form onSubmit={submitKosEntry} style={{ display: "grid", gridTemplateColumns: "135px 125px 1fr auto", gap: 6, marginBottom: 8 }}>
                <input
                  className="text-input"
                  placeholder="Player Handle..."
                  value={kosHandle}
                  onChange={(e) => setKosHandle(e.target.value)}
                />
                <select className="select-input" value={kosThreat} onChange={(e) => setKosThreat(e.target.value)}>
                  <option value="KOS">KOS</option>
                  <option value="PAD_RAMMER">Pad Rammer</option>
                  <option value="SNARE_CAMPER">Snare Pirate</option>
                  <option value="PIRATE">Pirate Org</option>
                </select>
                <input
                  className="text-input"
                  placeholder="Reason / location..."
                  value={kosReason}
                  onChange={(e) => setKosReason(e.target.value)}
                />
                <button className="btn danger" type="submit">
                  Mark KOS
                </button>
              </form>
              {kosItems.slice(0, 5).map((k: any) => (
                <div
                  key={k.handle}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    fontSize: 11,
                    padding: "4px 0",
                    borderBottom: "1px solid rgba(239, 68, 68, 0.14)",
                  }}
                >
                  <span>
                    <strong style={{ color: "#fca5a5" }}>{k.handle}</strong>{" "}
                    <span style={{ fontSize: 9.5, color: "#fbbf24" }}>[{k.threat_level}]</span> — {k.reason}
                  </span>
                  <button className="btn" style={{ padding: "2px 8px", fontSize: 9.5 }} onClick={() => void removeKosEntry(k.handle)}>
                    Clear
                  </button>
                </div>
              ))}
              <div style={{ marginTop: 8, paddingTop: 6, borderTop: "1px solid rgba(94, 234, 212, 0.14)" }}>
                <div style={{ fontSize: 10, fontWeight: 700, color: "#94a3b8", letterSpacing: "0.08em", marginBottom: 4 }}>
                  LIVE GAME.LOG COMBAT AUTOPSY FEED
                </div>
                {combatEvents.length === 0 ? (
                  <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                    No combat deaths or hostile ship-channel boardings logged in this session yet.
                  </div>
                ) : (
                  combatEvents.slice(0, 5).map((ce, idx) => (
                    <div
                      key={ce.id || `${ce.kind}_${idx}`}
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        alignItems: "center",
                        gap: 6,
                        fontSize: 10.5,
                        padding: "4px 0",
                        borderBottom: "1px solid rgba(255,255,255,0.05)",
                      }}
                    >
                      <span style={{ color: ce.kind === "KOS_STOWAWAY_ALERT" ? "#fca5a5" : "#cbd5e1", flex: 1 }}>
                        <strong style={{ color: "#5eead4" }}>[{ce.kind.replace(/_/g, " ")}]</strong> {ce.summary}
                      </span>
                      {ce.killer && ce.is_player_killer && (
                        <button
                          className="btn danger"
                          style={{ padding: "2px 7px", fontSize: 9.5, whiteSpace: "nowrap" }}
                          onClick={() => void markKillerKosAndBroadcast(ce.killer!, ce.zone)}
                        >
                          + KOS &amp; Party
                        </button>
                      )}
                    </div>
                  ))
                )}
              </div>
            </div>

            {/* 0c-2. Multi-Station Refinery Work-Order & Hauling Queue Tracker */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  Refinery Work-Order &amp; Hauling Queue
                </div>
                <span style={{ fontSize: 10, fontWeight: 700, color: refineryJobs.length ? "#5eead4" : "var(--text-muted)" }}>
                  {refineryJobs.length ? `${refineryJobs.length} ACTIVE · ${refineryTotalScu.toFixed(0)} SCU` : "QUEUE EMPTY"}
                </span>
              </div>
              <form onSubmit={addRefineryJobUi} style={{ display: "grid", gridTemplateColumns: "95px 1fr 1fr 68px 68px auto", gap: 6, marginBottom: 8 }}>
                <select className="select-input" value={refStation} onChange={(e) => setRefStation(e.target.value)}>
                  <option value="CRU-L1">CRU-L1</option>
                  <option value="HUR-L1">HUR-L1</option>
                  <option value="HUR-L2">HUR-L2</option>
                  <option value="ARC-L1">ARC-L1</option>
                  <option value="ARC-L2">ARC-L2</option>
                  <option value="MIC-L1">MIC-L1</option>
                  <option value="MIC-L2">MIC-L2</option>
                  <option value="Ruin Station">Ruin Station</option>
                </select>
                <select className="select-input" value={refOre} onChange={(e) => setRefOre(e.target.value)}>
                  <option value="Quantanium">Quantanium</option>
                  <option value="Bexalite">Bexalite</option>
                  <option value="Taranite">Taranite</option>
                  <option value="Gold">Gold</option>
                  <option value="Agricium">Agricium</option>
                  <option value="Hephaestanite">Hephaestanite</option>
                </select>
                <select className="select-input" value={refMethod} onChange={(e) => setRefMethod(e.target.value)}>
                  <option value="Dinyx Solvention">Dinyx Solvention</option>
                  <option value="Ferron Exchange">Ferron Exchange</option>
                  <option value="Pyrometric Chromalysis">Pyrometric</option>
                  <option value="Thermonatic Deposition">Thermonatic</option>
                </select>
                <input
                  className="text-input"
                  type="number"
                  placeholder="SCU"
                  value={refScuInput}
                  onChange={(e) => setRefScuInput(e.target.value)}
                />
                <input
                  className="text-input"
                  type="number"
                  placeholder="Mins"
                  value={refMinsInput}
                  onChange={(e) => setRefMinsInput(e.target.value)}
                />
                <button className="btn active" type="submit">
                  + Job
                </button>
              </form>
              {refineryNotice && (
                <div style={{ fontSize: 10.5, color: "#6ee7b7", marginBottom: 6 }}>{refineryNotice}</div>
              )}
              {refineryJobs.map((rj) => (
                <div
                  key={rj.id}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    fontSize: 11,
                    padding: "4px 0",
                    borderBottom: "1px solid rgba(94, 234, 212, 0.12)",
                  }}
                >
                  <span>
                    <strong style={{ color: "#5eead4" }}>{rj.station}</strong> · {rj.scu} SCU {rj.ore_name}{" "}
                    <span style={{ color: "var(--text-muted)" }}>({rj.method})</span>
                  </span>
                  <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                    <span style={{ fontFamily: "Consolas, monospace", fontSize: 10, color: rj.ready ? "#6ee7b7" : "#fbbf24" }}>
                      {rj.formatted || (rj.ready ? "READY" : `${Math.ceil(rj.remaining_sec / 60)}m`)}
                    </span>
                    <button
                      className="btn"
                      style={{ padding: "2px 8px", fontSize: 9.5 }}
                      onClick={() => void removeRefineryJobUi(rj.id)}
                    >
                      Collected
                    </button>
                  </div>
                </div>
              ))}
            </div>

            {/* 0d. Multi-Crew Mo.Trader (0.5% Fee) Loot & Payout Splitter */}
            <div className="card">
              <div className="card-title">Multi-Crew Mo.Trader (0.5% Tax) Payout &amp; Loot Splitter</div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1.3fr auto", gap: 6, marginBottom: 8 }}>
                <div>
                  <label className="field-label">Gross Sale (aUEC)</label>
                  <input
                    className="text-input"
                    type="number"
                    value={splitGross}
                    onChange={(e) => setSplitGross(Number(e.target.value))}
                  />
                </div>
                <div>
                  <label className="field-label">Upfront Cost (aUEC)</label>
                  <input
                    className="text-input"
                    type="number"
                    value={splitCost}
                    onChange={(e) => setSplitCost(Number(e.target.value))}
                  />
                </div>
                <div>
                  <label className="field-label">Crew Handles (comma-sep)</label>
                  <input
                    className="text-input"
                    value={splitHandlesInput}
                    onChange={(e) => setSplitHandlesInput(e.target.value)}
                    placeholder="e.g. Wingman-1, Bravo-1"
                  />
                </div>
                <div style={{ display: "flex", alignItems: "flex-end" }}>
                  <button className="btn active" onClick={() => void runCrewSplit()}>
                    Split
                  </button>
                </div>
              </div>
              {splitResult && (
                <div style={{ fontSize: 11.5, color: "#cbd5e1", lineHeight: 1.5 }}>
                  <div>
                    Net Profit: <strong style={{ color: "#6ee7b7" }}>{Number(splitResult.net_profit_auec).toLocaleString()} aUEC</strong>{" "}
                    (Captain keeps <strong>{Number(splitResult.captain_keeps_total_auec).toLocaleString()} aUEC</strong> incl. principal reimbursement)
                  </div>
                  {(splitResult.transfers || []).map((t: any) => (
                    <div key={t.handle} style={{ color: "#99f6e4", fontFamily: "Consolas, monospace", fontSize: 11 }}>
                      → Wire {t.handle}: {Number(t.motrader_send_amount_auec).toLocaleString()} aUEC (+{Number(t.motrader_fee_auec).toLocaleString()} Mo.Trader 0.5% fee)
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* 0e. ASOP Ship Claim Timer & Klescher Aberdeen Parole Calculator */}
            <div className="card">
              <div className="card-title">ASOP Ship Insurance Claim &amp; Klescher Aberdeen Parole Calculator</div>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6, marginBottom: 8 }}>
                <input
                  className="text-input"
                  style={{ minWidth: 215, maxWidth: 245 }}
                  value={asopShip}
                  onChange={(e) => setAsopShip(e.target.value)}
                  placeholder="Ship name (e.g. Cutlass Black)"
                />
                <button className="btn" onClick={() => void startAsopClaimUi(false)}>
                  Start Stock Claim
                </button>
                <button className="btn amber" onClick={() => void startAsopClaimUi(true)}>
                  Start Expedited Claim
                </button>
                {asopClaims.map((c: any) => (
                  <span key={c.id} style={{ fontSize: 11, color: "#5eead4", alignSelf: "center", fontFamily: "Consolas, monospace" }}>
                    [{c.ship_name}: {c.formatted}]
                  </span>
                ))}
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "95px 95px auto 1fr", gap: 6, alignItems: "end" }}>
                <div>
                  <label className="field-label">Prison Hrs</label>
                  <input className="text-input" type="number" value={klescherHours} onChange={(e) => setKlescherHours(Number(e.target.value))} />
                </div>
                <div>
                  <label className="field-label">Prison Mins</label>
                  <input className="text-input" type="number" value={klescherMins} onChange={(e) => setKlescherMins(Number(e.target.value))} />
                </div>
                <button className="btn active" onClick={() => void runKlescherCalc()}>
                  Merits
                </button>
                {klescherResult && (
                  <div style={{ fontSize: 11, color: "#fde68a", lineHeight: 1.4 }}>
                    <strong>{Number(klescherResult.merits_needed).toLocaleString()} Merits</strong> ({klescherResult.hadanite_gems} Hadanite gems or{" "}
                    {klescherResult.o2_kiosk_missions} O2 Kiosk run)
                  </div>
                )}
              </div>
            </div>

            {/* 1. Multi-System Quantum Route & Jump Point Fuel Planner */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <Navigation size={13} color="#5eead4" /> Quantum Route &amp; Pyro/Nyx Jump Planner
                </div>
                <span style={{ fontSize: 10, fontWeight: 700, color: "#5eead4" }}>
                  TANK: {Number(ship?.quantum_fuel_pct ?? 0).toFixed(0)}% QT
                </span>
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 110px", gap: 8, marginBottom: 8 }}>
                <div>
                  <label className="field-label">Origin</label>
                  <select className="select-input" value={routeOrigin} onChange={(e) => setRouteOrigin(e.target.value)}>
                    <option value="Orison">Orison (Crusader)</option>
                    <option value="Lorville">Lorville (Hurston)</option>
                    <option value="Area18">Area18 (ArcCorp)</option>
                    <option value="New Babbage">New Babbage (MicroTech)</option>
                    <option value="Pyro Gateway">Stanton-Pyro Gateway</option>
                    <option value="Checkmate">Checkmate (Monox, Pyro)</option>
                    <option value="Bloom">Bloom / Orbituary (Pyro)</option>
                    <option value="Ruin Station">Ruin Station (Terminus, Pyro)</option>
                    <option value="Levski">Levski (Delamar, Nyx)</option>
                  </select>
                </div>
                <div>
                  <label className="field-label">Destination</label>
                  <select className="select-input" value={routeDest} onChange={(e) => setRouteDest(e.target.value)}>
                    <option value="Bloom">Bloom / Orbituary (Pyro III)</option>
                    <option value="Ruin Station">Ruin Station (Terminus, Pyro VI)</option>
                    <option value="Checkmate">Checkmate (Monox, Pyro II)</option>
                    <option value="Pyro V">Pyro V &amp; Moons</option>
                    <option value="Levski">Levski (Delamar, Nyx)</option>
                    <option value="Glaciem Ring">Glaciem Asteroid Ring (Nyx)</option>
                    <option value="Orison">Orison (Crusader)</option>
                    <option value="New Babbage">New Babbage (MicroTech)</option>
                    <option value="Area18">Area18 (ArcCorp)</option>
                    <option value="Lorville">Lorville (Hurston)</option>
                  </select>
                </div>
                <div>
                  <label className="field-label">QT Drive</label>
                  <select className="select-input" value={routeDrive} onChange={(e) => setRouteDrive(e.target.value)}>
                    <option value="S1">S1 Fighter</option>
                    <option value="S2">S2 Medium</option>
                    <option value="S3">S3 Large</option>
                  </select>
                </div>
              </div>
              <div style={{ display: "flex", gap: 8, marginBottom: 8 }}>
                <button className="btn" onClick={() => void runRouteCalc(false)}>
                  Calculate ETA &amp; Fuel
                </button>
                <button className="btn active" onClick={() => void runRouteCalc(true)}>
                  <Navigation size={12} /> Plot on 3D Holo-Map
                </button>
              </div>
              {routeResult && (
                <div
                  style={{
                    padding: "8px 10px",
                    borderRadius: 8,
                    background: "rgba(4, 20, 26, 0.72)",
                    border: `1px solid ${routeResult.can_complete_nonstop ? "rgba(94, 234, 212, 0.28)" : "rgba(245, 158, 11, 0.55)"}`,
                    fontSize: 11.5,
                    lineHeight: 1.5,
                  }}
                >
                  <div style={{ fontWeight: 700, color: routeResult.can_complete_nonstop ? "#5eead4" : "#fde68a" }}>
                    {routeResult.origin} → {routeResult.destination} · {routeResult.total_distance_gm} Gm · ETA {routeResult.eta_label}
                  </div>
                  <div style={{ color: "#cbd5e1", marginTop: 2 }}>
                    Fuel Required: <strong>{routeResult.fuel_required_pct}%</strong> (Current Tank: {routeResult.current_fuel_pct}%)
                    {routeResult.via_jump_point ? " · Crosses Jump Point Wormhole" : ""}
                  </div>
                  {routeResult.refuel_warning && (
                    <div style={{ color: "#fca5a5", marginTop: 4, fontWeight: 600 }}>
                      ⚠ {routeResult.refuel_warning}
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* 2. Mining Rock Fracture & Payout Calculator + Quantanium Timer */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <Pickaxe size={13} color="#fbbf24" /> Mining Rock Crack &amp; Yield Calculator
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  <button className="btn amber" onClick={() => void toggleQuantaniumTimer(true)}>
                    <Clock size={11} /> Start 15m Quantanium
                  </button>
                  <button className="btn" onClick={() => void toggleQuantaniumTimer(false)}>
                    Clear
                  </button>
                </div>
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1.2fr 1fr 1fr 1fr 1.1fr", gap: 6, marginBottom: 8 }}>
                <div>
                  <label className="field-label">Ore</label>
                  <select className="select-input" value={mineOre} onChange={(e) => setMineOre(e.target.value)}>
                    <option value="Quantanium">Quantanium</option>
                    <option value="Bexalite">Bexalite</option>
                    <option value="Taranite">Taranite</option>
                    <option value="Gold">Gold</option>
                    <option value="Beryl">Beryl</option>
                    <option value="Agricium">Agricium</option>
                  </select>
                </div>
                <div>
                  <label className="field-label">Mass</label>
                  <input
                    className="text-input"
                    type="number"
                    value={mineMass}
                    onChange={(e) => setMineMass(Number(e.target.value))}
                  />
                </div>
                <div>
                  <label className="field-label">Resist %</label>
                  <input
                    className="text-input"
                    type="number"
                    value={mineRes}
                    onChange={(e) => setMineRes(Number(e.target.value))}
                  />
                </div>
                <div>
                  <label className="field-label">Comp %</label>
                  <input
                    className="text-input"
                    type="number"
                    value={mineComp}
                    onChange={(e) => setMineComp(Number(e.target.value))}
                  />
                </div>
                <div>
                  <label className="field-label">Ship</label>
                  <select className="select-input" value={mineShip} onChange={(e) => setMineShip(e.target.value)}>
                    <option value="Prospector">Prospector (S1)</option>
                    <option value="MOLE">ARGO MOLE (S2)</option>
                  </select>
                </div>
              </div>
              <button className="btn active" onClick={() => void runMiningCalc()} style={{ marginBottom: 8 }}>
                Evaluate Fracture &amp; Payout
              </button>
              {mineResult && (
                <div
                  style={{
                    padding: "8px 10px",
                    borderRadius: 8,
                    background: "rgba(4, 20, 26, 0.72)",
                    border: `1px solid ${mineResult.can_crack_current_ship ? "rgba(16, 185, 129, 0.4)" : "rgba(239, 68, 68, 0.5)"}`,
                    fontSize: 11.5,
                    lineHeight: 1.5,
                  }}
                >
                  <div style={{ fontWeight: 700, color: mineResult.can_crack_current_ship ? "#6ee7b7" : "#fca5a5" }}>
                    {mineResult.verdict.replace(/_/g, " ")} · Est. {mineResult.estimated_pure_scu} SCU (~
                    {Number(mineResult.estimated_payout_auec).toLocaleString()} aUEC)
                  </div>
                  <div style={{ color: "#cbd5e1", marginTop: 2 }}>{mineResult.recommended_setup}</div>
                  <div style={{ color: "var(--text-muted)", fontSize: 10.5, marginTop: 2 }}>
                    Effective Mass: {mineResult.effective_mass_raw} (with Sabir -50% Res: {mineResult.effective_mass_with_sabir})
                  </div>
                </div>
              )}
            </div>

            {/* 3. Combat Threat Matchup Advisor */}
            <div className="card">
              <div className="card-title" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <Crosshair size={13} color="#f87171" /> Combat Threat &amp; Blindspot Matchup Advisor
              </div>
              <div style={{ display: "flex", gap: 8, marginBottom: 8 }}>
                <select
                  className="select-input"
                  value={combatEnemy}
                  onChange={(e) => {
                    setCombatEnemy(e.target.value);
                    void runCombatCalc(e.target.value);
                  }}
                >
                  <option value="Anvil F7A Hornet Mk II">Anvil F7A Hornet Mk II</option>
                  <option value="Aegis Gladius">Aegis Gladius</option>
                  <option value="Anvil Arrow">Anvil Arrow</option>
                  <option value="Anvil F8C Lightning">Anvil F8C Lightning</option>
                  <option value="Aegis Sabre">Aegis Sabre / Firebird</option>
                  <option value="Drake Cutlass Black">Drake Cutlass Black / Blue (QED)</option>
                  <option value="Drake Corsair">Drake Corsair</option>
                  <option value="RSI Constellation Andromeda">RSI Constellation Andromeda</option>
                  <option value="Aegis Eclipse">Aegis Eclipse (S9 Torpedo)</option>
                  <option value="Crusader Ares Ion">Crusader Ares Ion / Inferno (S7)</option>
                  <option value="Aegis Hammerhead">Aegis Hammerhead</option>
                  <option value="Aegis Polaris">Aegis Polaris (Capital)</option>
                </select>
                <button className="btn active" onClick={() => void runCombatCalc(combatEnemy)}>
                  Analyze
                </button>
              </div>
              {combatResult && (
                <div style={{ fontSize: 11.5, lineHeight: 1.5, color: "#cbd5e1" }}>
                  <div style={{ fontWeight: 700, color: "#fca5a5" }}>
                    {combatResult.enemy_ship} ({combatResult.enemy_role} · {combatResult.enemy_shields})
                  </div>
                  <div style={{ marginTop: 3 }}>
                    <strong>Blindspot:</strong> {combatResult.enemy_blindspot}
                  </div>
                  <div style={{ marginTop: 3, color: "#99f6e4" }}>
                    <strong>Tactic ({combatResult.verdict}):</strong> {combatResult.tactical_callout}
                  </div>
                </div>
              )}
            </div>

            {/* 4. Persistent Pilot Career & Session aUEC Logbook */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <ScrollText size={13} color="#5eead4" /> Pilot Career &amp; aUEC Ledger
                </div>
                <span
                  style={{
                    fontSize: 11,
                    fontWeight: 700,
                    color: (logbook?.net_auec ?? 0) >= 0 ? "#6ee7b7" : "#fca5a5",
                  }}
                >
                  NET: {(logbook?.net_auec ?? 0) >= 0 ? "+" : ""}
                  {Number(logbook?.net_auec ?? 0).toLocaleString()} aUEC
                </span>
              </div>
              <form onSubmit={addLogbookEntry} style={{ display: "grid", gridTemplateColumns: "115px 1fr 105px auto", gap: 6, marginBottom: 8 }}>
                <select className="select-input" value={logCat} onChange={(e) => setLogCat(e.target.value)}>
                  <option value="cargo_sell">Cargo Sale</option>
                  <option value="cargo_buy">Cargo Buy</option>
                  <option value="bounty">Bounty</option>
                  <option value="contract">Contract</option>
                  <option value="expense">Expense</option>
                  <option value="note">Note</option>
                </select>
                <input
                  className="text-input"
                  placeholder="e.g. Sold 64 SCU Beryl at Area18 TDD"
                  value={logSum}
                  onChange={(e) => setLogSum(e.target.value)}
                />
                <input
                  className="text-input"
                  type="number"
                  placeholder="+/- aUEC"
                  value={logDelta}
                  onChange={(e) => setLogDelta(e.target.value)}
                />
                <button className="btn active" type="submit">
                  Log
                </button>
              </form>
              {(logbook?.entries || []).slice(0, 6).map((en: any) => (
                <div
                  key={en.id}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    fontSize: 11,
                    padding: "4px 0",
                    borderBottom: "1px solid rgba(94, 234, 212, 0.08)",
                  }}
                >
                  <span style={{ color: "#cbd5e1" }}>
                    <strong style={{ color: "var(--teal-bright)", textTransform: "uppercase", fontSize: 9.5 }}>
                      [{en.category}]
                    </strong>{" "}
                    {en.summary}
                  </span>
                  <span style={{ fontFamily: "Consolas, monospace", color: en.auec_delta >= 0 ? "#6ee7b7" : "#fca5a5" }}>
                    {en.auec_delta !== 0 ? `${en.auec_delta > 0 ? "+" : ""}${Number(en.auec_delta).toLocaleString()} aUEC` : en.location}
                  </span>
                </div>
              ))}
            </div>

            {/* 5. Auto-Imported Star Citizen actionmaps.xml HOSAS & Keybind Profile */}
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <Keyboard size={13} color="#5eead4" /> Star Citizen <code>actionmaps.xml</code> Auto-Importer
                </div>
                <span style={{ fontSize: 10, fontWeight: 700, color: keybindProfile?.xml_found ? "#6ee7b7" : "var(--text-muted)" }}>
                  {keybindProfile?.xml_found
                    ? `${keybindProfile.custom_rebinds_count} CUSTOM · ${keybindProfile.kb_unbound_hosas_only_count} HOSAS-ONLY`
                    : "SC DEFAULT KEYS"}
                </span>
              </div>
              {keybindProfile?.devices?.length > 0 && (
                <div style={{ fontSize: 11, color: "var(--teal-bright)", marginBottom: 6 }}>
                  Detected Flight Sticks: <strong>{keybindProfile.devices.join(" · ")}</strong>
                </div>
              )}
              {keybindProfile?.ptt_conflicts?.length > 0 && (
                <div
                  style={{
                    padding: "6px 9px",
                    borderRadius: 6,
                    background: "rgba(45, 22, 6, 0.72)",
                    border: "1px solid rgba(245, 158, 11, 0.45)",
                    color: "#fde68a",
                    fontSize: 10.5,
                    marginBottom: 8,
                    display: "flex",
                    alignItems: "center",
                    gap: 6,
                  }}
                >
                  <AlertTriangle size={12} />
                  <span>
                    PTT Key <code>{keybindProfile.ptt_key}</code> is also bound in SC to:{" "}
                    {keybindProfile.ptt_conflicts.join(", ")} (consider switching Global PTT to <code>F9</code> or <code>RAlt</code> in Config!).
                  </span>
                </div>
              )}
              <div style={{ maxHeight: 190, overflowY: "auto" }}>
                {(keybindProfile?.bindings || []).map((b: any) => (
                  <div
                    key={b.action_id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      fontSize: 10.5,
                      padding: "4px 0",
                      borderBottom: "1px solid rgba(94, 234, 212, 0.07)",
                    }}
                  >
                    <span style={{ color: "#cbd5e1" }}>{b.label || b.action_id}</span>
                    <span
                      style={{
                        fontFamily: "Consolas, monospace",
                        color:
                          b.source === "actionmaps_custom"
                            ? "#5eead4"
                            : b.source === "hosas_only_kb_unbound"
                              ? "#fbbf24"
                              : "#94a3b8",
                      }}
                    >
                      {b.key_label}
                    </span>
                  </div>
                ))}
              </div>
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                <div className="card-title" style={{ marginBottom: 0 }}>
                  EAC-Safe GPU Screen Vision (DXGI + Offline WinRT OCR)
                </div>
                <span style={{ fontSize: 10, color: "#5eead4" }}>Single-Frame On-Demand</span>
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginBottom: 6 }}>
                <button
                  className="btn active"
                  disabled={visionBusy}
                  onClick={async () => {
                    setVisionBusy(true);
                    try {
                      const r = await fetch("/api/vision/scan", {
                        method: "POST",
                        headers: { "Content-Type": "application/json" },
                        body: JSON.stringify({ mode: "mining", force: true }),
                      });
                      setVisionResult(await r.json());
                    } finally {
                      setVisionBusy(false);
                    }
                  }}
                >
                  {visionBusy ? "SCANNING..." : "SCAN MINING ROCK"}
                </button>
                <button
                  className="btn"
                  disabled={visionBusy}
                  onClick={async () => {
                    setVisionBusy(true);
                    try {
                      const r = await fetch("/api/vision/scan", {
                        method: "POST",
                        headers: { "Content-Type": "application/json" },
                        body: JSON.stringify({ mode: "terminal", force: true }),
                      });
                      setVisionResult(await r.json());
                    } finally {
                      setVisionBusy(false);
                    }
                  }}
                >
                  SCAN TDD TERMINAL
                </button>
              </div>
              {visionResult && (
                <div style={{ fontSize: 10.5, color: visionResult.ok ? "#6ee7b7" : "#fca5a5", lineHeight: 1.45 }}>
                  {visionResult.ok
                    ? `Captured ${visionResult.width}x${visionResult.height} in ${visionResult.capture_ms}ms + OCR ${visionResult.ocr_ms}ms (${visionResult.line_count} lines) — Mining match: ${String(Boolean(visionResult.mining_scan?.matched))}, TDD match: ${String(Boolean(visionResult.terminal_scan?.matched))}${
                        (visionResult.economy_rows_saved ?? 0) > 0
                          ? ` · Economy rows saved: ${visionResult.economy_rows_saved}`
                          : ""
                      }`
                    : visionResult.detail}
                </div>
              )}
            </div>
          </>
        )}

        {tab === "api" && (
          <>
            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, marginBottom: 8 }}>
                <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                  <BookOpen size={13} color="#5eead4" /> Star Citizen Telemetry &amp; AETHER API Reference
                </div>
                <span style={{ fontSize: 10, fontWeight: 700, color: "#5eead4" }}>
                  {apiDoc?.indexed_chunks ?? 0} RAG CHUNKS LOCKED
                </span>
              </div>
              <div style={{ fontSize: 11, color: "var(--text-muted)", lineHeight: 1.45, marginBottom: 10 }}>
                Source: <code>{apiDoc?.path || "docs/STAR_CITIZEN_AND_AETHER_API.md"}</code> — automatically indexed into{" "}
                {config?.persona?.ai_name || "Aether"}&apos;s SQLite Auto-RAG. Ask him anytime:{" "}
                <em>&ldquo;What is the Star Citizen Telemetry API?&rdquo;</em> or{" "}
                <em>&ldquo;What functions does the API expose?&rdquo;</em>
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <input
                  className="text-input"
                  placeholder="Filter RPCs, endpoints, or tools (e.g. gRPC, lobby, TriggerGameAction)..."
                  value={apiFilter}
                  onChange={(e) => setApiFilter(e.target.value)}
                />
                <button
                  className="btn active"
                  onClick={() => {
                    if (apiDoc?.markdown) {
                      navigator.clipboard?.writeText(apiDoc.markdown);
                      setApiCopied(true);
                      window.setTimeout(() => setApiCopied(false), 2000);
                    }
                  }}
                >
                  <Copy size={12} /> {apiCopied ? "Copied" : "Copy"}
                </button>
                {onOpenApiUpdates && (
                  <button
                    className="btn amber"
                    style={{ whiteSpace: "nowrap" }}
                    onClick={onOpenApiUpdates}
                  >
                    Live CIG API Monitor
                  </button>
                )}
              </div>
            </div>

            {(apiDoc?.sections || [])
              .filter((sec) => {
                const q = apiFilter.trim().toLowerCase();
                if (!q) return true;
                return sec.title.toLowerCase().includes(q) || sec.body.toLowerCase().includes(q);
              })
              .map((sec) => {
                const lines = sec.body.split("\n");
                const tableLines = lines.filter((l) => l.trim().startsWith("|"));
                const proseLines = lines.filter((l) => !l.trim().startsWith("|") && l.trim().length > 0);
                const tableRows = tableLines
                  .filter((l) => !/^\|\s*-+/.test(l.trim()))
                  .map((l) =>
                    l
                      .trim()
                      .replace(/^\|/, "")
                      .replace(/\|$/, "")
                      .split("|")
                      .map((c) => c.trim().replace(/\\\|/g, "|"))
                  );
                const headerRow = tableRows[0] || [];
                const bodyRows = tableRows.slice(1);

                return (
                  <div key={sec.id} className="card">
                    <div className="card-title" style={{ fontSize: sec.level === 2 ? 11.5 : 10.5 }}>
                      {sec.title}
                    </div>
                    {proseLines.length > 0 && (
                      <div style={{ display: "flex", flexDirection: "column", gap: 5, marginBottom: bodyRows.length ? 10 : 0 }}>
                        {proseLines.map((pl, idx) => (
                          <div key={idx} style={{ fontSize: 11.5, color: "#cbd5e1", lineHeight: 1.5 }}>
                            {pl.replace(/\*\*/g, "").replace(/`/g, "")}
                          </div>
                        ))}
                      </div>
                    )}
                    {bodyRows.length > 0 && (
                      <div style={{ overflowX: "auto" }}>
                        <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 11 }}>
                          <thead>
                            <tr>
                              {headerRow.map((h, i) => (
                                <th
                                  key={i}
                                  style={{
                                    textAlign: "left",
                                    padding: "6px 8px",
                                    borderBottom: "1px solid rgba(94, 234, 212, 0.22)",
                                    color: "var(--teal-dim)",
                                    fontSize: 9.5,
                                    letterSpacing: "0.1em",
                                    textTransform: "uppercase",
                                  }}
                                >
                                  {h}
                                </th>
                              ))}
                            </tr>
                          </thead>
                          <tbody>
                            {bodyRows.map((row, ri) => (
                              <tr key={ri} style={{ borderBottom: "1px solid rgba(94, 234, 212, 0.08)" }}>
                                {row.map((cell, ci) => (
                                  <td
                                    key={ci}
                                    style={{
                                      padding: "7px 8px",
                                      verticalAlign: "top",
                                      color: ci === 0 ? "var(--teal-bright)" : "#cbd5e1",
                                      fontFamily: ci === 0 ? "Consolas, monospace" : "inherit",
                                      fontSize: ci === 0 ? 11 : 11.5,
                                      lineHeight: 1.45,
                                    }}
                                  >
                                    {cell.replace(/\*\*/g, "").replace(/`/g, "")}
                                  </td>
                                ))}
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    )}
                  </div>
                );
              })}
          </>
        )}
      </div>
    </div>
  );
};
