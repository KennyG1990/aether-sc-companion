import React, { Suspense, lazy, useEffect, useRef, useState } from "react";
import {
  Settings,
  Mic,
  MicOff,
  Ear,
  Volume2,
  VolumeX,
  Orbit,
  CircleDot,
  Send,
  ShieldAlert,
  Power,
  Sparkles,
  Atom,
  CheckCircle2,
  AlertTriangle,
  Loader2,
  Rocket,
  Layers,
  Wrench,
  Activity,
  Users,
  Zap,
  X,
} from "lucide-react";
import { JarvisCore3D } from "./components/JarvisCore3D";
import type { HologramCommand } from "./components/HoloDeck3D";
import { LauncherExperience } from "./components/LauncherExperience";
import { ErrorBoundary } from "./components/ErrorBoundary";

const HoloDeck3D = lazy(() =>
  import("./components/HoloDeck3D").then((m) => ({ default: m.HoloDeck3D }))
);
const ShipBay3D = lazy(() =>
  import("./components/ShipBay3D").then((m) => ({ default: m.ShipBay3D }))
);
const CalibrationOverlay = lazy(() =>
  import("./components/CalibrationOverlay").then((m) => ({ default: m.CalibrationOverlay }))
);
const SettingsModal = lazy(() =>
  import("./components/SettingsModal").then((m) => ({ default: m.SettingsModal }))
);
const ApiUpdatesModal = lazy(() =>
  import("./components/ApiUpdatesModal").then((m) => ({ default: m.ApiUpdatesModal }))
);
const PartyModal = lazy(() =>
  import("./components/PartyModal").then((m) => ({ default: m.PartyModal }))
);
const PowerModal = lazy(() =>
  import("./components/PowerModal").then((m) => ({ default: m.PowerModal }))
);
import { InputSource, isStopSpeechCommand, parseWakeWord, TranscriptMeta } from "./utils/wakeWord";
import { AetherMicController } from "./utils/voiceCapture";
import {
  AetherConfigData,
  AllyShipState,
  CalibrationResult,
  CalibrationStep,
  CigApiWatchStatus,
  DeathMarker,
  GameLinkStatus,
  HeartbeatState,
  HoloRouteDescriptor,
  OrbStyle,
  PartyStatusData,
  PendingConfirmation,
  PendingPartyInvite,
  PersonaProfile,
  RallyPinData,
  RefineryJobItem,
  ShipTelemetry,
  ShipyardCommand,
  TelemetryEvent,
  VoiceOption,
} from "./types";

const DEFAULT_GAME_LINK: GameLinkStatus = {
  state: "red",
  status: "NOT_CONFIGURED",
  exe_configured: false,
  exe_path: "",
  exe_running: false,
  exe_pid: null,
  grpc_env_enabled: false,
  api_connected: false,
  grpc_target: "127.0.0.1:2942",
  label: "StarCitizen.exe offline",
  detail: "Scanning for StarCitizen.exe and local gRPC API on 127.0.0.1:2942...",
};

const DEFAULT_SHIP: ShipTelemetry = {
  timestamp: Date.now() / 1000,
  source: "simulator",
  zone: "Crusader Orbit",
  planet: "Crusader",
  speed_mps: 0,
  vertical_speed_mps: 0,
  radar_altitude_m: 0,
  pitch_deg: 0,
  roll_deg: 0,
  yaw_deg: 0,
  g_force: 1.0,
  hydrogen_fuel_pct: 100,
  quantum_fuel_pct: 100,
  hull_pct: 100,
  shields: { front: 100, back: 100, left: 100, right: 100 },
  master_mode: "SCM",
  landing_gear_down: false,
  exterior_lights_on: false,
  vtol_enabled: false,
  doors_open: false,
  quantum_spooling: false,
  flight_assist: true,
  under_fire: false,
  alert_level: "NOMINAL",
  vitals: {
    health_pct: 100,
    oxygen_pct: 100,
    hydration_pct: 92,
    hunger_pct: 88,
    heart_rate_bpm: 72,
    body_temp_c: 37.0,
    locomotion: "PILOT_SEAT",
  },
};

const DEFAULT_PERSONA: PersonaProfile = {
  ai_name: "Aether",
  pilot_name: "Commander",
  tone: "Sharp, loyal, calm tactical presence with dry British wit",
  verbosity: "Concise 1-2 sentence spoken responses unless detailed briefing requested",
  question_style: "Ask direct clarifying questions only when needed",
  humor_style: "Dry, understated spacer humor",
  custom_rules: "Monitor shields, hydrogen fuel, and allied fleet status proactively.",
  persona_summary: "Holographic flight AI",
  calibrated: false,
};

const cleanDisplaySubtitle = (raw: string): string =>
  (raw || "")
    .replace(/\u202f/g, " ")
    .replace(/\u2011/g, "-")
    .replace(/\*\*/g, "")
    .replace(/__/g, "")
    .replace(/`/g, "")
    .trim();

export default function App() {
  const isOverlayMode =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("overlay") === "1";
  const [launcherOpen, setLauncherOpen] = useState(!isOverlayMode);
  const [overlayActive, setOverlayActive] = useState(false);
  const [stageMode, setStageMode] = useState<"core" | "hologram" | "shipyard">("core");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<"systems" | "tactical" | "rag" | "receipts" | "persona" | "config" | "api">("config");
  const [apiUpdatesOpen, setApiUpdatesOpen] = useState(false);
  const [apiWatchStatus, setApiWatchStatus] = useState<CigApiWatchStatus | null>(null);
  const [partyOpen, setPartyOpen] = useState(false);
  const [powerOpen, setPowerOpen] = useState(false);
  const [partyStatus, setPartyStatus] = useState<PartyStatusData | null>(null);
  const [pendingPartyInvites, setPendingPartyInvites] = useState<PendingPartyInvite[]>([]);
  const [holoCommand, setHoloCommand] = useState<HologramCommand | null>(null);
  const [shipyardCommand, setShipyardCommand] = useState<ShipyardCommand | null>(null);

  const [ship, setShip] = useState<ShipTelemetry>(DEFAULT_SHIP);
  const [fleet, setFleet] = useState<AllyShipState[]>([]);
  const [selectedAlly, setSelectedAlly] = useState<AllyShipState | null>(null);
  const [pendingConfirmations, setPendingConfirmations] = useState<PendingConfirmation[]>([]);
  const [quantaniumTimer, setQuantaniumTimer] = useState<{
    active: boolean;
    remaining_sec: number;
    formatted: string;
    scu: number;
  } | null>(null);
  const [lastDeath, setLastDeath] = useState<DeathMarker | null>(null);
  const [localShard, setLocalShard] = useState<string>("");
  const [rallyPin, setRallyPin] = useState<RallyPinData | null>(null);
  const [refineryJobs, setRefineryJobs] = useState<RefineryJobItem[]>([]);
  const [serverStall, setServerStall] = useState<{ active: boolean; elapsed_sec: number; reason: string } | null>(null);
  const [config, setConfig] = useState<AetherConfigData | null>(null);
  const [heartbeat, setHeartbeat] = useState<HeartbeatState | null>(null);
  const [gameLink, setGameLink] = useState<GameLinkStatus>(DEFAULT_GAME_LINK);
  const [voices, setVoices] = useState<VoiceOption[]>([]);
  const [voicesNote, setVoicesNote] = useState<string | null>(null);
  const [, setWsConnected] = useState(false);

  const [mood, setMood] = useState("CALM");
  const [orbStyle, setOrbStyle] = useState<OrbStyle>("dissolved_atoms");
  const [speaking, setSpeaking] = useState(false);
  const [listening, setListening] = useState(false);
  const [handsFreeListening, setHandsFreeListening] = useState(false);
  const [micStatus, setMicStatus] = useState("IDLE");
  const [micLevel, setMicLevel] = useState(0);
  const [wakeWindowActive, setWakeWindowActive] = useState(false);
  const [lastIgnoredSpeech, setLastIgnoredSpeech] = useState<string | null>(null);
  const [ttsEnabled, setTtsEnabled] = useState(true);
  const [busy, setBusy] = useState(false);
  const [refreshTick, setRefreshTick] = useState(0);

  // Subtle single-line subtitle under the floating orb (no cluttered chat box!)
  const [subtitle, setSubtitle] = useState<string>("");
  const [subtitleMeta, setSubtitleMeta] = useState<string>("");
  const [whisperInput, setWhisperInput] = useState<string>("");

  // Calibration & Personality Interview state
  const [calibrating, setCalibrating] = useState(false);
  const [showCalStrip, setShowCalStrip] = useState(false);
  const [hasCalibratedOnce, setHasCalibratedOnce] = useState(false);
  const [calSteps, setCalSteps] = useState<CalibrationStep[]>([]);
  const [calResult, setCalResult] = useState<CalibrationResult | null>(null);
  const [showPersonaModal, setShowPersonaModal] = useState(false);

  const micControllerRef = useRef<AetherMicController | null>(null);
  const sendMessageRef = useRef<(text: string, source?: InputSource, meta?: TranscriptMeta) => void>(() => {});
  const applyUiCommandRef = useRef<(cmd: any) => void>(() => {});
  const holoCmdSeqRef = useRef<number>(1);
  const shipyardCmdSeqRef = useRef<number>(1);
  const seenEventIdsRef = useRef<Set<string>>(new Set());
  const seenUiCmdIdsRef = useRef<Set<string>>(new Set());
  const audioLevelRef = useRef<number>(0);
  const audioFreqRef = useRef<Uint8Array | null>(null);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const activeAudioCleanupRef = useRef<(() => void) | null>(null);
  const ttsQueueRef = useRef<string[]>([]);
  const ttsPlayingRef = useRef<boolean>(false);
  const ttsEnabledRef = useRef<boolean>(true);
  const speechGenRef = useRef<number>(0);
  const chatAbortRef = useRef<AbortController | null>(null);
  const ttsFetchAbortRef = useRef<AbortController | null>(null);
  const calibratingRef = useRef<boolean>(false);
  const calStripTimerRef = useRef<number | null>(null);
  const handsFreeListeningRef = useRef<boolean>(false);
  const busyRef = useRef<boolean>(false);
  const ignoredTimerRef = useRef<number | null>(null);
  const wakeTimerRef = useRef<number | null>(null);
  const wakeWindowRef = useRef<boolean>(false);
  const configRef = useRef<AetherConfigData | null>(null);
  const launcherInitDoneRef = useRef<boolean>(false);
  const autoDuckRef = useRef<boolean>(true);
  const radioDspRef = useRef<boolean>(false);
  const radioCurveRef = useRef<Float32Array<ArrayBuffer> | null>(null);

  useEffect(() => {
    autoDuckRef.current = config?.auto_duck_enabled ?? true;
    radioDspRef.current = Boolean(config?.radio_dsp_enabled);
  }, [config]);

  useEffect(() => {
    ttsEnabledRef.current = isOverlayMode ? false : ttsEnabled;
  }, [ttsEnabled, isOverlayMode]);

  useEffect(() => {
    handsFreeListeningRef.current = handsFreeListening;
  }, [handsFreeListening]);

  useEffect(() => {
    busyRef.current = busy;
  }, [busy]);

  useEffect(() => {
    if (!isOverlayMode) return;
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
    return () => {
      document.documentElement.style.background = "";
      document.body.style.background = "";
    };
  }, [isOverlayMode]);

  useEffect(() => {
    calibratingRef.current = calibrating;
  }, [calibrating]);

  useEffect(() => {
    configRef.current = config;
  }, [config]);

  useEffect(() => {
    const controller = new AetherMicController({
      isAiSpeaking: () => ttsPlayingRef.current || busyRef.current,
      getAiAudioLevel: () => audioLevelRef.current,
      getBargeInSettings: () => ({
        enabled: configRef.current?.barge_in_enabled ?? true,
        holdMs: configRef.current?.barge_in_hold_ms ?? 1200,
        sensitivityPct: configRef.current?.barge_in_sensitivity_pct ?? 55,
      }),
      onBargeIn: () => {
        hardInterruptSpeechAndStream(false);
        setSubtitleMeta("INTERRUPTED // LISTENING");
      },
      onMicLevel: (lvl) => setMicLevel(lvl),
      onStateChange: (st) => setMicStatus(st),
      onTranscript: (text, source, meta) => {
        if (text.trim()) {
          sendMessageRef.current(text.trim(), source, meta);
        }
      },
      onError: (msg) => {
        setHandsFreeListening(false);
        setListening(false);
        setSubtitle(msg);
        setSubtitleMeta("MICROPHONE");
      },
    });
    micControllerRef.current = controller;
    return () => {
      void controller.stop();
    };
  }, []);

  const closeWakeWindow = () => {
    if (wakeTimerRef.current) {
      clearTimeout(wakeTimerRef.current);
      wakeTimerRef.current = null;
    }
    wakeWindowRef.current = false;
    setWakeWindowActive(false);
  };

  const openWakeWindow = (msOverride?: number) => {
    const followMs = Math.max(0, (configRef.current?.wake_followup_sec ?? 6) * 1000);
    const ms = msOverride !== undefined ? msOverride : followMs;
    if (ms <= 0) {
      closeWakeWindow();
      return;
    }
    wakeWindowRef.current = true;
    setWakeWindowActive(true);
    if (wakeTimerRef.current) clearTimeout(wakeTimerRef.current);
    wakeTimerRef.current = window.setTimeout(() => {
      wakeWindowRef.current = false;
      setWakeWindowActive(false);
    }, ms);
  };

  const pauseWakeWindowTimer = () => {
    if (wakeTimerRef.current) {
      clearTimeout(wakeTimerRef.current);
      wakeTimerRef.current = null;
    }
    wakeWindowRef.current = true;
    setWakeWindowActive(true);
  };

  const browserSpeakFallback = (text: string): Promise<void> =>
    new Promise((resolve) => {
      if (typeof window === "undefined" || !("speechSynthesis" in window)) {
        resolve();
        return;
      }
      try {
        window.speechSynthesis.cancel();
        const utter = new SpeechSynthesisUtterance(text);
        utter.rate = 1.04;
        utter.pitch = 0.94;
        utter.onstart = () => setSpeaking(true);
        utter.onend = () => {
          setSpeaking(false);
          audioLevelRef.current = 0;
          audioFreqRef.current = null;
          resolve();
        };
        utter.onerror = () => {
          setSpeaking(false);
          audioLevelRef.current = 0;
          audioFreqRef.current = null;
          resolve();
        };
        window.speechSynthesis.speak(utter);
      } catch {
        setSpeaking(false);
        resolve();
      }
    });

  const setDuckingState = (active: boolean) => {
    if (!active && !autoDuckRef.current) return;
    if (active && !autoDuckRef.current) return;
    void fetch("/api/audio/duck", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ active }),
    }).catch(() => undefined);
  };

  const playElevenLabsAudio = async (
    text: string,
    gen: number
  ): Promise<"played" | "aborted" | "failed"> => {
    if (speechGenRef.current !== gen) return "aborted";
    const ac = new AbortController();
    ttsFetchAbortRef.current = ac;
    try {
      const res = await fetch("/api/tts/speak", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text }),
        signal: ac.signal,
      });
      if (ttsFetchAbortRef.current === ac) ttsFetchAbortRef.current = null;
      if (speechGenRef.current !== gen || ac.signal.aborted) return "aborted";
      if (!res.ok) return "failed";
      const blob = await res.blob();
      if (speechGenRef.current !== gen || ac.signal.aborted) return "aborted";
      if (!blob || blob.size < 100) return "failed";

      const url = URL.createObjectURL(blob);
      const audio = new Audio(url);
      audio.crossOrigin = "anonymous";

      let rafId = 0;
      const useRadioDsp = radioDspRef.current;
      const createdNodes: AudioNode[] = [];

      try {
        const AudioCtx = window.AudioContext || (window as any).webkitAudioContext;
        if (!audioCtxRef.current && AudioCtx) {
          audioCtxRef.current = new AudioCtx();
        }
        const ctx = audioCtxRef.current;
        if (ctx) {
          if (ctx.state === "suspended") await ctx.resume();
          const source = ctx.createMediaElementSource(audio);
          const analyser = ctx.createAnalyser();
          analyser.fftSize = 256;
          createdNodes.push(source, analyser);

          if (useRadioDsp) {
            // Cockpit Intercom DSP: 320-3400 Hz bandpass + cached WaveShaper warmth + start squelch
            const hp = ctx.createBiquadFilter();
            hp.type = "highpass";
            hp.frequency.value = 320;
            const mid = ctx.createBiquadFilter();
            mid.type = "peaking";
            mid.frequency.value = 1650;
            mid.Q.value = 1.1;
            mid.gain.value = 5.5;
            const lp = ctx.createBiquadFilter();
            lp.type = "lowpass";
            lp.frequency.value = 3400;
            const shaper = ctx.createWaveShaper();
            if (!radioCurveRef.current) {
              const curve = new Float32Array(256);
              for (let i = 0; i < 256; i++) {
                const x = (i * 2) / 255 - 1;
                curve[i] = Math.tanh(x * 1.85);
              }
              radioCurveRef.current = curve;
            }
            shaper.curve = radioCurveRef.current;
            createdNodes.push(hp, mid, lp, shaper);

            source.connect(hp);
            hp.connect(mid);
            mid.connect(lp);
            lp.connect(shaper);
            shaper.connect(analyser);

            const osc = ctx.createOscillator();
            const og = ctx.createGain();
            osc.type = "triangle";
            osc.frequency.setValueAtTime(1180, ctx.currentTime);
            osc.frequency.exponentialRampToValueAtTime(760, ctx.currentTime + 0.045);
            og.gain.setValueAtTime(0.035, ctx.currentTime);
            og.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.055);
            osc.connect(og);
            og.connect(ctx.destination);
            osc.start();
            osc.stop(ctx.currentTime + 0.06);
          } else {
            source.connect(analyser);
          }

          analyser.connect(ctx.destination);
          const timeBins = new Uint8Array(analyser.frequencyBinCount);
          const freqBins = new Uint8Array(analyser.frequencyBinCount);

          const sampleAudio = () => {
            analyser.getByteTimeDomainData(timeBins);
            analyser.getByteFrequencyData(freqBins);
            let sumSq = 0;
            for (let i = 0; i < timeBins.length; i++) {
              const v = (timeBins[i] - 128) / 128;
              sumSq += v * v;
            }
            const rms = Math.sqrt(sumSq / timeBins.length);
            audioLevelRef.current = Math.min(1.0, rms * 3.8);
            audioFreqRef.current = freqBins;
            rafId = requestAnimationFrame(sampleAudio);
          };
          rafId = requestAnimationFrame(sampleAudio);
        }
      } catch {
        // Plain playback fallback
      }

      if (speechGenRef.current !== gen) {
        if (rafId) cancelAnimationFrame(rafId);
        URL.revokeObjectURL(url);
        return "aborted";
      }

      return await new Promise<"played" | "aborted" | "failed">((resolve) => {
        let settled = false;
        setSpeaking(true);
        const cleanup = (outcome: "played" | "aborted" | "failed") => {
          if (settled) return;
          settled = true;
          activeAudioCleanupRef.current = null;
          if (rafId) cancelAnimationFrame(rafId);
          const effective = speechGenRef.current !== gen ? "aborted" : outcome;
          if (effective === "played" && useRadioDsp && audioCtxRef.current) {
            try {
              const ctx = audioCtxRef.current;
              const osc = ctx.createOscillator();
              const og = ctx.createGain();
              osc.type = "triangle";
              osc.frequency.setValueAtTime(760, ctx.currentTime);
              osc.frequency.exponentialRampToValueAtTime(1140, ctx.currentTime + 0.04);
              og.gain.setValueAtTime(0.025, ctx.currentTime);
              og.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.05);
              osc.connect(og);
              og.connect(ctx.destination);
              osc.start();
              osc.stop(ctx.currentTime + 0.055);
            } catch {
              // ignore squelch tail error
            }
          }
          for (const node of createdNodes) {
            try {
              node.disconnect();
            } catch {
              // ignore
            }
          }
          try {
            audio.pause();
            audio.src = "";
          } catch {
            // ignore
          }
          audioLevelRef.current = 0;
          audioFreqRef.current = null;
          setSpeaking(false);
          URL.revokeObjectURL(url);
          resolve(effective);
        };
        activeAudioCleanupRef.current = () => cleanup("aborted");
        audio.onended = () => cleanup("played");
        audio.onerror = () => cleanup(speechGenRef.current !== gen ? "aborted" : "failed");
        audio.play().catch(() => cleanup(speechGenRef.current !== gen ? "aborted" : "failed"));
      });
    } catch {
      if (ttsFetchAbortRef.current === ac) ttsFetchAbortRef.current = null;
      return speechGenRef.current !== gen || ac.signal.aborted ? "aborted" : "failed";
    }
  };

  const stopSpeechAndClearQueue = () => {
    ttsQueueRef.current = [];
    ttsPlayingRef.current = false;
    if (ttsFetchAbortRef.current) {
      try {
        ttsFetchAbortRef.current.abort();
      } catch {
        // ignore
      }
      ttsFetchAbortRef.current = null;
    }
    if (activeAudioCleanupRef.current) {
      activeAudioCleanupRef.current();
    }
    try {
      if (typeof window !== "undefined" && "speechSynthesis" in window) {
        window.speechSynthesis.cancel();
      }
    } catch {
      // ignore
    }
    setDuckingState(false);
    audioLevelRef.current = 0;
    audioFreqRef.current = null;
    setSpeaking(false);
  };

  const hardInterruptSpeechAndStream = (closeFollowup: boolean = false) => {
    speechGenRef.current += 1;
    if (chatAbortRef.current) {
      try {
        chatAbortRef.current.abort();
      } catch {
        // ignore
      }
      chatAbortRef.current = null;
    }
    stopSpeechAndClearQueue();
    busyRef.current = false;
    setBusy(false);
    if (closeFollowup) {
      closeWakeWindow();
    }
  };

  const drainSpeechQueue = async () => {
    if (ttsPlayingRef.current) return;
    const gen = speechGenRef.current;
    ttsPlayingRef.current = true;
    if (wakeWindowRef.current) pauseWakeWindowTimer();
    setDuckingState(true);
    try {
      while (ttsQueueRef.current.length > 0 && speechGenRef.current === gen) {
        const nextText = ttsQueueRef.current.shift();
        if (!nextText || !ttsEnabledRef.current || speechGenRef.current !== gen) continue;
        const outcome = await playElevenLabsAudio(nextText, gen);
        if (outcome === "aborted" || speechGenRef.current !== gen) {
          break;
        }
        if (outcome === "failed" && ttsEnabledRef.current && speechGenRef.current === gen) {
          await browserSpeakFallback(nextText);
        }
      }
    } finally {
      if (speechGenRef.current === gen) {
        setDuckingState(false);
        ttsPlayingRef.current = false;
        setSpeaking(false);
        audioLevelRef.current = 0;
        audioFreqRef.current = null;
        // Start configurable conversational follow-up window AFTER Aether finishes speaking!
        if (wakeWindowRef.current) {
          openWakeWindow();
        }
      }
    }
  };

  const speak = (text: string, genOverride?: number) => {
    if (!ttsEnabledRef.current || !text.trim()) return;
    if (genOverride !== undefined && genOverride !== speechGenRef.current) return;
    ttsQueueRef.current.push(text.trim());
    void drainSpeechQueue();
  };

  const refreshVoices = async (providerOverride?: string) => {
    try {
      const qs = providerOverride ? `?provider=${encodeURIComponent(providerOverride)}` : "";
      const vRes = await fetch(`/api/tts/voices${qs}`);
      if (vRes.ok) {
        const vData = await vRes.json();
        setVoices(vData.voices || []);
        setVoicesNote(vData.note || null);
      }
    } catch {
      // ignore
    }
  };

  const fetchPartyStatus = async () => {
    try {
      const res = await fetch("/api/party/status?reveal=true");
      if (res.ok) {
        const data: PartyStatusData = await res.json();
        setPartyStatus(data);
        setPendingPartyInvites(data.pending_invites || []);
        setRallyPin(data.rally_pin || null);
      }
    } catch {
      // Backend starting or offline
    }
  };

  const handleSetRallyPin = async (planet: string, zone: string, note = "") => {
    try {
      const res = await fetch("/api/party/rally", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ action: "set", planet, zone, note }),
      });
      if (res.ok) {
        const data: PartyStatusData = await res.json();
        setPartyStatus(data);
        setRallyPin(data.rally_pin || null);
      }
    } catch {
      // ignore
    }
  };

  const handleClearRallyPin = async () => {
    try {
      const res = await fetch("/api/party/rally", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ action: "clear" }),
      });
      if (res.ok) {
        const data: PartyStatusData = await res.json();
        setPartyStatus(data);
        setRallyPin(null);
      }
    } catch {
      // ignore
    }
  };

  const respondPartyInvite = async (inviteId: string, accept: boolean) => {
    try {
      const res = await fetch("/api/party/invites/respond", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ invite_id: inviteId, accept }),
      });
      const data = await res.json();
      setPendingPartyInvites((prev) => prev.filter((i) => i.invite_id !== inviteId));
      await fetchPartyStatus();
      if (accept && res.ok && data?.ok) {
        const line = `Joined ${data.sender_callsign || "friend"}'s party via ${data.broker || "encrypted sync"}.`;
        setSubtitle(line);
        setSubtitleMeta("PARTY // CONNECTED");
        speak(line);
        setStageMode("hologram");
      } else if (!accept) {
        setSubtitle("Party invite declined.");
        setSubtitleMeta("PARTY // DECLINED");
      } else if (data?.error) {
        setSubtitle(data.error);
        setSubtitleMeta("PARTY // ERROR");
      }
      setRefreshTick((t) => t + 1);
    } catch {
      setSubtitle("Failed to respond to party invite.");
      setSubtitleMeta("PARTY // ERROR");
    }
  };

  const fetchConfigAndVoices = async () => {
    try {
      const cfgRes = await fetch("/api/config");
      if (cfgRes.ok) {
        const data: AetherConfigData = await cfgRes.json();
        configRef.current = data;
        setConfig(data);
        setTtsEnabled(isOverlayMode ? false : data.tts_enabled);
        if (typeof data.overlay_visible === "boolean") setOverlayActive(data.overlay_visible);
        if (data.player2_status?.heartbeat) setHeartbeat(data.player2_status.heartbeat);
        if (data.game_link) setGameLink(data.game_link);
        if (data.timers?.quantanium) setQuantaniumTimer(data.timers.quantanium);
        if (Array.isArray(data.timers?.refinery_jobs)) setRefineryJobs(data.timers.refinery_jobs);
        if (data.gamelog?.last_death) setLastDeath(data.gamelog.last_death);
        if (data.gamelog?.detected_shard) setLocalShard(data.gamelog.detected_shard);
        if (data.mood) setMood(data.mood);
        if (data.orb_style) setOrbStyle(data.orb_style);
        if (data.api_watcher) setApiWatchStatus(data.api_watcher);
        if (!launcherInitDoneRef.current) {
          launcherInitDoneRef.current = true;
          if (data.show_launcher_on_startup === false) {
            setLauncherOpen(false);
          }
        }
        await refreshVoices(data.tts_provider);
        void fetchPartyStatus();
      }
    } catch {
      // Backend starting
    }
  };

  const runCalibration = async () => {
    setStageMode("core");
    if (calStripTimerRef.current) {
      clearTimeout(calStripTimerRef.current);
      calStripTimerRef.current = null;
    }
    setCalibrating(true);
    setShowCalStrip(true);
    setCalSteps([]);
    setCalResult(null);
    setMood("CALIBRATING");
    setSubtitle("Calibrating neural link, voice matrix, and ship telemetry...");
    setSubtitleMeta("STARTUP DIAGNOSTICS");

    speak("Calibrating. Running neural link, voice matrix, and ship telemetry diagnostics.");

    try {
      const res = await fetch("/api/calibrate", { method: "POST" });
      if (res.ok) {
        const result: CalibrationResult = await res.json();
        setCalResult(result);
        setCalSteps(result.steps || []);
        setHasCalibratedOnce(true);
        setMood(result.status === "ALL_SYSTEMS_GREEN" ? "NOMINAL" : result.status);
        setSubtitle(cleanDisplaySubtitle(result.briefing));
        setSubtitleMeta(result.status.replace(/_/g, " "));
        speak(result.briefing);
        await fetchConfigAndVoices();
      }
    } finally {
      setCalibrating(false);
      calStripTimerRef.current = window.setTimeout(() => {
        setShowCalStrip(false);
      }, 6500);
    }
  };

  const handleCompletePersonaInterview = async (answers: Record<string, string>) => {
    const res = await fetch("/api/persona/interview/complete", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(answers),
    });
    if (res.ok) {
      const data = await res.json();
      await fetchConfigAndVoices();
      setSubtitle(data.greeting);
      setSubtitleMeta(`PERSONA LOCKED // ${data.persona.ai_name.toUpperCase()}`);
      speak(data.greeting);
      setRefreshTick((t) => t + 1);
    }
  };

  const handleSavePersonaDirect = async (profile: PersonaProfile) => {
    const res = await fetch("/api/persona", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(profile),
    });
    if (res.ok) {
      await fetchConfigAndVoices();
      const line = `Identity matrix updated. Call me ${profile.ai_name}, ${profile.pilot_name}.`;
      setSubtitle(line);
      speak(line);
      setRefreshTick((t) => t + 1);
    }
  };

  useEffect(() => {
    fetchConfigAndVoices();
    const proto = window.location.protocol === "https:" ? "wss" : "ws";
    const wsUrl = `${proto}://${window.location.host}/ws/telemetry`;
    let ws: WebSocket | null = null;
    let reconnectTimer: number | null = null;
    let disposed = false;

    const connect = () => {
      if (disposed) return;
      ws = new WebSocket(wsUrl);
      ws.onopen = () => {
        if (!disposed) setWsConnected(true);
      };
      ws.onclose = () => {
        if (disposed) return;
        setWsConnected(false);
        reconnectTimer = window.setTimeout(connect, 1800);
      };
      ws.onmessage = (ev) => {
        if (disposed) return;
        try {
          const data = JSON.parse(ev.data);
          if (data.type === "calibration_progress" && data.steps) {
            setCalSteps(data.steps);
            return;
          }
          if (data.type === "player2_heartbeat" && data.heartbeat) {
            setHeartbeat(data.heartbeat);
            return;
          }
          if (data.type === "game_link_update" && data.game_link) {
            setGameLink(data.game_link);
            return;
          }
          if (data.type === "mood_update" && data.mood) {
            if (!calibratingRef.current) setMood(String(data.mood).toUpperCase());
            return;
          }
          if (data.type === "ui_command" && data.command) {
            applyUiCommandRef.current(data.command);
            return;
          }
          if (data.type === "hosas_button" && data.event) {
            window.dispatchEvent(new CustomEvent("aether-hosas-button", { detail: data.event }));
            return;
          }
          if (data.type === "overlay_state") {
            setOverlayActive(Boolean(data.visible));
            return;
          }
          if (data.type === "api_changes_detected") {
            if (data.status) setApiWatchStatus(data.status);
            const cnt = Number(data.new_changes_count || 0);
            if (cnt > 0) {
              setSubtitleMeta(`CIG API UPDATE DETECTED (${cnt})`);
            }
            return;
          }
          if (data.type === "api_changes_updated") {
            if (data.status) setApiWatchStatus(data.status);
            return;
          }
          if (data.type === "global_ptt") {
            const ctrl = micControllerRef.current;
            if (ctrl) {
              if (data.pressed) {
                hardInterruptSpeechAndStream(false);
                setHandsFreeListening(false);
                void ctrl.startPushToTalk().then((ok) => setListening(ok));
              } else {
                setListening(false);
                void ctrl.stop();
              }
            }
            return;
          }
          if (data.type === "proactive_followup" && data.event) {
            const evt = data.event;
            if (!seenEventIdsRef.current.has(evt.event_id)) {
              seenEventIdsRef.current.add(evt.event_id);
              if (!calibratingRef.current) setMood(String(evt.mood || "CURIOUS").toUpperCase());
              setSubtitle(evt.summary);
              setSubtitleMeta("AETHER // CHECK-IN");
              pauseWakeWindowTimer();
              speak(evt.summary);
              setRefreshTick((t) => t + 1);
            }
            return;
          }
          if (data.type === "party_invite_received" && data.invite) {
            const inv: PendingPartyInvite = data.invite;
            setPendingPartyInvites((prev) =>
              prev.some((p) => p.invite_id === inv.invite_id) ? prev : [...prev, inv]
            );
            const msg = `Incoming party invite from ${inv.sender_callsign} (${inv.sender_pilot_name}).`;
            setSubtitle(msg);
            setSubtitleMeta("PARTY INVITE // INCOMING");
            speak(msg);
            setRefreshTick((t) => t + 1);
            return;
          }
          if (data.type === "telemetry_frame") {
            setShip(data.ship);
            setFleet(data.fleet || []);
            setPendingConfirmations(data.pending_confirmations || []);
            if (typeof data.overlay_visible === "boolean") setOverlayActive(data.overlay_visible);
            if (data.quantanium_timer) setQuantaniumTimer(data.quantanium_timer);
            if (Array.isArray(data.refinery_jobs)) setRefineryJobs(data.refinery_jobs);
            if (data.rally_pin !== undefined) setRallyPin(data.rally_pin || null);
            if (data.server_stall !== undefined) setServerStall(data.server_stall);
            if (data.last_death !== undefined) setLastDeath(data.last_death);
            if (data.local_shard !== undefined) setLocalShard(data.local_shard || "");
            if (data.heartbeat) setHeartbeat(data.heartbeat);
            if (data.game_link) setGameLink(data.game_link);

            if (!calibratingRef.current) {
              const level = data.ship?.alert_level;
              if (level === "COMBAT") setMood("ALERT");
              else if (level === "CAUTION") setMood("FOCUSED");
              else if (level === "NOMINAL") {
                setMood((prev) =>
                  prev === "COMBAT" || prev === "CAUTION" || prev === "ALERT" || prev === "FOCUSED"
                    ? "CALM"
                    : prev
                );
              }
            }

            const events: TelemetryEvent[] = (data.events || []).filter((evt: TelemetryEvent) => {
              if (seenEventIdsRef.current.has(evt.event_id)) return false;
              seenEventIdsRef.current.add(evt.event_id);
              return true;
            });
            if (events.length > 0) {
              events.forEach((evt) => {
                setSubtitle(evt.summary);
                setSubtitleMeta(`ALERT // ${evt.event_type.replace(/_/g, " ")}`);
                speak(evt.summary);
              });
              setRefreshTick((t) => t + 1);
            }
          }
        } catch {
          // ignore
        }
      };
    };

    connect();
    return () => {
      disposed = true;
      if (reconnectTimer) clearTimeout(reconnectTimer);
      if (wakeTimerRef.current) clearTimeout(wakeTimerRef.current);
      if (ignoredTimerRef.current) clearTimeout(ignoredTimerRef.current);
      if (calStripTimerRef.current) clearTimeout(calStripTimerRef.current);
      ws?.close();
    };
  }, []);

  useEffect(() => {
    void fetchPartyStatus();
  }, [refreshTick, partyOpen]);

  useEffect(() => {
    if (fleet.length === 0) {
      if (selectedAlly !== null) setSelectedAlly(null);
      return;
    }
    if (!selectedAlly) {
      setSelectedAlly(fleet[0]);
    } else {
      const updated = fleet.find((a) => a.callsign === selectedAlly.callsign);
      if (updated) setSelectedAlly(updated);
      else setSelectedAlly(fleet[0]);
    }
  }, [fleet]);

  const sendMessage = async (
    rawText: string,
    source: InputSource = "typed",
    meta?: TranscriptMeta
  ) => {
    const activeCfg = configRef.current;
    const aiName = activeCfg?.persona?.ai_name || "Aether";
    const pilotName = activeCfg?.persona?.pilot_name || "Commander";
    const wakeEnabled = activeCfg?.wake_word_enabled ?? true;

    // 1. Instant Stop / Silence / Abort Command: stop AI talking immediately with zero extra chatter
    if (isStopSpeechCommand(rawText, aiName)) {
      hardInterruptSpeechAndStream(true);
      setSubtitle("");
      setSubtitleMeta("VOICE MUTED // STANDING BY");
      return;
    }

    // 2. Short sub-threshold burst checked while AI was speaking:
    //    Only allow through if the pilot explicitly addressed the AI by wake word!
    if (meta?.shortBargeCheck) {
      const wakeHit = parseWakeWord(rawText, aiName, true, false, "wake_vad");
      if (!wakeHit.matched) {
        return;
      }
    }

    // 3. After sustained speech barge-in while wake-word gate is ON, require explicit wake word
    //    so talking to a buddy for 2-3s stops AETHER without generating a reply to buddy chatter.
    const inActiveWin = meta?.bargedIn && wakeEnabled ? false : wakeWindowRef.current;
    const parsed = parseWakeWord(rawText, aiName, wakeEnabled, inActiveWin, source);
    if (!parsed.matched) {
      if (source === "wake_vad") {
        if (meta?.bargedIn) {
          closeWakeWindow();
          setSubtitleMeta(`IGNORED BUDDY CHATTER (“${rawText.trim().slice(0, 36)}”)`);
        }
        setLastIgnoredSpeech(rawText);
        if (ignoredTimerRef.current) clearTimeout(ignoredTimerRef.current);
        ignoredTimerRef.current = window.setTimeout(() => {
          setLastIgnoredSpeech(null);
        }, 6000);
      }
      return;
    }

    setLastIgnoredSpeech(null);
    if (ignoredTimerRef.current) {
      clearTimeout(ignoredTimerRef.current);
      ignoredTimerRef.current = null;
    }

    // Cancel any in-flight stream or TTS before starting this new valid command
    hardInterruptSpeechAndStream(false);
    const turnGen = speechGenRef.current;

    if (parsed.kind === "wake_only") {
      const wakeMs = Math.max(4000, (configRef.current?.wake_followup_sec ?? 6) * 1000);
      openWakeWindow(wakeMs);
      const reply = `${pilotName}?`;
      setSubtitle(reply);
      setSubtitleMeta(`LISTENING TO ${pilotName.toUpperCase()}`);
      speak(reply, turnGen);
      return;
    }

    const followSec = configRef.current?.wake_followup_sec ?? 6;
    const maintainWakeWindow =
      followSec > 0 && (source === "wake_vad" || handsFreeListeningRef.current || wakeWindowRef.current);
    if (maintainWakeWindow) {
      // Keep conversation window open while Aether thinks & speaks; start countdown AFTER talking!
      pauseWakeWindowTimer();
    } else if (source === "wake_vad" && followSec <= 0) {
      closeWakeWindow();
    }
    setShowCalStrip(false);
    const chatAc = new AbortController();
    chatAbortRef.current = chatAc;
    busyRef.current = true;
    setBusy(true);
    setSubtitleMeta(source === "typed" ? `YOU: “${parsed.command}”` : `HEARD: “${parsed.command}”`);

    let spokeAnySentence = false;

    try {
      const res = await fetch("/api/chat/stream", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ message: parsed.command }),
        signal: chatAc.signal,
      });

      if (chatAc.signal.aborted || speechGenRef.current !== turnGen) {
        return;
      }
      if (!res.ok || !res.body) {
        throw new Error(`HTTP ${res.status}`);
      }

      const reader = res.body.getReader();
      const decoder = new TextDecoder();
      let buf = "";

      while (true) {
        if (chatAc.signal.aborted || speechGenRef.current !== turnGen) {
          try {
            await reader.cancel();
          } catch {
            // ignore
          }
          return;
        }
        const { done, value } = await reader.read();
        if (done) break;
        if (chatAc.signal.aborted || speechGenRef.current !== turnGen) return;
        buf += decoder.decode(value, { stream: true });

        let splitIdx: number;
        while ((splitIdx = buf.indexOf("\n\n")) !== -1) {
          if (chatAc.signal.aborted || speechGenRef.current !== turnGen) return;
          const rawBlock = buf.slice(0, splitIdx).trim();
          buf = buf.slice(splitIdx + 2);
          if (!rawBlock) continue;

          let evName = "message";
          const dataLines: string[] = [];
          for (const line of rawBlock.split("\n")) {
            if (line.startsWith("event:")) evName = line.slice(6).trim();
            else if (line.startsWith("data:")) dataLines.push(line.slice(5).trim());
          }
          if (!dataLines.length) continue;

          try {
            const payload = JSON.parse(dataLines.join("\n"));
            if (evName === "token" && typeof payload.text === "string") {
              setSubtitle(cleanDisplaySubtitle(payload.text));
            } else if (evName === "sentence" && typeof payload.text === "string" && payload.text.trim()) {
              spokeAnySentence = true;
              speak(payload.text, turnGen);
            } else if (evName === "ui_command") {
              applyUiCommand(payload);
            } else if (evName === "done") {
              setMood(payload.mood || ship.alert_level || "CALM");
              setPendingConfirmations(payload.pending_confirmations || []);
              if (payload.reply) setSubtitle(cleanDisplaySubtitle(payload.reply));
              setSubtitleMeta(
                payload.receipts?.length
                  ? `${payload.receipts.map((r: any) => `${r.action_id.replace(/_/g, " ")}: ${r.status}`).join(" · ")}`
                  : `${aiName.toUpperCase()} // ONLINE`
              );
              if (!spokeAnySentence && payload.reply) {
                spokeAnySentence = true;
                speak(payload.reply, turnGen);
              }
              setRefreshTick((t) => t + 1);
            }
          } catch {
            // ignore partial JSON
          }
        }
      }
    } catch (err: any) {
      if (err?.name === "AbortError" || chatAc.signal.aborted || speechGenRef.current !== turnGen) {
        return;
      }
      setSubtitle("Backend link offline — verify AETHER is running.");
      setSubtitleMeta("DISCONNECTED");
    } finally {
      if (chatAbortRef.current === chatAc) {
        chatAbortRef.current = null;
      }
      if (speechGenRef.current === turnGen) {
        busyRef.current = false;
        setBusy(false);
        // If TTS is muted or nothing was spoken during a wake session, start follow-up countdown right away
        if (maintainWakeWindow && !ttsPlayingRef.current && ttsQueueRef.current.length === 0) {
          openWakeWindow();
        }
      }
    }
  };

  const applyUiCommand = (cmd: any) => {
    if (!cmd || typeof cmd !== "object") return;
    if (cmd.cmd_id) {
      if (seenUiCmdIdsRef.current.has(cmd.cmd_id)) return;
      seenUiCmdIdsRef.current.add(cmd.cmd_id);
      if (seenUiCmdIdsRef.current.size > 100) {
        seenUiCmdIdsRef.current.clear();
      }
    }
    if (cmd.type === "hologram_command") {
      const action = String(cmd.action || "open");
      if (action === "close") {
        setStageMode("core");
        return;
      }
      setStageMode("hologram");
      holoCmdSeqRef.current += 1;
      setHoloCommand({
        id: holoCmdSeqRef.current,
        action: action as HologramCommand["action"],
        target: cmd.target,
        system: cmd.system,
        steps: cmd.steps,
        view_mode: cmd.view_mode,
        route: cmd.route,
        location_info: cmd.location_info,
      });
      return;
    }
    if (cmd.type === "open_party_modal") {
      setPartyOpen(true);
      return;
    }
    if (cmd.type === "shipyard_command") {
      const action = String(cmd.action || "open");
      if (action === "close") {
        setStageMode("core");
        return;
      }
      if (action === "set_active") {
        void fetchConfigAndVoices();
        if (cmd.ship_name) {
          setConfig((prev) => (prev ? { ...prev, ship_name: cmd.ship_name || prev.ship_name } : prev));
        }
        shipyardCmdSeqRef.current += 1;
        setShipyardCommand({
          id: shipyardCmdSeqRef.current,
          action,
          ship_name: cmd.ship_name,
          refresh: true,
        });
        return;
      }
      if (action === "refresh") {
        if (cmd.ship_name !== undefined) {
          if (cmd.ship_name === "") {
            setConfig((prev) => (prev ? { ...prev, ship_name: "" } : prev));
          }
          void fetchConfigAndVoices();
        }
        shipyardCmdSeqRef.current += 1;
        setShipyardCommand({
          id: shipyardCmdSeqRef.current,
          action,
          ship_name: cmd.ship_name,
          refresh: true,
        });
        return;
      }
      setStageMode("shipyard");
      shipyardCmdSeqRef.current += 1;
      setShipyardCommand({
        id: shipyardCmdSeqRef.current,
        action,
        ship_name: cmd.ship_name,
        focus_slot: cmd.focus_slot,
        tab: cmd.tab,
        filter: cmd.filter,
        open_cart: cmd.open_cart,
        refresh: cmd.refresh,
      });
      return;
    }
    if (cmd.type === "ui_nav") {
      const act = String(cmd.action || "");
      const tab = cmd.tab as "systems" | "tactical" | "rag" | "receipts" | "persona" | "config" | "api" | undefined;
      if (tab && ["config", "persona", "tactical", "systems", "rag", "receipts", "api"].includes(tab)) {
        setSettingsTab(tab);
      }
      if (act === "open_settings" || act === "switch_tab") {
        setSettingsOpen(true);
      } else if (act === "close_settings") {
        setSettingsOpen(false);
      } else if (act === "start_calibration") {
        setSettingsOpen(false);
        void runCalibration();
      } else if (act === "open_personality_interview") {
        setSettingsOpen(false);
        setShowPersonaModal(true);
      }
      return;
    }
    if (cmd.type === "config_updated") {
      void fetchConfigAndVoices().then(() => setRefreshTick((t) => t + 1));
      return;
    }
    if (cmd.type === "open_power_mfd") {
      setPowerOpen(true);
      return;
    }
    if (cmd.type === "overlay_state") {
      setOverlayActive(Boolean(cmd.visible));
    }
  };

  applyUiCommandRef.current = applyUiCommand;

  sendMessageRef.current = (txt: string, source: InputSource = "typed", meta?: TranscriptMeta) => {
    void sendMessage(txt, source, meta);
  };

  useEffect(() => {
    const onEscInterrupt = (ev: KeyboardEvent) => {
      if (ev.key !== "Escape") return;
      if (ttsPlayingRef.current || busyRef.current) {
        hardInterruptSpeechAndStream(true);
        setSubtitleMeta("VOICE MUTED (ESC)");
      }
    };
    window.addEventListener("keydown", onEscInterrupt);
    return () => window.removeEventListener("keydown", onEscInterrupt);
  }, []);

  const toggleMic = async () => {
    const ctrl = micControllerRef.current;
    if (!ctrl) return;
    if (listening && !handsFreeListening) {
      setListening(false);
      await ctrl.stop();
      return;
    }
    hardInterruptSpeechAndStream(false);
    setHandsFreeListening(false);
    const ok = await ctrl.startPushToTalk();
    setListening(ok);
  };

  const toggleHandsFree = async () => {
    const ctrl = micControllerRef.current;
    if (!ctrl) return;
    if (handsFreeListening) {
      setHandsFreeListening(false);
      setListening(false);
      await ctrl.stop();
      return;
    }
    const ok = await ctrl.startHandsFreeWake();
    setHandsFreeListening(ok);
    setListening(ok);
  };

  const executeAction = async (actionId: string) => {
    const res = await fetch("/api/actions/execute", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action_id: actionId }),
    });
    const rcpt = await res.json();
    setSubtitle(rcpt.reason);
    setSubtitleMeta(`${rcpt.action_id.replace(/_/g, " ")} // ${rcpt.status}`);
    speak(rcpt.reason);
    setRefreshTick((t) => t + 1);
  };

  const confirmAction = async (token: string, approve: boolean) => {
    const res = await fetch("/api/actions/confirm", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token, approve }),
    });
    const rcpt = await res.json();
    if (rcpt.ui_command) {
      applyUiCommand(rcpt.ui_command);
    }
    setSubtitle(rcpt.reason);
    setSubtitleMeta(`SYSTEM GATE // ${rcpt.status}`);
    speak(rcpt.reason);
    await fetchConfigAndVoices();
    setRefreshTick((t) => t + 1);
  };

  const triggerScenario = async (scenario: string) => {
    const res = await fetch("/api/scenario", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ scenario }),
    });
    const data = await res.json();
    setSubtitle(data.detail);
    setSubtitleMeta(`SIMULATOR // ${scenario.replace(/_/g, " ").toUpperCase()}`);
  };

  const saveConfig = async (patch: Record<string, unknown>) => {
    const res = await fetch("/api/config", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch),
    });
    if (res.ok) {
      const updated = await res.json();
      configRef.current = updated;
      setConfig(updated);
      if (updated.player2_status?.heartbeat) setHeartbeat(updated.player2_status.heartbeat);
    }
  };

  const pingHeartbeat = async () => {
    const res = await fetch("/api/player2/heartbeat", { method: "POST" });
    if (res.ok) setHeartbeat(await res.json());
  };

  const previewGameLink = async (state: "auto" | "red" | "yellow" | "green") => {
    const res = await fetch("/api/game-link/test", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ state }),
    });
    if (res.ok) {
      setGameLink(await res.json());
    }
  };

  const applyMood = async (nextMood: string) => {
    setMood(nextMood);
    await fetch("/api/mood", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ mood: nextMood }),
    });
  };

  const toggleHudOverlay = async () => {
    try {
      const res = await fetch("/api/overlay/toggle", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({}),
      });
      if (res.ok) {
        const d = await res.json();
        setOverlayActive(Boolean(d.visible));
        setSubtitleMeta(d.visible ? "IN-GAME HUD OVERLAY // ACTIVE" : "IN-GAME HUD OVERLAY // HIDDEN");
      }
    } catch {
      // ignore
    }
  };

  const ORB_STYLE_ORDER: OrbStyle[] = ["dissolved_atoms", "classic_aether", "quantum_nebula", "tars_lattice"];
  const ORB_STYLE_LABELS: Record<OrbStyle, string> = {
    dissolved_atoms: "Dissolved Atomic Cloud",
    classic_aether: "Classic Aether Ribbon",
    quantum_nebula: "Quantum Stardust Mist",
    tars_lattice: "TARS Harmonic Matrix",
  };

  const cycleOrbStyle = async () => {
    const idx = ORB_STYLE_ORDER.indexOf(orbStyle);
    const next = ORB_STYLE_ORDER[(idx + 1) % ORB_STYLE_ORDER.length];
    setOrbStyle(next);
    setSubtitleMeta(`ORB DESIGN // ${ORB_STYLE_LABELS[next].toUpperCase()}`);
    await saveConfig({ orb_style: next });
  };

  const submitWhisper = (e: React.FormEvent) => {
    e.preventDefault();
    if (!whisperInput.trim() || busy) return;
    void sendMessage(whisperInput.trim(), "typed");
    setWhisperInput("");
  };

  const persona = config?.persona || DEFAULT_PERSONA;
  const moodKey = (mood || "CALM").toLowerCase();
  const moodClass = moodKey === "calm" || moodKey === "nominal" ? "" : `mood-${moodKey}`;
  const gameDotClass = `game-${gameLink.state}`;

  const showMicFilament = handsFreeListening || listening || micStatus !== "IDLE";

  if (isOverlayMode) {
    const avgShield = Math.round(
      ((ship.shields?.front ?? 100) +
        (ship.shields?.back ?? 100) +
        (ship.shields?.left ?? 100) +
        (ship.shields?.right ?? 100)) /
        4
    );
    const hostileContacts = (ship.radar_contacts || []).filter(
      (c) => c.hostile || String(c.iff || "").toLowerCase() === "hostile"
    );
    const distressedAllies = fleet.filter((a) => a.under_fire || a.incapacitated || a.status === "DISTRESS");
    const readyRefinery = refineryJobs.filter((j) => j.ready);
    const nextRefinery = refineryJobs[0] || null;
    const voiceStateLabel = listening || wakeWindowActive ? "LISTENING" : speaking ? "SPEAKING" : "STANDBY";
    const hudCrit =
      ship.alert_level === "COMBAT" ||
      hostileContacts.length > 0 ||
      distressedAllies.length > 0 ||
      (quantaniumTimer?.active && quantaniumTimer.remaining_sec <= 180);
    return (
      <div className="sc-hud-overlay">
        <div className={`sc-hud-pill ${hudCrit ? "crit" : ship.alert_level === "CAUTION" ? "warn" : ""}`}>
          <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
            <span
              className={`ambient-dot ${gameDotClass}`}
              style={{ width: 8, height: 8, borderRadius: "50%", display: "inline-block", flexShrink: 0 }}
            />
            <strong style={{ whiteSpace: "nowrap" }}>{(persona.ai_name || "AETHER").toUpperCase()}</strong>
            <span className="sc-hud-badge">{voiceStateLabel}</span>
            {config?.ship_name && (
              <span style={{ fontSize: 10, color: "#99f6e4", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                {config.ship_name}
              </span>
            )}
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
            <span style={{ fontSize: 10.5, opacity: 0.92, fontFamily: "Consolas, monospace" }}>
              {ship.master_mode} · SHLD {avgShield}% · H2 {Math.round(ship.hydrogen_fuel_pct)}% · QF{" "}
              {Math.round(ship.quantum_fuel_pct)}%
            </span>
          </div>
        </div>

        {(hostileContacts.length > 0 || distressedAllies.length > 0) && (
          <div className="sc-hud-pill crit">
            <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <AlertTriangle size={12} />
              <strong>
                {hostileContacts.length > 0
                  ? `◇ HOSTILE ${hostileContacts[0].callsign || hostileContacts[0].ship_name}`
                  : `● WINGMAN DISTRESS: ${distressedAllies[0].callsign}`}
              </strong>
            </span>
            <span className="sc-hud-badge">
              {hostileContacts.length > 0
                ? `${hostileContacts.length} TRACK${hostileContacts.length > 1 ? "S" : ""}`
                : distressedAllies[0].zone}
            </span>
          </div>
        )}

        {rallyPin && (
          <div className="sc-hud-pill rally">
            <span>
              <strong>◈ RALLY · {(rallyPin.zone || rallyPin.planet).toUpperCase()}</strong>
              {rallyPin.note ? ` — ${rallyPin.note}` : ""}
            </span>
            <span className="sc-hud-badge">{rallyPin.set_by || "LEAD"}</span>
          </div>
        )}

        {nextRefinery && (
          <div className={`sc-hud-pill ${readyRefinery.length > 0 ? "" : "warn"}`}>
            <span>
              <strong>
                REFINERY {readyRefinery.length > 0 ? "READY" : "QUEUE"}: {nextRefinery.station}
              </strong>{" "}
              · {nextRefinery.scu} SCU {nextRefinery.ore_name}
            </span>
            <span className="sc-hud-badge">
              {nextRefinery.formatted || (nextRefinery.ready ? "READY" : `${Math.ceil(nextRefinery.remaining_sec / 60)}m`)}
            </span>
          </div>
        )}

        {quantaniumTimer?.active && (
          <div className={`sc-hud-pill ${quantaniumTimer.remaining_sec <= 180 ? "crit" : "warn"}`}>
            <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <AlertTriangle size={13} />
              <strong>QUANTANIUM {quantaniumTimer.formatted}</strong>
            </span>
            <span className="sc-hud-badge">{quantaniumTimer.scu} SCU</span>
          </div>
        )}

        {serverStall?.active && (
          <div className="sc-hud-pill crit">
            <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <AlertTriangle size={13} />
              <strong>30K STALL ({serverStall.elapsed_sec}s)</strong>
            </span>
            <span className="sc-hud-badge">DO NOT ALT+F4</span>
          </div>
        )}

        {subtitle && <div className="sc-hud-sub">{subtitle}</div>}
      </div>
    );
  }

  if (launcherOpen) {
    return (
      <LauncherExperience
        config={config}
        gameLink={gameLink}
        voices={voices}
        voicesNote={voicesNote}
        orbStyle={orbStyle}
        speaking={speaking}
        audioLevelRef={audioLevelRef}
        audioFreqRef={audioFreqRef}
        onCycleOrbStyle={cycleOrbStyle}
        onSaveConfig={saveConfig}
        onRefreshVoices={refreshVoices}
        onTestVoice={(line) => {
          setTtsEnabled(true);
          ttsEnabledRef.current = true;
          speak(
            line ||
              `Hello ${persona.pilot_name}. ${persona.ai_name} vocal synthesizer is online and calibrated.`
          );
        }}
        onLaunch={(runCal) => {
          setLauncherOpen(false);
          setStageMode("core");
          if (runCal) {
            void runCalibration();
          }
        }}
      />
    );
  }

  return (
    <div className={`stage-shell ${moodClass}`}>
      {/* Whisper-subtle ambient top-left identity + animated StarCitizen.exe Game Link beacon */}
      <div
        className="ambient-brand"
        onClick={() => setSettingsOpen(true)}
        title={`${gameLink.label} — ${gameLink.detail} (Click to configure StarCitizen.exe)`}
      >
        <span className={`ambient-dot ${gameDotClass}`} />
        <div>
          <div className="ambient-name">{persona.ai_name}</div>
          <div className={`ambient-sub ${gameDotClass}`}>
            {speaking
              ? "Speaking"
              : listening || wakeWindowActive
                ? "Listening"
                : calibrating
                  ? "Calibrating"
                  : gameLink.state === "green"
                    ? ship.zone
                    : gameLink.label}
          </div>
        </div>
      </div>

      {/* Conditional 30k / Replication Layer Stall Survival Pill (STRICTLY visible only during a server stall!) */}
      {serverStall?.active && (
        <div
          className="safety-pill"
          style={{
            background: "rgba(46, 22, 4, 0.92)",
            borderColor: "rgba(251, 191, 36, 0.7)",
            color: "#fde68a",
          }}
        >
          <AlertTriangle size={15} color="#fbbf24" />
          <span>
            <strong>SERVER RECOVERY STALL ({serverStall.elapsed_sec}s)</strong> — DO NOT ALT+F4! Let shard stow ship &amp; cargo.
          </span>
        </div>
      )}

      {/* Conditional Volatile Quantanium Countdown Badge (STRICTLY visible only when active!) */}
      {quantaniumTimer?.active && (
        <div
          className={`quantanium-hud-pill ${quantaniumTimer.remaining_sec <= 180 ? "critical" : ""}`}
          title="Volatile Quantanium cargo timer active — click to open Tactical & Timers"
          onClick={() => {
            setSettingsTab("tactical");
            setSettingsOpen(true);
          }}
          style={{ cursor: "pointer" }}
        >
          <AlertTriangle size={12} />
          <span>QUANTANIUM {quantaniumTimer.formatted}</span>
          <span style={{ opacity: 0.72, fontSize: 9.5 }}>({quantaniumTimer.scu} SCU)</span>
        </div>
      )}

      {/* Conditional CIG / Star Citizen API Drift Notification Pill (STRICTLY visible only when unread updates exist) */}
      {(apiWatchStatus?.unread_count ?? 0) > 0 && (
        <div
          className={`api-update-hud-pill ${(apiWatchStatus?.breaking_unread_count ?? 0) > 0 ? "breaking" : ""}`}
          style={{ top: quantaniumTimer?.active ? 62 : 22 }}
          title="New CIG / Star Citizen API changes detected — click to inspect diffs"
          onClick={() => setApiUpdatesOpen(true)}
        >
          <Activity size={12} />
          <span>CIG API UPDATE ({apiWatchStatus?.unread_count})</span>
          {(apiWatchStatus?.breaking_unread_count ?? 0) > 0 && (
            <span style={{ fontSize: 9.5, fontWeight: 800 }}>BREAKING</span>
          )}
        </div>
      )}

      {/* Floating System Confirmation Gate Pill (Destructive Actions, Quantum Routes & Model Switches) */}
      {pendingConfirmations.map((p) => {
        const isModelSwitch = p.kind === "model_switch" || p.action_id.startsWith("switch_model:");
        const isQuantumRoute = p.kind === "quantum_route" || p.action_id.startsWith("set_quantum_route:");
        const isAdvisory = isModelSwitch || isQuantumRoute;
        return (
          <div
            key={p.token}
            className="safety-pill"
            style={
              isAdvisory
                ? {
                    background: "rgba(4, 24, 30, 0.92)",
                    borderColor: "rgba(94, 234, 212, 0.55)",
                    boxShadow: "0 0 32px rgba(45, 212, 191, 0.24)",
                    color: "#e6f7f6",
                  }
                : undefined
            }
          >
            {isQuantumRoute ? (
              <Orbit size={15} color="#5eead4" />
            ) : isModelSwitch ? (
              <Sparkles size={15} color="#5eead4" />
            ) : (
              <ShieldAlert size={15} />
            )}
            <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
              <span>
                Confirm <strong>{p.display_label || p.action_id.replace(/_/g, " ")}</strong>?
              </span>
              {p.detail_badge && (
                <span style={{ fontSize: 10, color: "#5eead4", letterSpacing: "0.05em" }}>{p.detail_badge}</span>
              )}
            </div>
            <button
              className={`btn ${isAdvisory ? "active" : "danger"}`}
              onClick={() => confirmAction(p.token, true)}
            >
              Confirm
            </button>
            <button className="btn" onClick={() => confirmAction(p.token, false)}>
              Abort
            </button>
          </div>
        );
      })}

      {/* Floating Zero-Signup In-App Party Invite Pill */}
      {pendingPartyInvites.map((inv, idx) => (
        <div
          key={inv.invite_id}
          className="safety-pill"
          style={{
            top: `${24 + (pendingConfirmations.length + idx) * 60}px`,
            background: "rgba(4, 24, 30, 0.94)",
            borderColor: "rgba(45, 212, 191, 0.6)",
            boxShadow: "0 0 32px rgba(45, 212, 191, 0.25)",
            color: "#e6f7f6",
          }}
        >
          <Users size={15} color="#5eead4" />
          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            <span>
              Party Invite from <strong>{inv.sender_callsign}</strong>
            </span>
            <span style={{ fontSize: 10, color: "#5eead4", letterSpacing: "0.05em" }}>
              {inv.sender_pilot_name || "Friend"} · {inv.sender_friend_code}
            </span>
          </div>
          <button
            className="btn active"
            style={{ borderColor: "rgba(94, 234, 212, 0.65)", color: "#99f6e4" }}
            onClick={() => void respondPartyInvite(inv.invite_id, true)}
          >
            Accept & Join
          </button>
          <button className="btn" onClick={() => void respondPartyInvite(inv.invite_id, false)}>
            Decline
          </button>
        </div>
      ))}

      {/* === STAGE 1: PURE FLOATING ACOUSTIC ORB + OBSIDIAN FLOOR REFLECTION === */}
      {stageMode === "core" && (
        <>
          <div className="orb-center-stage">
            <JarvisCore3D
              mood={mood}
              speaking={speaking}
              listening={listening || wakeWindowActive}
              variant={orbStyle}
              audioLevelRef={audioLevelRef}
              audioFreqRef={audioFreqRef}
              showReflection={true}
            />
          </div>

          {/* Lowered, softly translucent blended subtitle tucked calmly above the icon dock */}
          <div className="subtitle-stage core-sub">
            {(calibrating || showCalStrip) && calSteps.length > 0 && (
              <div className="cal-live-strip">
                {calSteps.map((s) => (
                  <div
                    key={s.id}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 8,
                      fontSize: 11,
                      color: s.status === "OK" ? "#a7f3d0" : s.status === "WARN" ? "#fde68a" : "#7aa3a5",
                      marginBottom: 4,
                    }}
                  >
                    {s.status === "OK" && <CheckCircle2 size={12} color="#10b981" />}
                    {s.status === "WARN" && <AlertTriangle size={12} color="#f59e0b" />}
                    {s.status === "RUNNING" && <Loader2 size={12} color="#2dd4bf" />}
                    <span style={{ fontWeight: 600, whiteSpace: "nowrap", flexShrink: 0 }}>{s.label}</span>
                    <span style={{ opacity: 0.72, fontSize: 10.5, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      — {s.detail}
                    </span>
                  </div>
                ))}
              </div>
            )}

            {(subtitle || speaking || busy) && (
              <button
                className="subtitle-dismiss"
                onClick={() => {
                  hardInterruptSpeechAndStream(true);
                  setSubtitle("");
                  setSubtitleMeta(speaking || busy ? "VOICE MUTED // STANDING BY" : "");
                }}
                title={speaking || busy ? "Stop AETHER Speaking (Esc)" : "Dismiss subtitle"}
                aria-label="Stop speech or dismiss subtitle"
              >
                <X size={10} />
              </button>
            )}
            {subtitle ? (
              <div className="subtitle-scroll-wrap">
                <div className="subtitle-text">{subtitle}</div>
              </div>
            ) : (
              <div className="subtitle-text idle-whisper">
                Say “Hey {persona.ai_name}”
              </div>
            )}

            <div className="subtitle-meta">
              {subtitleMeta && <span>{subtitleMeta}</span>}
              {lastIgnoredSpeech && !wakeWindowActive && (
                <span style={{ opacity: 0.65 }}>Ignored: “{lastIgnoredSpeech}”</span>
              )}
              {busy && <span style={{ color: "rgba(94, 234, 212, 0.75)" }}>Thinking...</span>}
            </div>
          </div>
        </>
      )}

      {/* === STAGE 2: FULL-VIEWPORT FRIENDS HOLOGRAM + MINI FLOATING CORNER ORB === */}
      {stageMode === "hologram" && (
        <>
          <ErrorBoundary
            title="3D Holo-Deck"
            resetKey={stageMode}
            onReset={() => setStageMode("core")}
          >
            <Suspense fallback={<div className="stage-lazy-fallback" />}>
              <HoloDeck3D
                ship={ship}
                fleet={fleet}
                selectedAlly={selectedAlly}
                onSelectAlly={setSelectedAlly}
                shipName={config?.ship_name}
                holoCommand={holoCommand}
                lastDeath={lastDeath}
                localShard={localShard}
                rallyPin={rallyPin}
                onSetRallyPin={handleSetRallyPin}
                onClearRallyPin={handleClearRallyPin}
                onOpenParty={() => setPartyOpen(true)}
                onOpenPower={() => setPowerOpen(true)}
                onInspectAllyInShipyard={(shipNm) => {
                  setStageMode("shipyard");
                  shipyardCmdSeqRef.current += 1;
                  setShipyardCommand({
                    id: shipyardCmdSeqRef.current,
                    action: "open",
                    ship_name: shipNm,
                  });
                }}
                onRequestRouteToAlly={(ally) => {
                  setPartyOpen(false);
                  const dest = ally.zone && ally.zone !== "Stanton" ? ally.zone : ally.planet;
                  void sendMessageRef.current(`set a route to ${dest}`, "typed");
                }}
              />
            </Suspense>
          </ErrorBoundary>
          {(subtitle || busy) && (
            <div className="subtitle-stage stage-overlay-sub holo-sub">
              {(subtitle || speaking || busy) && (
                <button
                  className="subtitle-dismiss"
                  onClick={() => {
                    hardInterruptSpeechAndStream(true);
                    setSubtitle("");
                    setSubtitleMeta(speaking || busy ? "VOICE MUTED // STANDING BY" : "");
                  }}
                  title="Stop AETHER speaking & dismiss"
                  aria-label="Stop speech or dismiss subtitle"
                >
                  <X size={10} />
                </button>
              )}
              <div className="subtitle-scroll-wrap">
                <div className="subtitle-text" style={{ fontSize: 12.5 }}>
                  {subtitle || "Thinking..."}
                </div>
              </div>
              {busy && (
                <div className="subtitle-meta">
                  <span style={{ color: "rgba(94, 234, 212, 0.78)" }}>Thinking...</span>
                </div>
              )}
            </div>
          )}
          <div
            className="orb-corner-pip"
            onClick={() => setStageMode("core")}
            title={`Return to ${persona.ai_name} Core`}
          >
            <JarvisCore3D
              mood={mood}
              speaking={speaking}
              listening={listening || wakeWindowActive}
              variant={orbStyle}
              audioLevelRef={audioLevelRef}
              audioFreqRef={audioFreqRef}
              showReflection={false}
            />
          </div>
        </>
      )}

      {/* === STAGE 3: SLEEK 3D SHIP VIEWER, COMPONENT UPGRADES & SHOPPING LIST === */}
      {stageMode === "shipyard" && (
        <>
          <ErrorBoundary
            title="Ship Builder & Loadout Viewer"
            resetKey={stageMode}
            onReset={() => setStageMode("core")}
          >
            <Suspense fallback={<div className="stage-lazy-fallback" />}>
              <ShipBay3D
                shipTelemetry={ship}
                configuredShipName={config?.ship_name}
                shipyardCommand={shipyardCommand}
                onAnnounce={(m) => setSubtitleMeta(m)}
                onPlotRouteOnHolo={(route) => {
                  setStageMode("hologram");
                  holoCmdSeqRef.current += 1;
                  setHoloCommand({
                    id: holoCmdSeqRef.current,
                    action: "plot_route",
                    system: route.system,
                    target: route.to_node,
                    route,
                  });
                }}
              />
            </Suspense>
          </ErrorBoundary>
          {(subtitle || busy) && (
            <div className="subtitle-stage stage-overlay-sub shipyard-sub">
              {(subtitle || speaking || busy) && (
                <button
                  className="subtitle-dismiss"
                  onClick={() => {
                    hardInterruptSpeechAndStream(true);
                    setSubtitle("");
                    setSubtitleMeta(speaking || busy ? "VOICE MUTED // STANDING BY" : "");
                  }}
                  title="Stop AETHER speaking & dismiss"
                  aria-label="Stop speech or dismiss subtitle"
                >
                  <X size={10} />
                </button>
              )}
              <div className="subtitle-scroll-wrap">
                <div className="subtitle-text" style={{ fontSize: 12.5 }}>
                  {subtitle || "Thinking..."}
                </div>
              </div>
              {busy && (
                <div className="subtitle-meta">
                  <span style={{ color: "rgba(94, 234, 212, 0.78)" }}>Thinking...</span>
                </div>
              )}
            </div>
          )}
          <div
            className="orb-corner-pip shipyard-orb-pip"
            onClick={() => setStageMode("core")}
            title={`Return to ${persona.ai_name} Core`}
          >
            <JarvisCore3D
              mood={mood}
              speaking={speaking}
              listening={listening || wakeWindowActive}
              variant={orbStyle}
              audioLevelRef={audioLevelRef}
              audioFreqRef={audioFreqRef}
              showReflection={false}
            />
          </div>
        </>
      )}

      {/* Subtle floating mic level filament ONLY when mic is live */}
      {showMicFilament && (
        <div className="mic-filament">
          <span>{micStatus}</span>
          <div className="bar-track" style={{ width: 90, height: 4 }}>
            <div
              className="bar-fill"
              style={{ width: `${Math.max(6, Math.round(micLevel * 100))}%` }}
            />
          </div>
        </div>
      )}

      {/* Ultra-Clean Tiny Icon-Only Floating Bottom Dock */}
      <div className="bottom-dock">
        <button
          className="btn dock-icon"
          onClick={() => setLauncherOpen(true)}
          title="Open Pre-Flight Launcher & Guide"
          aria-label="Open Pre-Flight Launcher and Guide"
        >
          <Rocket size={14} />
        </button>
        <button
          className={`btn dock-icon ${stageMode === "core" ? "active" : ""}`}
          onClick={() => setStageMode("core")}
          title="Core View"
          aria-label="Core View"
        >
          <CircleDot size={14} />
        </button>
        <button
          className={`btn dock-icon ${stageMode === "hologram" ? "active" : ""}`}
          onClick={() => setStageMode("hologram")}
          title="3D Star Citizen Hologram"
          aria-label="3D Star Citizen Hologram"
        >
          <Orbit size={14} />
        </button>
        <button
          className={`btn dock-icon ${stageMode === "shipyard" ? "active" : ""}`}
          onClick={() => setStageMode("shipyard")}
          title="3D Ship Viewer & Upgrades"
          aria-label="3D Ship Viewer and Upgrades"
        >
          <Wrench size={14} />
        </button>
        <button
          className="btn dock-icon"
          onClick={cycleOrbStyle}
          title={`Cycle Orb Design (${ORB_STYLE_LABELS[orbStyle]})`}
          aria-label="Cycle Orb Design"
        >
          <Atom size={14} />
        </button>
        <button
          className={`btn dock-icon ${overlayActive ? "active" : ""}`}
          onClick={() => void toggleHudOverlay()}
          title="Toggle Click-Through Star Citizen HUD Overlay"
          aria-label="Toggle Click-Through HUD Overlay"
        >
          <Layers size={14} />
        </button>
        <button
          className={`btn dock-icon ${
            partyOpen || partyStatus?.lobby?.active || partyStatus?.p2p?.active ? "active" : ""
          }`}
          onClick={() => setPartyOpen(true)}
          title={
            pendingPartyInvites.length > 0
              ? `In-App Party (${pendingPartyInvites.length} pending invite)`
              : "In-App Party & Friend Sync"
          }
          aria-label="Open In-App Party"
          style={{ position: "relative" }}
        >
          <Users size={14} />
          {pendingPartyInvites.length > 0 && (
            <span
              style={{
                position: "absolute",
                top: 3,
                right: 3,
                width: 6,
                height: 6,
                borderRadius: "50%",
                background: "#2dd4bf",
                boxShadow: "0 0 8px #2dd4bf",
              }}
            />
          )}
        </button>
        <button
          className={`btn dock-icon ${powerOpen ? "active" : ""}`}
          onClick={() => setPowerOpen(true)}
          title="Ship Power & Engineering MFD"
          aria-label="Open Ship Power MFD"
        >
          <Zap size={14} />
        </button>

        <div className="dock-divider" />

        <button
          className={`btn dock-icon ${calibrating || hasCalibratedOnce ? "active" : ""}`}
          onClick={runCalibration}
          disabled={calibrating}
          title={calibrating ? "Calibrating Systems..." : "Power On & Calibrate"}
          aria-label="Power On and Calibrate"
        >
          <Power size={14} />
        </button>
        <button
          className="btn dock-icon"
          onClick={() => setShowPersonaModal(true)}
          title="Personality Setup"
          aria-label="Personality Setup"
        >
          <Sparkles size={14} />
        </button>

        <div className="dock-divider" />

        <button
          className={`btn dock-icon ${handsFreeListening ? "active" : ""}`}
          onClick={toggleHandsFree}
          title={
            handsFreeListening
              ? `Wake Listening Active ("Hey ${persona.ai_name}") — Click to Stop`
              : `Enable Hands-Free Wake ("Hey ${persona.ai_name}")`
          }
          aria-label="Hands-Free Wake Listening"
        >
          <Ear size={14} />
        </button>
        <button
          className={`btn dock-icon ${listening && !handsFreeListening ? "danger" : ""}`}
          onClick={toggleMic}
          title={listening && !handsFreeListening ? "Stop Push-to-Talk" : "Push-to-Talk"}
          aria-label="Push-to-Talk"
        >
          {listening && !handsFreeListening ? <MicOff size={14} /> : <Mic size={14} />}
        </button>

        <div className="dock-divider" />

        <form onSubmit={submitWhisper} style={{ display: "flex", alignItems: "center", gap: 4 }}>
          <input
            className="dock-input"
            placeholder={`Message ${persona.ai_name}...`}
            value={whisperInput}
            onChange={(e) => setWhisperInput(e.target.value)}
          />
          <button className="btn dock-icon" type="submit" disabled={busy} title="Send" aria-label="Send">
            <Send size={13} />
          </button>
        </form>

        <button
          className={`btn dock-icon ${ttsEnabled ? "active" : ""}`}
          onClick={() => {
            const next = !ttsEnabled;
            ttsEnabledRef.current = isOverlayMode ? false : next;
            setTtsEnabled(next);
            if (!next) {
              stopSpeechAndClearQueue();
            }
            void saveConfig({ tts_enabled: next });
          }}
          title={ttsEnabled ? "Mute Voice" : "Unmute Voice"}
          aria-label={ttsEnabled ? "Mute Voice" : "Unmute Voice"}
        >
          {ttsEnabled ? <Volume2 size={13} /> : <VolumeX size={13} />}
        </button>
      </div>

      {/* Unobtrusive CIG API Drift Watcher FAB beside Settings Gear */}
      <button
        className={`api-watch-fab ${(apiWatchStatus?.unread_count ?? 0) > 0 ? "has-unread" : ""} ${(apiWatchStatus?.breaking_unread_count ?? 0) > 0 ? "breaking" : ""}`}
        onClick={() => setApiUpdatesOpen(true)}
        title={`CIG / Star Citizen API Monitor (${apiWatchStatus?.unread_count ?? 0} unread changes)`}
        aria-label="Open CIG API Monitor"
      >
        <Activity size={16} />
        {(apiWatchStatus?.unread_count ?? 0) > 0 && (
          <span className="api-fab-badge">{apiWatchStatus?.unread_count}</span>
        )}
      </button>

      {/* Tiny unobtrusive Settings Gear tucked quietly in bottom-right corner */}
      <button
        className="gear-fab"
        onClick={() => setSettingsOpen(true)}
        title={`Settings & Diagnostics (Player2 Heartbeat #${heartbeat?.count ?? 0})`}
        aria-label="Open Settings"
      >
        <Settings size={17} />
        {heartbeat?.last_ok && <span className="gear-hb-dot" />}
      </button>

      {/* Dedicated CIG / Star Citizen API Changes & Extracted .proto Window */}
      {apiUpdatesOpen && (
        <ErrorBoundary
          title="CIG API Monitor"
          resetKey={apiUpdatesOpen ? "open" : "closed"}
          onReset={() => setApiUpdatesOpen(false)}
        >
          <Suspense fallback={null}>
            <ApiUpdatesModal
              visible={apiUpdatesOpen}
              status={apiWatchStatus}
              config={config}
              onClose={() => setApiUpdatesOpen(false)}
              onStatusChange={setApiWatchStatus}
              onSaveConfig={saveConfig}
            />
          </Suspense>
        </ErrorBoundary>
      )}

      {/* Zero-Signup In-App Party & Friend Location Sync Modal */}
      {partyOpen && (
        <ErrorBoundary
          title="Party & Wing Sync"
          resetKey={partyOpen ? "open" : "closed"}
          onReset={() => setPartyOpen(false)}
        >
          <Suspense fallback={null}>
            <PartyModal
              visible={partyOpen}
              status={partyStatus}
              config={config}
              localShard={localShard}
              fleet={fleet}
              onClose={() => setPartyOpen(false)}
              onRefresh={fetchPartyStatus}
              onSaveConfig={saveConfig}
              onLocateAlly={(ally) => {
                setPartyOpen(false);
                setStageMode("hologram");
                setSelectedAlly(ally);
                holoCmdSeqRef.current += 1;
                setHoloCommand({ id: holoCmdSeqRef.current, action: "focus_ally", target: ally.callsign });
              }}
              onInspectAllyShip={(ally) => {
                setPartyOpen(false);
                setStageMode("hologram");
                setSelectedAlly(ally);
                holoCmdSeqRef.current += 1;
                setHoloCommand({
                  id: holoCmdSeqRef.current,
                  action: "inspect_ally_ship",
                  target: ally.callsign,
                  view_mode: "ally_ship",
                });
              }}
              onPlotRouteToAlly={(ally) => {
                setPartyOpen(false);
                const dest = ally.zone && ally.zone !== "Stanton" ? ally.zone : ally.planet;
                void sendMessageRef.current(`set a route to ${dest}`, "typed");
              }}
              onRespondInvite={respondPartyInvite}
            />
          </Suspense>
        </ErrorBoundary>
      )}

      {/* Interactive Ship Power & Engineering MFD Modal */}
      {powerOpen && (
        <ErrorBoundary
          title="Ship Power MFD"
          resetKey={powerOpen ? "open" : "closed"}
          onReset={() => setPowerOpen(false)}
        >
          <Suspense fallback={null}>
            <PowerModal
              visible={powerOpen}
              ship={ship}
              config={config}
              onClose={() => setPowerOpen(false)}
              onSpeak={speak}
            />
          </Suspense>
        </ErrorBoundary>
      )}

      {/* Hidden Settings & Diagnostics Modal (Systems, RAG, Receipts, Persona, Config) */}
      {settingsOpen && (
        <ErrorBoundary
          title="Settings & Diagnostics"
          resetKey={settingsOpen ? "open" : "closed"}
          onReset={() => setSettingsOpen(false)}
        >
          <Suspense fallback={null}>
            <SettingsModal
              visible={settingsOpen}
              activeTab={settingsTab}
              onTabChange={setSettingsTab}
              ship={ship}
              config={config}
              heartbeat={heartbeat}
              gameLink={gameLink}
              currentMood={mood}
              voices={voices}
              voicesNote={voicesNote}
              refreshTick={refreshTick}
              onClose={() => setSettingsOpen(false)}
              onStartCalibration={runCalibration}
              onOpenPersonaInterview={() => setShowPersonaModal(true)}
              onExecuteAction={executeAction}
              onTriggerScenario={triggerScenario}
              onPreviewGameLink={previewGameLink}
              onSetMood={applyMood}
              onSaveConfig={saveConfig}
              onSavePersona={handleSavePersonaDirect}
              onPingHeartbeat={pingHeartbeat}
              onRefreshVoices={refreshVoices}
              onTestVoice={() =>
                speak(`Hello ${persona.pilot_name}. ${persona.ai_name} vocal synthesizer is online and calibrated.`)
              }
              onOpenApiUpdates={() => {
                setSettingsOpen(false);
                setApiUpdatesOpen(true);
              }}
              onOpenPower={() => {
                setSettingsOpen(false);
                setPowerOpen(true);
              }}
              onPlotRouteOnHolo={(route: HoloRouteDescriptor) => {
                setSettingsOpen(false);
                setStageMode("hologram");
                holoCmdSeqRef.current += 1;
                setHoloCommand({
                  id: holoCmdSeqRef.current,
                  action: "plot_route",
                  system: route.system,
                  target: route.to_node,
                  route,
                });
              }}
            />
          </Suspense>
        </ErrorBoundary>
      )}

      {/* Person-to-AI Personality Interview Modal (only shown when invoked) */}
      {showPersonaModal && (
        <ErrorBoundary
          title="Personality Calibration"
          resetKey={showPersonaModal ? "open" : "closed"}
          onReset={() => setShowPersonaModal(false)}
        >
          <Suspense fallback={null}>
            <CalibrationOverlay
              visible={showPersonaModal}
              initialMode="personality"
              calibrating={calibrating}
              steps={calSteps}
              result={calResult}
              persona={persona}
              onStartCalibration={runCalibration}
              onSpeakPrompt={speak}
              onCompletePersonaInterview={handleCompletePersonaInterview}
              onDismiss={() => setShowPersonaModal(false)}
            />
          </Suspense>
        </ErrorBoundary>
      )}
    </div>
  );
}
