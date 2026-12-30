import React, { useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  Atom,
  BookOpen,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  FolderOpen,
  HardDrive,
  Headphones,
  Layers,
  Loader2,
  Lock,
  Radio,
  Rocket,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Volume2,
  Wrench,
  XCircle,
} from "lucide-react";
import { JarvisCore3D } from "./JarvisCore3D";
import {
  AetherConfigData,
  GameLinkStatus,
  LauncherPingResult,
  LauncherPreflightData,
  OrbStyle,
  VoiceOption,
} from "../types";

type LauncherTab = "preflight" | "setup" | "how" | "limits" | "usecases";

interface LauncherExperienceProps {
  config: AetherConfigData | null;
  gameLink: GameLinkStatus;
  voices: VoiceOption[];
  voicesNote: string | null;
  orbStyle: OrbStyle;
  speaking: boolean;
  audioLevelRef: React.MutableRefObject<number>;
  audioFreqRef: React.MutableRefObject<Uint8Array | null>;
  onCycleOrbStyle: () => void;
  onSaveConfig: (patch: Record<string, unknown>) => Promise<void>;
  onRefreshVoices: (providerOverride?: string) => Promise<void>;
  onTestVoice: (customLine?: string) => void;
  onLaunch: (runCalibrationAfter: boolean) => void;
}

const FLOATING_MOTES = [
  { left: "8%", top: "78%", size: 4, dur: "11s", delay: "0s" },
  { left: "16%", top: "64%", size: 3, dur: "14s", delay: "-3s" },
  { left: "24%", top: "84%", size: 5, dur: "12s", delay: "-6s" },
  { left: "32%", top: "72%", size: 3, dur: "16s", delay: "-2s" },
  { left: "44%", top: "88%", size: 4, dur: "13s", delay: "-8s" },
  { left: "58%", top: "80%", size: 3, dur: "15s", delay: "-4s" },
  { left: "72%", top: "86%", size: 5, dur: "12.5s", delay: "-9s" },
  { left: "84%", top: "74%", size: 3, dur: "14.5s", delay: "-1.5s" },
  { left: "92%", top: "82%", size: 4, dur: "11.5s", delay: "-5s" },
  { left: "21%", top: "48%", size: 3, dur: "17s", delay: "-10s" },
];

const ORB_NAMES: Record<OrbStyle, string> = {
  dissolved_atoms: "Dissolved Atomic Cloud",
  classic_aether: "Classic Aether Ribbon",
  quantum_nebula: "Quantum Stardust Mist",
  tars_lattice: "TARS Harmonic Matrix",
};

const USE_CASE_CARDS = [
  {
    title: "Volatile Quantanium & Mining",
    tag: "Mining Loop",
    desc: "Auto-runs fracture difficulty math for Prospector/MOLE, starts a 15-minute volatile Quantanium detonation countdown with audio callouts, and tracks refinery pickup orders.",
    quote: "Hey Aether, analyze a 9,200 mass Quantanium rock at 42% resistance and start the Quantanium timer for 32 SCU.",
  },
  {
    title: "Multi-Crew Hauling & Crew Payouts",
    tag: "Trade & Cargo",
    desc: "Pulls live UEX commodity profit routes by cargo SCU, calculates exact Mo.Trader 0.5% transfer-fee crew splits for everyone aboard, and logs net aUEC to your Pilot Logbook.",
    quote: "Hey Aether, best cargo route for 128 SCU with 400k budget, then split 1.2 million aUEC among the crew.",
  },
  {
    title: "Bounty Hunting & KOS Stowaway Radar",
    tag: "Combat & Security",
    desc: "Advises weakpoints and threat tier across 28 Star Citizen hulls, maintains your SQLite KOS dossier, and screams an instant alert if a flagged pirate boards your ship channel.",
    quote: "Hey Aether, threat briefing on a Corsair, and run Red Alert macro.",
  },
  {
    title: "30k Stall Survival & Corpse Recovery",
    tag: "SC Survival",
    desc: "Detects live server replication stalls (warning you NOT to Alt+F4 so shard recovery stows your ship) and bookmarks your exact death/corpse marker on the 3D Holo-Deck.",
    quote: "Hey Aether, where did I die and what is our current shard?",
  },
  {
    title: "Zero-Knowledge Encrypted Squad Lobby",
    tag: "Multiplayer",
    desc: "Share a single AES-256-GCM invite code with friends to stream shields, hull, ammo, and distress alerts across your 3D Holo-Deck without ever exposing private AI chats.",
    quote: "Hey Aether, how are Steve's shields looking over in Pyro?",
  },
  {
    title: "Long-Haul Quantum Radio & Fixer Ops",
    tag: "Emergent Gameplay",
    desc: "When in-game contracts bug out, AETHER's Fixer generates multi-leg Stanton/Pyro/Nyx sandbox ops tracked via Game.log — plus Star Citizen lore & trivia during long jumps.",
    quote: "Hey Aether, give me a Fixer contract in Pyro and spin up Star Citizen trivia for the jump.",
  },
];

export const LauncherExperience: React.FC<LauncherExperienceProps> = ({
  config,
  gameLink,
  voices,
  voicesNote,
  orbStyle,
  speaking,
  audioLevelRef,
  audioFreqRef,
  onCycleOrbStyle,
  onSaveConfig,
  onRefreshVoices,
  onTestVoice,
  onLaunch,
}) => {
  const [tab, setTab] = useState<LauncherTab>("preflight");
  const [preflight, setPreflight] = useState<LauncherPreflightData | null>(null);
  const [loadingPreflight, setLoadingPreflight] = useState(false);

  const [provider, setProvider] = useState<string>(config?.llm_provider || "player2");
  const [openRouterKeyInput, setOpenRouterKeyInput] = useState("");
  const [openRouterModelInput, setOpenRouterModelInput] = useState(
    config?.openrouter_model || "anthropic/claude-3.7-sonnet"
  );
  const [ttsProvider, setTtsProvider] = useState<string>(config?.tts_provider || "player2_elevenlabs");
  const [elevenKeyInput, setElevenKeyInput] = useState("");
  const [selectedVoiceId, setSelectedVoiceId] = useState<string>(config?.elevenlabs_voice_id || "");

  const [pinging, setPinging] = useState(false);
  const [pingResult, setPingResult] = useState<LauncherPingResult | null>(null);
  const [voiceTested, setVoiceTested] = useState(false);
  const [installDir, setInstallDir] = useState<string>("");
  const [installDirInitialized, setInstallDirInitialized] = useState<boolean>(false);
  const [portableDataInDir, setPortableDataInDir] = useState<boolean>(true);
  const [createDesktopShortcut, setCreateDesktopShortcut] = useState<boolean>(true);
  const [createStartMenuShortcut, setCreateStartMenuShortcut] = useState<boolean>(true);
  const [registerWindowsApp, setRegisterWindowsApp] = useState<boolean>(true);
  const [browsingFolder, setBrowsingFolder] = useState(false);
  const [browseNote, setBrowseNote] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installResult, setInstallResult] = useState<{
    ok: boolean;
    detail: string;
    install_dir?: string;
    exe_path?: string;
    data_dir?: string;
    uninstaller_path?: string;
  } | null>(null);
  const [grpcBusy, setGrpcBusy] = useState(false);
  const [grpcNote, setGrpcNote] = useState<string | null>(null);
  const [oauthNote, setOauthNote] = useState<string | null>(null);
  const [jevEnabled, setJevEnabled] = useState<boolean>(config?.jev_enabled ?? true);
  const [jevModel, setJevModel] = useState<string>(config?.jev_model || "typesafe/jev-1.14");
  const [jevTesting, setJevTesting] = useState(false);
  const [jevTestResult, setJevTestResult] = useState<string | null>(null);
  const [whisperState, setWhisperState] = useState<any>(config?.local_whisper || null);
  const [whisperBusy, setWhisperBusy] = useState(false);
  const [whisperNote, setWhisperNote] = useState<string | null>(null);
  const [showOnStartup, setShowOnStartup] = useState<boolean>(config?.show_launcher_on_startup ?? true);

  const fetchPreflight = async () => {
    setLoadingPreflight(true);
    try {
      const res = await fetch("/api/launcher/preflight");
      if (res.ok) {
        const data: LauncherPreflightData = await res.json();
        setPreflight(data);
        setShowOnStartup(data.show_launcher_on_startup);
        if (!installDirInitialized && data.install) {
          setInstallDir(data.install.installed_dir || data.install.recommended_install_dir || "");
          if (data.install.installed_exe_exists) {
            setPortableDataInDir(data.install.portable_data_active);
          }
          setInstallDirInitialized(true);
        }
      }
    } catch {
      // Backend still booting
    } finally {
      setLoadingPreflight(false);
    }
  };

  useEffect(() => {
    void fetchPreflight();
    fetch("/api/audio/whisper/status")
      .then((r) => (r.ok ? r.json() : null))
      .then((d) => {
        if (d) setWhisperState(d);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!config) return;
    setProvider(config.llm_provider || "player2");
    setOpenRouterModelInput(config.openrouter_model || "anthropic/claude-3.7-sonnet");
    setJevEnabled(config.jev_enabled ?? true);
    setJevModel(config.jev_model || "typesafe/jev-1.14");
    setTtsProvider(config.tts_provider || "player2_elevenlabs");
    setSelectedVoiceId(config.elevenlabs_voice_id || "");
    if (typeof config.show_launcher_on_startup === "boolean") {
      setShowOnStartup(config.show_launcher_on_startup);
    }
  }, [config]);

  const handleProviderSelect = async (nextProv: string) => {
    setProvider(nextProv);
    setPingResult(null);
    await onSaveConfig({ llm_provider: nextProv });
    void fetchPreflight();
  };

  const handleSaveOpenRouterKey = async (preserveProvider = false) => {
    const clean = openRouterKeyInput.trim();
    if (!clean) return;
    const patch: Record<string, unknown> = {
      openrouter_api_key: clean,
      jev_enabled: preserveProvider ? true : jevEnabled,
      jev_model: jevModel.trim() || "typesafe/jev-1.14",
    };
    if (!preserveProvider || provider === "openrouter") {
      patch.llm_provider = "openrouter";
      patch.openrouter_model = openRouterModelInput.trim() || "anthropic/claude-3.7-sonnet";
    }
    await onSaveConfig(patch);
    setOpenRouterKeyInput("");
    void fetchPreflight();
  };

  const handleTestJev = async () => {
    setJevTesting(true);
    setJevTestResult(null);
    try {
      const patch: Record<string, unknown> = {
        jev_enabled: jevEnabled,
        jev_model: jevModel.trim() || "typesafe/jev-1.14",
      };
      if (openRouterKeyInput.trim()) {
        patch.openrouter_api_key = openRouterKeyInput.trim();
      }
      await onSaveConfig(patch);
      setOpenRouterKeyInput("");
      const res = await fetch("/api/llm/jev/test", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ utterance: "Show me my buddy's ship at Grim HEX" }),
      });
      const data = await res.json();
      if (data.ok && data.decision) {
        setJevTestResult(
          `Jev OK (${data.decision.latency_ms}ms): "${data.decision.intent}" (${Math.round((data.decision.confidence || 0) * 100)}% conf)`
        );
      } else {
        setJevTestResult(data.error || "Jev test returned no decision.");
      }
    } catch {
      setJevTestResult("Network error reaching /api/llm/jev/test.");
    } finally {
      setJevTesting(false);
    }
  };

  const handleOpenRouterOAuth = async () => {
    setOauthNote("Opening OpenRouter OAuth PKCE in browser...");
    try {
      const res = await fetch("/api/llm/openrouter/auth/start");
      if (res.ok) {
        const data = await res.json();
        if (data.auth_url) {
          window.open(data.auth_url, "_blank", "noopener,noreferrer");
          setOauthNote("Complete login in your browser — AETHER encrypts your key via Windows DPAPI automatically.");
        }
      }
    } catch {
      setOauthNote("Could not start OpenRouter OAuth flow.");
    }
  };

  const handlePingAI = async () => {
    setPinging(true);
    setPingResult(null);
    try {
      const payload: Record<string, string> = { provider };
      if (provider === "openrouter") {
        payload.model = openRouterModelInput.trim() || "anthropic/claude-3.7-sonnet";
        if (openRouterKeyInput.trim()) {
          payload.api_key_override = openRouterKeyInput.trim();
        }
      }
      const res = await fetch("/api/launcher/ping-llm", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      if (res.ok) {
        const result: LauncherPingResult = await res.json();
        setPingResult(result);
        // Save the pasted key automatically if it passed a live ping!
        if (result.ok && provider === "openrouter" && openRouterKeyInput.trim()) {
          await handleSaveOpenRouterKey();
        }
      } else {
        setPingResult({
          ok: false,
          provider,
          model: "",
          latency_ms: 0,
          detail: `Pre-flight ping returned HTTP ${res.status}.`,
        });
      }
    } catch {
      setPingResult({
        ok: false,
        provider,
        model: "",
        latency_ms: 0,
        detail: "Could not reach AETHER local backend on 127.0.0.1.",
      });
    } finally {
      setPinging(false);
    }
  };

  const handleTtsProviderChange = async (nextTts: string) => {
    setTtsProvider(nextTts);
    await onSaveConfig({ tts_provider: nextTts, tts_enabled: true });
    await onRefreshVoices(nextTts);
    void fetchPreflight();
  };

  const handleVoiceSelect = async (voiceId: string) => {
    setSelectedVoiceId(voiceId);
    await onSaveConfig({ elevenlabs_voice_id: voiceId });
  };

  const handleSaveElevenKey = async () => {
    const clean = elevenKeyInput.trim();
    if (!clean) return;
    await onSaveConfig({ tts_provider: "elevenlabs_direct", elevenlabs_api_key: clean, tts_enabled: true });
    setElevenKeyInput("");
    await onRefreshVoices("elevenlabs_direct");
    void fetchPreflight();
  };

  const handleVoiceTest = () => {
    setVoiceTested(true);
    const aiName = config?.persona?.ai_name || "Aether";
    const pilotName = config?.persona?.pilot_name || "Commander";
    onTestVoice(
      `Pre-flight voice check online, ${pilotName}. ${aiName} acoustic synthesis and holographic core are calibrated for departure.`
    );
  };

  const handleBrowseInstallFolder = async () => {
    setBrowsingFolder(true);
    setBrowseNote(null);
    try {
      const res = await fetch("/api/launcher/browse-folder", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ initial_dir: installDir }),
      });
      if (res.ok) {
        const data = await res.json();
        if (data.ok && data.path) {
          setInstallDir(data.path);
          setBrowseNote(data.detail || `Selected ${data.path}`);
          setInstallResult(null);
        } else if (!data.cancelled) {
          setBrowseNote(data.detail || "Could not open Windows folder dialog.");
        }
      }
    } catch {
      setBrowseNote("Could not reach backend folder picker.");
    } finally {
      setBrowsingFolder(false);
    }
  };

  const handleInstallToFolder = async () => {
    setInstalling(true);
    setInstallResult(null);
    try {
      const res = await fetch("/api/launcher/install", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          target_dir: installDir,
          portable_data_in_install_dir: portableDataInDir,
          create_desktop_shortcut: createDesktopShortcut,
          create_start_menu_shortcut: createStartMenuShortcut,
          register_windows_app: registerWindowsApp,
        }),
      });
      const data = await res.json();
      if (res.ok && data.ok) {
        setInstallResult(data);
        if (data.install_dir) setInstallDir(data.install_dir);
        void fetchPreflight();
      } else {
        setInstallResult({
          ok: false,
          detail: data.detail || `Installation failed (HTTP ${res.status}).`,
        });
      }
    } catch {
      setInstallResult({ ok: false, detail: "Failed to communicate with AETHER installer endpoint." });
    } finally {
      setInstalling(false);
    }
  };

  const handleOpenInstallFolder = async (folderPath: string) => {
    if (!folderPath) return;
    try {
      await fetch("/api/launcher/open-folder", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ path: folderPath }),
      });
    } catch {
      // ignore
    }
  };

  const handleEnableGrpcEnv = async () => {
    setGrpcBusy(true);
    setGrpcNote(null);
    try {
      const res = await fetch("/api/launcher/enable-grpc-env", { method: "POST" });
      if (res.ok) {
        const data = await res.json();
        setGrpcNote(data.detail);
        void fetchPreflight();
      }
    } catch {
      setGrpcNote("Could not set GRPC_CLIENT_SERVER_ENABLED.");
    } finally {
      setGrpcBusy(false);
    }
  };

  const handleToggleShowOnStartup = async (checked: boolean) => {
    setShowOnStartup(checked);
    await onSaveConfig({ show_launcher_on_startup: checked });
  };

  const orbMood = pinging
    ? "CALIBRATING"
    : pingResult
      ? pingResult.ok
        ? "HAPPY"
        : "ALERT"
      : speaking
        ? "CALM"
        : "CALM";

  const aiName = config?.persona?.ai_name || "Aether";
  const scGamelog = preflight?.star_citizen?.gamelog || config?.gamelog;
  const scKeybinds = preflight?.star_citizen?.keybinds || config?.keybinds;

  return (
    <div className="launcher-shell" data-testid="aether-launcher">
      {/* Repeating Orbital Radar & Floating Atomic Motes matching the Main Core Screen */}
      <div className="launcher-bg-fx" aria-hidden="true">
        <div className="launcher-orbit-ring ring-outer" />
        <div className="launcher-orbit-ring ring-mid" />
        <div className="launcher-orbit-ring ring-inner" />
        {FLOATING_MOTES.map((m, idx) => (
          <span
            key={idx}
            className="launcher-mote"
            style={{
              left: m.left,
              top: m.top,
              width: m.size,
              height: m.size,
              animationDuration: m.dur,
              animationDelay: m.delay,
            }}
          />
        ))}
      </div>

      <div className="launcher-frame">
        {/* === LEFT PANE: LIVE 3D AVATAR HERO CHAMBER === */}
        <aside className="launcher-avatar-pane">
          <div className="launcher-brand-head">
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <span className={`ambient-dot game-${gameLink.state}`} />
              <span style={{ fontSize: 11, letterSpacing: "0.24em", textTransform: "uppercase", color: "#ccfbf1", fontWeight: 600 }}>
                {aiName}
              </span>
            </div>
            <span className="launcher-version-pill">
              {preflight?.is_frozen_exe ? "DESKTOP EXE" : "DEV MODE"} · v{preflight?.version || "0.10.0"}
            </span>
          </div>

          <div style={{ display: "flex", flexDirection: "column", alignItems: "center", width: "100%" }}>
            <div className="launcher-orb-chamber">
              <div className="launcher-orb-pulse" />
              <div className="launcher-orb-pulse delay" />
              <div className="launcher-orb-mask">
                <JarvisCore3D
                  mood={orbMood}
                  speaking={speaking}
                  listening={pinging}
                  variant={orbStyle}
                  audioLevelRef={audioLevelRef}
                  audioFreqRef={audioFreqRef}
                  showReflection={false}
                />
              </div>
            </div>
            <div className="launcher-orb-floor" />

            <div className="launcher-avatar-caption" style={{ marginTop: 10 }}>
              <div className="launcher-avatar-title">PRE-FLIGHT DECK</div>
              <div className="launcher-avatar-sub">
                {pinging
                  ? "Handshaking with AI brain provider..."
                  : speaking
                    ? "Acoustic vocal matrix active — avatar synced to live FFT."
                    : pingResult?.ok
                      ? `Neural link verified (${pingResult.latency_ms} ms) — cleared for launch.`
                      : "100% EAC-safe Star Citizen voice co-pilot, Hybrid RAG memory & 3D Holo-Deck."}
              </div>
            </div>
          </div>

          <div style={{ width: "100%", display: "flex", flexDirection: "column", gap: 8 }}>
            <button
              type="button"
              className="avatar-btn"
              onClick={onCycleOrbStyle}
              style={{ width: "100%", fontSize: 10 }}
              title="Cycle AETHER's live 3D avatar design"
            >
              <Atom size={13} />
              <span>Avatar: {ORB_NAMES[orbStyle]}</span>
            </button>

            <div
              className="launcher-check-row"
              style={{ fontSize: 10.5, cursor: "pointer" }}
              onClick={() => setTab("setup")}
              title="Click to choose where AETHER is installed"
            >
              <span style={{ color: "var(--text-muted)" }}>Install Folder</span>
              <span className={`launcher-badge ${preflight?.install?.installed_exe_exists ? "ok" : "warn"}`}>
                {preflight?.install?.installed_exe_exists ? "Installed" : "Choose Path"}
              </span>
            </div>
            <div className="launcher-check-row" style={{ fontSize: 10.5 }}>
              <span style={{ color: "var(--text-muted)" }}>EAC Safety Mode</span>
              <span className="launcher-badge ok">100% Read-Only</span>
            </div>
            <div className="launcher-check-row" style={{ fontSize: 10.5 }}>
              <span style={{ color: "var(--text-muted)" }}>Star Citizen Link</span>
              <span className={`launcher-badge ${gameLink.state === "green" ? "ok" : gameLink.state === "yellow" ? "warn" : ""}`}>
                {gameLink.state === "green" ? "gRPC Live" : gameLink.exe_running ? "SC Running" : gameLink.exe_configured ? "Installed" : "Auto-Scan"}
              </span>
            </div>
          </div>
        </aside>

        {/* === RIGHT PANE: GUIDED LAUNCHER CONSOLE === */}
        <section className="launcher-console-pane">
          <nav className="launcher-nav" aria-label="Launcher guide sections">
            <button
              type="button"
              className={`avatar-tab ${tab === "preflight" ? "active" : ""}`}
              onClick={() => setTab("preflight")}
            >
              <Activity size={13} />
              <span>Pre-Flight &amp; Ping</span>
            </button>
            <button
              type="button"
              className={`avatar-tab ${tab === "setup" ? "active" : ""}`}
              onClick={() => setTab("setup")}
            >
              <Download size={13} />
              <span>Install &amp; Setup</span>
            </button>
            <button
              type="button"
              className={`avatar-tab ${tab === "how" ? "active" : ""}`}
              onClick={() => setTab("how")}
            >
              <Layers size={13} />
              <span>How It Works</span>
            </button>
            <button
              type="button"
              className={`avatar-tab ${tab === "limits" ? "active" : ""}`}
              onClick={() => setTab("limits")}
            >
              <ShieldCheck size={13} />
              <span>Can &amp; Cannot Do</span>
            </button>
            <button
              type="button"
              className={`avatar-tab ${tab === "usecases" ? "active" : ""}`}
              onClick={() => setTab("usecases")}
            >
              <Sparkles size={13} />
              <span>Use Cases</span>
            </button>
          </nav>

          <div className="launcher-body">
            {/* ========== TAB 1: PRE-FLIGHT, AI PROVIDER PING & VOICE TEST ========== */}
            {tab === "preflight" && (
              <>
                <div className="launcher-grid-2">
                  {/* AI Provider Ping Card */}
                  <div className="launcher-card">
                    <div className="launcher-card-head">
                      <div className="launcher-card-title">
                        <Cpu size={14} />
                        <span>1. AI Brain Provider Ping</span>
                      </div>
                      {pingResult ? (
                        <span className={`launcher-badge ${pingResult.ok ? "ok" : "err"}`}>
                          {pingResult.ok ? `ONLINE · ${pingResult.latency_ms}ms` : "OFFLINE"}
                        </span>
                      ) : (
                        <span className="launcher-badge">Not Pinged</span>
                      )}
                    </div>

                    <div className="field-group">
                      <label>LLM Brain Service</label>
                      <select
                        className="select-input"
                        value={provider}
                        onChange={(e) => void handleProviderSelect(e.target.value)}
                      >
                        <option value="player2">Player2 Desktop App (Local, Zero API Keys)</option>
                        <option value="openrouter">OpenRouter (1-Click OAuth or API Key)</option>
                        <option value="demo">Offline Demo Co-Pilot (Free, Zero Cloud)</option>
                      </select>
                    </div>

                    {provider === "openrouter" && (
                      <div style={{ display: "flex", flexDirection: "column", gap: 7, marginBottom: 10 }}>
                        <div style={{ display: "flex", gap: 6 }}>
                          <input
                            className="text-input"
                            type="password"
                            placeholder={
                              config?.openrouter_api_key_set
                                ? "OpenRouter key saved (DPAPI encrypted) — paste to replace"
                                : "Paste sk-or-v1-... key"
                            }
                            value={openRouterKeyInput}
                            onChange={(e) => setOpenRouterKeyInput(e.target.value)}
                          />
                          {openRouterKeyInput.trim() && (
                            <button
                              type="button"
                              className="avatar-btn"
                              onClick={() => void handleSaveOpenRouterKey()}
                              style={{ padding: "6px 10px", fontSize: 10 }}
                            >
                              Save
                            </button>
                          )}
                        </div>
                        <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                          <input
                            className="text-input"
                            placeholder="Model ID (e.g. google/gemini-2.5-flash)"
                            value={openRouterModelInput}
                            onChange={(e) => setOpenRouterModelInput(e.target.value)}
                            onBlur={() => void onSaveConfig({ openrouter_model: openRouterModelInput.trim() })}
                          />
                          <button
                            type="button"
                            className="avatar-btn"
                            onClick={() => void handleOpenRouterOAuth()}
                            style={{ padding: "7px 10px", fontSize: 10, whiteSpace: "nowrap" }}
                          >
                            <ExternalLink size={12} />
                            <span>OAuth</span>
                          </button>
                        </div>
                        {oauthNote && <div style={{ fontSize: 10.5, color: "#99f6e4" }}>{oauthNote}</div>}
                      </div>
                    )}

                    <button
                      type="button"
                      data-testid="launcher-ping-btn"
                      className={`avatar-btn ${
                        pinging ? "state-busy" : pingResult ? (pingResult.ok ? "state-ok" : "state-err") : ""
                      }`}
                      onClick={() => void handlePingAI()}
                      disabled={pinging}
                      style={{ width: "100%" }}
                    >
                      {pinging ? <Loader2 size={14} className="spin" /> : <Radio size={14} />}
                      <span>{pinging ? "Pinging AI Provider..." : "Ping AI Provider"}</span>
                    </button>

                    {pingResult && (
                      <div
                        style={{
                          marginTop: 10,
                          padding: "8px 10px",
                          borderRadius: 9,
                          background: pingResult.ok ? "rgba(5, 34, 25, 0.72)" : "rgba(42, 10, 14, 0.72)",
                          border: `1px solid ${pingResult.ok ? "rgba(52, 211, 153, 0.35)" : "rgba(248, 113, 113, 0.38)"}`,
                          fontSize: 11,
                          color: pingResult.ok ? "#d1fae5" : "#fecaca",
                        }}
                      >
                        <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
                          {pingResult.ok ? <CheckCircle2 size={13} color="#34d399" /> : <XCircle size={13} color="#f87171" />}
                          <span>{pingResult.model || pingResult.provider.toUpperCase()}</span>
                        </div>
                        <div style={{ marginTop: 4, opacity: 0.92 }}>{pingResult.detail}</div>
                        {pingResult.reply_preview && (
                          <div style={{ marginTop: 4, fontSize: 10.5, color: "#6ee7b7" }}>
                            Reply: “{pingResult.reply_preview}”
                          </div>
                        )}
                      </div>
                    )}

                    {/* Parallel OpenRouter JEV Co-Processor (runs simultaneously WITH Player2!) */}
                    <div
                      style={{
                        marginTop: 10,
                        padding: "8px 10px",
                        borderRadius: 9,
                        background: "rgba(5, 22, 28, 0.72)",
                        border: "1px solid rgba(56, 189, 248, 0.28)",
                      }}
                    >
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                        <label style={{ display: "flex", alignItems: "center", gap: 7, margin: 0, cursor: "pointer", fontSize: 11, color: "#e0f2fe" }}>
                          <input
                            type="checkbox"
                            checked={jevEnabled}
                            onChange={(e) => {
                              const next = e.target.checked;
                              setJevEnabled(next);
                              void onSaveConfig({ jev_enabled: next });
                            }}
                          />
                          <strong>Parallel JEV Router (OpenRouter)</strong>
                        </label>
                        <span
                          className={`launcher-badge ${
                            jevEnabled && (config?.openrouter_api_key_set || preflight?.ai_provider?.openrouter_key_set)
                              ? "ok"
                              : jevEnabled
                                ? "warn"
                                : ""
                          }`}
                        >
                          {provider === "player2" && jevEnabled
                            ? config?.openrouter_api_key_set || preflight?.ai_provider?.openrouter_key_set
                              ? "PLAYER2 + JEV ACTIVE"
                              : "NEED OR KEY FOR JEV"
                            : jevEnabled
                              ? "JEV ON"
                              : "JEV OFF"}
                        </span>
                      </div>
                      <div style={{ fontSize: 10, color: "var(--text-muted)", marginTop: 4, lineHeight: 1.35 }}>
                        Runs <code>typesafe/jev-1.14</code> in parallel alongside Player2 to classify buddy/ship/map intents without replacing Player2 as your spoken co-pilot.
                      </div>
                      {jevEnabled && provider !== "openrouter" && (
                        <div style={{ display: "flex", gap: 5, marginTop: 6, flexWrap: "wrap" }}>
                          <input
                            className="text-input"
                            style={{ flex: 1, minWidth: 140 }}
                            type="password"
                            placeholder={
                              config?.openrouter_api_key_set || preflight?.ai_provider?.openrouter_key_set
                                ? "OpenRouter key saved (DPAPI) for JEV"
                                : "sk-or-v1-... (keeps Player2 active)"
                            }
                            value={openRouterKeyInput}
                            onChange={(e) => setOpenRouterKeyInput(e.target.value)}
                          />
                          {openRouterKeyInput.trim() && (
                            <button
                              type="button"
                              className="avatar-btn"
                              onClick={() => void handleSaveOpenRouterKey(true)}
                              style={{ padding: "5px 9px", fontSize: 10 }}
                            >
                              Save for JEV
                            </button>
                          )}
                          <button
                            type="button"
                            className="avatar-btn"
                            onClick={() => void handleOpenRouterOAuth()}
                            style={{ padding: "5px 9px", fontSize: 10 }}
                          >
                            OR OAuth
                          </button>
                        </div>
                      )}
                      {jevEnabled && (
                        <div style={{ display: "flex", gap: 6, alignItems: "center", marginTop: 6, flexWrap: "wrap" }}>
                          <button
                            type="button"
                            className="avatar-btn"
                            disabled={jevTesting}
                            onClick={() => void handleTestJev()}
                            style={{ padding: "4px 10px", fontSize: 9.5 }}
                          >
                            {jevTesting ? "Testing JEV..." : "Test JEV Decisions"}
                          </button>
                          {jevTestResult && (
                            <span style={{ fontSize: 10, color: jevTestResult.startsWith("Jev OK") ? "#6ee7b7" : "#fca5a5" }}>
                              {jevTestResult}
                            </span>
                          )}
                        </div>
                      )}
                    </div>
                  </div>

                  {/* Voice Synthesizer & Live Voice Test Card */}
                  <div className="launcher-card">
                    <div className="launcher-card-head">
                      <div className="launcher-card-title">
                        <Headphones size={14} />
                        <span>2. Voice Matrix &amp; Audio Test</span>
                      </div>
                      <span className={`launcher-badge ${speaking ? "ok" : voiceTested ? "ok" : ""}`}>
                        {speaking ? "SPEAKING LIVE" : voiceTested ? "TESTED" : "Ready"}
                      </span>
                    </div>

                    <div className="field-group">
                      <label>Voice Synthesis Engine</label>
                      <select
                        className="select-input"
                        value={ttsProvider}
                        onChange={(e) => void handleTtsProviderChange(e.target.value)}
                      >
                        <option value="player2_elevenlabs">Player2 ElevenLabs (Included w/ Player2)</option>
                        <option value="elevenlabs_direct">Own ElevenLabs Account (API Key)</option>
                        <option value="windows_native">Windows Native SAPI (Free · Offline · $0)</option>
                        <option value="browser">Browser Speech (Fallback)</option>
                      </select>
                    </div>

                    {ttsProvider === "elevenlabs_direct" && (
                      <div style={{ display: "flex", gap: 6, marginBottom: 10 }}>
                        <input
                          className="text-input"
                          type="password"
                          placeholder={
                            config?.elevenlabs_api_key_set
                              ? "ElevenLabs key saved (DPAPI) — paste to replace"
                              : "Paste ElevenLabs xi-api-key"
                          }
                          value={elevenKeyInput}
                          onChange={(e) => setElevenKeyInput(e.target.value)}
                        />
                        {elevenKeyInput.trim() && (
                          <button
                            type="button"
                            className="avatar-btn"
                            onClick={() => void handleSaveElevenKey()}
                            style={{ padding: "6px 10px", fontSize: 10 }}
                          >
                            Save
                          </button>
                        )}
                      </div>
                    )}

                    {ttsProvider !== "browser" && voices.length > 0 && (
                      <div className="field-group">
                        <label>Active Co-Pilot Voice ({voices.length} available)</label>
                        <select
                          className="select-input"
                          value={selectedVoiceId}
                          onChange={(e) => void handleVoiceSelect(e.target.value)}
                        >
                          {voices.map((v) => (
                            <option key={v.voice_id} value={v.voice_id}>
                              {v.display_name || v.name} {v.accent ? `(${v.accent})` : ""}
                            </option>
                          ))}
                        </select>
                      </div>
                    )}

                    <button
                      type="button"
                      data-testid="launcher-voice-btn"
                      className={`avatar-btn ${speaking ? "state-busy" : voiceTested ? "state-ok" : ""}`}
                      onClick={handleVoiceTest}
                      style={{ width: "100%" }}
                    >
                      <Volume2 size={14} />
                      <span>{speaking ? "Playing Acoustic Test..." : "Test Voice & Watch Orb React"}</span>
                    </button>

                    <div style={{ marginTop: 9, fontSize: 11, color: "var(--text-muted)" }}>
                      {voicesNote
                        ? voicesNote
                        : "Clicking Test Voice fires real audio through ElevenLabs or Windows Native SAPI and drives the 3D avatar's live Web Audio FFT."}
                    </div>

                    <div
                      style={{
                        marginTop: 10,
                        paddingTop: 8,
                        borderTop: "1px solid rgba(94, 234, 212, 0.14)",
                        display: "flex",
                        justifyContent: "space-between",
                        alignItems: "center",
                        gap: 8,
                        flexWrap: "wrap",
                      }}
                    >
                      <div style={{ fontSize: 10.5, color: "#cbd5e1" }}>
                        <strong>Offline Mic STT (Whisper.cpp):</strong>{" "}
                        <span style={{ color: whisperState?.ready ? "#6ee7b7" : "#fbbf24" }}>
                          {whisperState?.ready
                            ? "Ready Offline ($0)"
                            : whisperState?.model_ready
                              ? "Model Cached"
                              : "Optional 75 MB Model"}
                        </span>
                      </div>
                      <button
                        type="button"
                        className="avatar-btn"
                        disabled={whisperBusy}
                        style={{ padding: "4px 10px", fontSize: 9.5 }}
                        onClick={async () => {
                          setWhisperBusy(true);
                          setWhisperNote(null);
                          try {
                            const res = await fetch("/api/audio/whisper/download-model", {
                              method: "POST",
                              headers: { "Content-Type": "application/json" },
                              body: JSON.stringify({ model: "tiny.en" }),
                            });
                            const d = await res.json();
                            setWhisperNote(d.detail || (d.ok ? "Whisper tiny.en model downloaded." : "Download failed."));
                            const stR = await fetch("/api/audio/whisper/status");
                            if (stR.ok) setWhisperState(await stR.json());
                          } catch {
                            setWhisperNote("Offline download unavailable right now.");
                          } finally {
                            setWhisperBusy(false);
                          }
                        }}
                      >
                        <Download size={10} />
                        <span>{whisperBusy ? "Downloading..." : whisperState?.model_ready ? "Verify Whisper.cpp" : "Download tiny.en"}</span>
                      </button>
                    </div>
                    {whisperNote && (
                      <div style={{ marginTop: 4, fontSize: 10, color: "#99f6e4" }}>{whisperNote}</div>
                    )}
                  </div>
                </div>

                {/* Live Pre-Flight Telemetry & Star Citizen Auto-Detection Matrix */}
                <div className="launcher-card">
                  <div className="launcher-card-head">
                    <div className="launcher-card-title">
                      <CheckCircle2 size={14} />
                      <span>3. Star Citizen &amp; Local Environment Pre-Flight Check</span>
                    </div>
                    <button
                      type="button"
                      className="avatar-btn"
                      onClick={() => void fetchPreflight()}
                      disabled={loadingPreflight}
                      style={{ padding: "5px 10px", fontSize: 9.5 }}
                    >
                      {loadingPreflight ? <Loader2 size={11} /> : <Activity size={11} />}
                      <span>Re-Scan</span>
                    </button>
                  </div>

                  <div className="launcher-grid-2">
                    <div className="launcher-check-row">
                      <div>
                        <div style={{ fontWeight: 600 }}>StarCitizen.exe</div>
                        <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                          {gameLink.exe_configured ? gameLink.exe_path.slice(-42) : "Not found yet (configurable in Settings)"}
                        </div>
                      </div>
                      <span className={`launcher-badge ${gameLink.exe_configured ? "ok" : "warn"}`}>
                        {gameLink.exe_running ? "Running" : gameLink.exe_configured ? "Found" : "Manual"}
                      </span>
                    </div>

                    <div className="launcher-check-row">
                      <div>
                        <div style={{ fontWeight: 600 }}>Game.log Blackbox Reader</div>
                        <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                          {scGamelog?.available
                            ? `${scGamelog.shard_label || scGamelog.detected_shard || "Live"} · ${scGamelog.detected_ship || "Awaiting ship"}`
                            : "Auto-attaches when Star Citizen writes Game.log"}
                        </div>
                      </div>
                      <span className={`launcher-badge ${scGamelog?.available ? "ok" : "warn"}`}>
                        {scGamelog?.available ? "Synced" : "Standby"}
                      </span>
                    </div>

                    <div className="launcher-check-row">
                      <div>
                        <div style={{ fontWeight: 600 }}>HOSAS / actionmaps.xml</div>
                        <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                          {scKeybinds?.xml_found
                            ? `${scKeybinds.devices?.length || 0} stick(s) · ${scKeybinds.custom_rebinds_count} custom binds`
                            : "Default Star Citizen keybinds loaded"}
                        </div>
                      </div>
                      <span className={`launcher-badge ${scKeybinds?.ptt_conflicts?.length ? "warn" : "ok"}`}>
                        {scKeybinds?.ptt_conflicts?.length ? "PTT Conflict" : scKeybinds?.xml_found ? "Imported" : "Defaults"}
                      </span>
                    </div>

                    <div className="launcher-check-row">
                      <div>
                        <div style={{ fontWeight: 600 }}>Encrypted Vault &amp; Codex</div>
                        <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                          Windows DPAPI secrets · {preflight?.codex_count ?? config?.codex_count ?? 18} Star Citizen lore &amp; ship truths
                        </div>
                      </div>
                      <span className="launcher-badge ok">Locked</span>
                    </div>
                  </div>
                </div>
              </>
            )}

            {/* ========== TAB 2: INSTALLATION & SETUP GUIDE ========== */}
            {tab === "setup" && (
              <>
                <div className="launcher-card">
                  <div className="launcher-card-head">
                    <div className="launcher-card-title">
                      <HardDrive size={14} />
                      <span>Choose Installation Location</span>
                    </div>
                    <span className={`launcher-badge ${preflight?.install?.installed_exe_exists ? "ok" : "warn"}`}>
                      {preflight?.install?.installed_exe_exists ? "Installed" : "Not Installed Yet"}
                    </span>
                  </div>

                  <p style={{ color: "#cbd5e1", marginBottom: 10, fontSize: 11.5 }}>
                    Pick any folder on your PC (e.g., <code>D:\Games\AETHER</code> or <code>%LOCALAPPDATA%\Programs\AETHER</code>). AETHER installs itself cleanly with zero Python/Node dependencies and zero admin elevation required.
                  </p>

                  <div className="field-group" style={{ marginBottom: 8 }}>
                    <label htmlFor="launcher-install-dir">Destination Folder</label>
                    <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                      <input
                        id="launcher-install-dir"
                        data-testid="launcher-install-dir-input"
                        className="text-input"
                        style={{ fontFamily: "monospace", fontSize: 11.5 }}
                        placeholder="C:\Users\You\AppData\Local\Programs\AETHER"
                        value={installDir}
                        onChange={(e) => {
                          setInstallDir(e.target.value);
                          setInstallResult(null);
                        }}
                      />
                      <button
                        type="button"
                        data-testid="launcher-browse-btn"
                        className={`avatar-btn ${browsingFolder ? "state-busy" : ""}`}
                        onClick={() => void handleBrowseInstallFolder()}
                        disabled={browsingFolder}
                        style={{ whiteSpace: "nowrap", flexShrink: 0 }}
                      >
                        {browsingFolder ? <Loader2 size={13} className="spin" /> : <FolderOpen size={13} />}
                        <span>{browsingFolder ? "Waiting..." : "Browse..."}</span>
                      </button>
                    </div>
                    {browseNote && (
                      <div style={{ fontSize: 10.5, color: "#99f6e4", marginTop: 3 }}>{browseNote}</div>
                    )}
                  </div>

                  <div className="launcher-check-row" style={{ marginBottom: 10, flexDirection: "column", alignItems: "flex-start", gap: 4 }}>
                    <div style={{ fontSize: 11, color: "#cbd5e1" }}>
                      <strong style={{ color: "#5eead4" }}>Executable:</strong>{" "}
                      <code style={{ color: "#e2e8f0" }}>
                        {installDir.trim() ? `${installDir.trim().replace(/[\\/]+$/, "")}\\AETHER.exe` : "(pick a folder)"}
                      </code>
                    </div>
                    <div style={{ fontSize: 11, color: "#cbd5e1" }}>
                      <strong style={{ color: "#5eead4" }}>Memory &amp; DPAPI Vault:</strong>{" "}
                      <code style={{ color: "#99f6e4" }}>
                        {portableDataInDir && installDir.trim()
                          ? `${installDir.trim().replace(/[\\/]+$/, "")}\\data`
                          : preflight?.install?.appdata_vault_dir || "%LOCALAPPDATA%\\AETHER\\data"}
                      </code>
                    </div>
                  </div>

                  <div
                    style={{
                      display: "grid",
                      gridTemplateColumns: "repeat(auto-fit, minmax(220px, 1fr))",
                      gap: 7,
                      marginBottom: 12,
                      fontSize: 11,
                      color: "#cbd5e1",
                    }}
                  >
                    <label style={{ display: "flex", alignItems: "center", gap: 7, cursor: "pointer" }}>
                      <input
                        type="checkbox"
                        checked={portableDataInDir}
                        onChange={(e) => setPortableDataInDir(e.target.checked)}
                        style={{ accentColor: "#2dd4bf" }}
                      />
                      <span>Store settings &amp; memory inside install folder</span>
                    </label>
                    <label style={{ display: "flex", alignItems: "center", gap: 7, cursor: "pointer" }}>
                      <input
                        type="checkbox"
                        checked={createDesktopShortcut}
                        onChange={(e) => setCreateDesktopShortcut(e.target.checked)}
                        style={{ accentColor: "#2dd4bf" }}
                      />
                      <span>Create Desktop shortcut</span>
                    </label>
                    <label style={{ display: "flex", alignItems: "center", gap: 7, cursor: "pointer" }}>
                      <input
                        type="checkbox"
                        checked={createStartMenuShortcut}
                        onChange={(e) => setCreateStartMenuShortcut(e.target.checked)}
                        style={{ accentColor: "#2dd4bf" }}
                      />
                      <span>Create Start Menu shortcut</span>
                    </label>
                    <label style={{ display: "flex", alignItems: "center", gap: 7, cursor: "pointer" }}>
                      <input
                        type="checkbox"
                        checked={registerWindowsApp}
                        onChange={(e) => setRegisterWindowsApp(e.target.checked)}
                        style={{ accentColor: "#2dd4bf" }}
                      />
                      <span>Register in Windows Installed Apps + uninstaller</span>
                    </label>
                  </div>

                  <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
                    <button
                      type="button"
                      data-testid="launcher-install-btn"
                      className={`avatar-btn ${
                        installing ? "state-busy" : installResult ? (installResult.ok ? "state-ok" : "state-err") : ""
                      }`}
                      onClick={() => void handleInstallToFolder()}
                      disabled={installing || !installDir.trim()}
                    >
                      {installing ? <Loader2 size={13} className="spin" /> : <Download size={13} />}
                      <span>
                        {installing
                          ? "Installing AETHER..."
                          : preflight?.install?.installed_exe_exists &&
                              preflight.install.installed_dir.toLowerCase() === installDir.trim().toLowerCase()
                            ? "Update / Reinstall at Selected Folder"
                            : "Install AETHER to Selected Folder"}
                      </span>
                    </button>

                    {(installResult?.ok || preflight?.install?.installed_exe_exists) && (
                      <button
                        type="button"
                        className="avatar-btn"
                        onClick={() =>
                          void handleOpenInstallFolder(
                            installResult?.install_dir || preflight?.install?.installed_dir || installDir
                          )
                        }
                      >
                        <FolderOpen size={13} />
                        <span>Open Installed Folder</span>
                      </button>
                    )}
                  </div>

                  {installResult && (
                    <div
                      data-testid="launcher-install-result"
                      style={{
                        marginTop: 10,
                        padding: "9px 11px",
                        borderRadius: 10,
                        background: installResult.ok ? "rgba(5, 34, 25, 0.76)" : "rgba(42, 10, 14, 0.76)",
                        border: `1px solid ${installResult.ok ? "rgba(52, 211, 153, 0.4)" : "rgba(248, 113, 113, 0.42)"}`,
                        fontSize: 11,
                        color: installResult.ok ? "#d1fae5" : "#fecaca",
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
                        {installResult.ok ? <CheckCircle2 size={13} color="#34d399" /> : <XCircle size={13} color="#f87171" />}
                        <span>{installResult.ok ? "Installation Complete" : "Cannot Install to Selected Path"}</span>
                      </div>
                      <div style={{ marginTop: 4 }}>{installResult.detail}</div>
                    </div>
                  )}
                </div>

                <div className="launcher-grid-2">
                  <div className="launcher-card">
                    <div className="launcher-card-head">
                      <div className="launcher-card-title">
                        <Wrench size={14} />
                        <span>4-Step First-Time Setup</span>
                      </div>
                    </div>
                    <ol style={{ paddingLeft: 18, display: "flex", flexDirection: "column", gap: 8, color: "#cbd5e1" }}>
                      <li>
                        <strong>Pick an AI Brain:</strong> Install &amp; sign into the <strong>Player2 App</strong> for zero-key local AI + ElevenLabs voices, OR connect <strong>OpenRouter</strong> via 1-Click OAuth / API key on the <em>Pre-Flight</em> tab.
                      </li>
                      <li>
                        <strong>Verify Ping &amp; Voice:</strong> Click <strong>Ping AI Provider</strong> and <strong>Test Voice</strong> so you know your LLM latency and audio device work before entering the cockpit.
                      </li>
                      <li>
                        <strong>Enable Star Citizen 5.0 Telemetry:</strong> Enable <strong>Game Telemetry</strong> inside Star Citizen (<em>Options → Comms, FOIP, VR &amp; Head Tracking</em>) and paste its <strong>Passphrase</strong> in AETHER Settings → <strong>Config</strong> (or click the HKCU env helper if needed).
                      </li>
                      <li>
                        <strong>Optional Cockpit Controls:</strong> Once launched, open Settings (gear icon) → <strong>Config</strong> to opt into Foreground Keybind Dispatch or Global Push-to-Talk.
                      </li>
                    </ol>
                  </div>

                  <div className="launcher-card" style={{ display: "flex", flexDirection: "column", justifyContent: "space-between", gap: 10 }}>
                    <div>
                      <div className="launcher-card-head">
                        <div className="launcher-card-title">
                          <Radio size={14} />
                          <span>Star Citizen 5.0 Live Telemetry Setup</span>
                        </div>
                        <span className={`launcher-badge ${gameLink.auth_status === "AUTHENTICATED" ? "ok" : "warn"}`}>
                          {gameLink.auth_status === "AUTHENTICATED"
                            ? "5.0 Linked"
                            : gameLink.grpc_env_enabled
                              ? "Env On"
                              : "Setup Needed"}
                        </span>
                      </div>
                      <p style={{ color: "#cbd5e1", marginBottom: 10 }}>
                        Star Citizen 5.0 serves official local gRPC telemetry (<code>127.0.0.1:2942</code>) authenticated with a <code>Bearer &lt;passphrase&gt;</code> header. Enable Telemetry in <em>Options → Comms, FOIP, VR &amp; Head Tracking</em> and paste your passphrase in AETHER Settings → Config. Read-only <code>Game.log</code> monitoring runs automatically alongside gRPC!
                      </p>
                      <button
                        type="button"
                        className={`avatar-btn ${gameLink.grpc_env_enabled ? "state-ok" : "state-amber"}`}
                        onClick={() => void handleEnableGrpcEnv()}
                        disabled={grpcBusy}
                        style={{ width: "100%" }}
                      >
                        {grpcBusy ? <Loader2 size={13} /> : <CheckCircle2 size={13} />}
                        <span>
                          {gameLink.grpc_env_enabled
                            ? "GRPC_CLIENT_SERVER_ENABLED Active (Re-Apply)"
                            : "1-Click Enable GRPC_CLIENT_SERVER_ENABLED"}
                        </span>
                      </button>
                      {grpcNote && <div style={{ marginTop: 8, fontSize: 11, color: "#fde68a" }}>{grpcNote}</div>}
                    </div>

                    <div
                      style={{
                        padding: "9px 11px",
                        borderRadius: 10,
                        background: "rgba(32, 22, 6, 0.72)",
                        border: "1px solid rgba(251, 191, 36, 0.28)",
                        fontSize: 11,
                        color: "#fde68a",
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600, marginBottom: 3 }}>
                        <AlertTriangle size={13} />
                        <span>Windows SmartScreen Notice (Unsigned Local Build)</span>
                      </div>
                      Because this build is compiled locally without a paid EV code-signing certificate, Windows Defender SmartScreen may show “Windows protected your PC” once on a new machine. Click <strong>More info → Run anyway</strong> to trust it.
                    </div>
                  </div>
                </div>
              </>
            )}

            {/* ========== TAB 3: HOW IT WORKS ========== */}
            {tab === "how" && (
              <>
                <div className="launcher-card">
                  <div className="launcher-card-head">
                    <div className="launcher-card-title">
                      <Layers size={14} />
                      <span>Three-Authority Local Architecture (Zero Anti-Cheat Risk)</span>
                    </div>
                    <span className="launcher-badge ok">100% Localhost</span>
                  </div>
                  <div className="launcher-grid-2">
                    <div className="launcher-check-row" style={{ flexDirection: "column", alignItems: "flex-start", gap: 4 }}>
                      <strong style={{ color: "#5eead4" }}>1. Read-Only Telemetry &amp; Game.log Forensics</strong>
                      <span style={{ color: "#cbd5e1", fontSize: 11 }}>
                        Tails Star Citizen's plain-text <code>Game.log</code>, imports your real dual-HOSAS <code>actionmaps.xml</code>, monitors <code>StarCitizen.exe</code> safely, and listens for official 4.10+ local gRPC on <code>127.0.0.1:2942</code>.
                      </span>
                    </div>
                    <div className="launcher-check-row" style={{ flexDirection: "column", alignItems: "flex-start", gap: 4 }}>
                      <strong style={{ color: "#5eead4" }}>2. SQLite Hybrid RAG &amp; Anti-Hallucination Engine</strong>
                      <span style={{ color: "#cbd5e1", fontSize: 11 }}>
                        Combines FTS5 BM25 + 512d vector RRF memory, an immutable Star Citizen Codex, and a deterministic Ground-Truth Lie Detector — if you bluff about your ship or location, AETHER calls you out in character!
                      </span>
                    </div>
                    <div className="launcher-check-row" style={{ flexDirection: "column", alignItems: "flex-start", gap: 4 }}>
                      <strong style={{ color: "#5eead4" }}>3. Living TARS Personality &amp; Safety Gate</strong>
                      <span style={{ color: "#cbd5e1", fontSize: 11 }}>
                        On first calibration, AETHER rolls a persistent personality archetype with live sliders (Humor, Honesty, Sass, Skepticism). Destructive actions and LLM model switches always enforce a hard Python human confirmation gate.
                      </span>
                    </div>
                    <div className="launcher-check-row" style={{ flexDirection: "column", alignItems: "flex-start", gap: 4 }}>
                      <strong style={{ color: "#5eead4" }}>4. Zero-Knowledge AES-256-GCM Squad Lobby</strong>
                      <span style={{ color: "#cbd5e1", fontSize: 11 }}>
                        Invite codes derive a 256-bit AES-GCM key locally. Only strict numeric/enum game states (shields, hull, zone, ammo, KOS alerts) ever cross the wire — never your private AI conversation or persona.
                      </span>
                    </div>
                  </div>
                </div>

                <div className="launcher-card">
                  <div className="launcher-card-head">
                    <div className="launcher-card-title">
                      <Lock size={14} />
                      <span>Security &amp; Privacy Guarantees</span>
                    </div>
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(210px, 1fr))", gap: 8, color: "#cbd5e1", fontSize: 11.5 }}>
                    <div className="launcher-check-row">
                      <span>API keys &amp; OAuth tokens encrypted at rest via <strong>Windows DPAPI</strong> (bound to your Windows login).</span>
                    </div>
                    <div className="launcher-check-row">
                      <span>Backend binds strictly to <code>127.0.0.1</code> with localhost-only CORS/CSRF Origin guards &amp; SSRF loopback checks.</span>
                    </div>
                    <div className="launcher-check-row">
                      <span>Every paid LLM/TTS endpoint enforces a deterministic <strong>45 req/min spend rate limiter</strong>.</span>
                    </div>
                  </div>
                </div>
              </>
            )}

            {/* ========== TAB 4: WHAT IT CAN & CANNOT DO ========== */}
            {tab === "limits" && (
              <div className="launcher-grid-2">
                <div className="launcher-card" style={{ borderColor: "rgba(52, 211, 153, 0.28)" }}>
                  <div className="launcher-card-head">
                    <div className="launcher-card-title" style={{ color: "#6ee7b7" }}>
                      <CheckCircle2 size={14} />
                      <span>What AETHER Can Do</span>
                    </div>
                    <span className="launcher-badge ok">Verified</span>
                  </div>
                  <ul style={{ paddingLeft: 16, display: "flex", flexDirection: "column", gap: 7, color: "#d1fae5", fontSize: 11.5 }}>
                    <li><strong>Hands-Free Voice Co-Pilot:</strong> Wake word (“Hey Aether”) or Global Push-to-Talk with real-time streaming ElevenLabs voice &amp; FFT 3D orb.</li>
                    <li><strong>Live Star Citizen Awareness:</strong> Reads your active PU shard, current ship, planet/station, boarding crew, 30k server stalls, and death/corpse forensics from <code>Game.log</code>.</li>
                    <li><strong>22+ Cockpit Actions &amp; 5 Voice Macros:</strong> Opt-in foreground-only Win32 keybinds imported straight from your dual-HOSAS <code>actionmaps.xml</code> (Red Alert, Quantum Prep, Landing Prep, Mining Rig).</li>
                    <li><strong>Multi-System 3D Holo-Deck:</strong> Interactive WebGL 3D star map across <strong>Stanton, Pyro &amp; Nyx</strong> with live route plotting, jump-gate checks, death markers, and squad ships.</li>
                    <li><strong>Mining, Trading, Combat &amp; Crew Tools:</strong> Rock fracture math, Quantanium/Refinery/ASOP/Klescher timers, live UEX trade routes, 28-hull combat briefings, KOS dossier, Fixer sandbox ops, and Mo.Trader crew payout splits.</li>
                    <li><strong>Private Encrypted Squad Telemetry:</strong> Share live distress/shield states &amp; KOS alerts with friends over AES-256-GCM without leaking private chats.</li>
                  </ul>
                </div>

                <div className="launcher-card" style={{ borderColor: "rgba(248, 113, 113, 0.28)" }}>
                  <div className="launcher-card-head">
                    <div className="launcher-card-title" style={{ color: "#fca5a5" }}>
                      <ShieldAlert size={14} />
                      <span>What AETHER Cannot Do (By Design)</span>
                    </div>
                    <span className="launcher-badge err">EAC Boundary</span>
                  </div>
                  <ul style={{ paddingLeft: 16, display: "flex", flexDirection: "column", gap: 7, color: "#fee2e2", fontSize: 11.5 }}>
                    <li><strong>No Memory Reading / DLL Injection:</strong> Never calls <code>OpenProcess</code> or <code>ReadProcessMemory</code> on Star Citizen. 100% compliant with Easy Anti-Cheat.</li>
                    <li><strong>No Cheats, ESP, or Invisible Radar:</strong> Cannot see unlogged enemy coordinates, wallhack players, read enemy cargo holds, or aim weapons for you.</li>
                    <li><strong>Passphrase Required for 5.0 Live Stream:</strong> Star Citizen 5.0 streams live shields, hull, power states, Master Mode, Quantum calibration, contracts, and non-combat actions over <code>127.0.0.1:2942</code> once you copy your in-game passphrase into Settings → Config (otherwise AETHER runs from <code>Game.log</code> and simulator).</li>
                    <li><strong>No Auto-Pilot or mobiGlas Clicking:</strong> Cannot steer your ship, fly landings, or click inside in-game terminals/mobiGlas menus.</li>
                    <li><strong>No Windows OS Clock Tampering:</strong> You can set AETHER's internal Zulu/UTC or custom mission clock by voice, but it refuses to alter your Windows OS system clock.</li>
                    <li><strong>No Peeking at Squadmates' Chats:</strong> Even inside an Encrypted Squad Lobby, your buddy's conversations with their AI stay strictly private on their PC.</li>
                  </ul>
                </div>
              </div>
            )}

            {/* ========== TAB 5: USE CASES ========== */}
            {tab === "usecases" && (
              <div className="launcher-grid-2">
                {USE_CASE_CARDS.map((uc) => (
                  <div key={uc.title} className="launcher-card">
                    <div className="launcher-card-head">
                      <div className="launcher-card-title">
                        <BookOpen size={13} />
                        <span>{uc.title}</span>
                      </div>
                      <span className="launcher-badge">{uc.tag}</span>
                    </div>
                    <div style={{ color: "#cbd5e1", fontSize: 11.5 }}>{uc.desc}</div>
                    <div className="launcher-quote-pill">“{uc.quote}”</div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* === PERSISTENT LAUNCHER FOOTER WITH AVATAR-THEMED LAUNCH CONTROLS === */}
          <footer className="launcher-footer">
            <label
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                fontSize: 11.5,
                color: "var(--text-muted)",
                cursor: "pointer",
                userSelect: "none",
              }}
            >
              <input
                type="checkbox"
                checked={showOnStartup}
                onChange={(e) => void handleToggleShowOnStartup(e.target.checked)}
                style={{ accentColor: "#2dd4bf", cursor: "pointer" }}
              />
              <span>Show Guided Launcher on startup</span>
            </label>

            <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
              <button
                type="button"
                className="avatar-btn"
                onClick={() => onLaunch(true)}
                title="Launch AETHER and immediately run full startup calibration & personality check"
              >
                <Sparkles size={13} />
                <span>Launch &amp; Calibrate</span>
              </button>

              <button
                type="button"
                data-testid="launcher-launch-btn"
                className="avatar-launch-btn"
                onClick={() => onLaunch(false)}
              >
                <Rocket size={15} />
                <span>Launch AETHER</span>
              </button>
            </div>
          </footer>
        </section>
      </div>
    </div>
  );
};
