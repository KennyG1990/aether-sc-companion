import React, { useEffect, useState } from "react";
import { Cpu, Flame, Power, Shield, Sliders, X, Zap } from "lucide-react";
import type { AetherConfigData, ShipPowerState, ShipTelemetry } from "../types";

interface PowerModalProps {
  visible: boolean;
  ship: ShipTelemetry;
  config: AetherConfigData | null;
  onClose: () => void;
  onSpeak?: (text: string) => void;
}

const DEFAULT_POWER: ShipPowerState = {
  master_on: true,
  throttle_pct: 100,
  preset: "BALANCED",
  weapons_on: true,
  thrusters_on: true,
  shields_on: true,
  weapons_pct: 33,
  thrusters_pct: 34,
  shields_pct: 33,
  weapons_pips: 4,
  thrusters_pips: 4,
  shields_pips: 4,
  max_pips_per_sys: 8,
  total_pip_pool: 12,
  shield_bias: "BALANCED",
  telemetry_authority: "commanded_state",
};

export const PowerModal: React.FC<PowerModalProps> = ({
  visible,
  ship,
  config,
  onClose,
}) => {
  const [livePower, setLivePower] = useState<ShipPowerState>(ship.power_state || DEFAULT_POWER);
  const [keybindEnabled, setKeybindEnabled] = useState<boolean>(Boolean(config?.keybind_bridge_enabled));
  const [xmlFound, setXmlFound] = useState<boolean>(false);
  const [busy, setBusy] = useState<boolean>(false);
  const [notice, setNotice] = useState<string | null>(null);

  const fetchPowerStatus = async () => {
    try {
      const res = await fetch("/api/power/status");
      if (res.ok) {
        const d = await res.json();
        if (d.power_state) setLivePower(d.power_state);
        if (typeof d.keybind_bridge_enabled === "boolean") setKeybindEnabled(d.keybind_bridge_enabled);
        if (typeof d.xml_found === "boolean") setXmlFound(d.xml_found);
      }
    } catch {
      // ignore transient offline
    }
  };

  useEffect(() => {
    if (ship.power_state) {
      setLivePower(ship.power_state);
    }
  }, [ship.power_state]);

  useEffect(() => {
    if (visible) {
      void fetchPowerStatus();
    }
  }, [visible]);

  if (!visible) return null;

  const sendPowerCmd = async (payload: Record<string, unknown>) => {
    setBusy(true);
    try {
      const res = await fetch("/api/power/control", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      const d = await res.json();
      if (d.power_state) {
        setLivePower(d.power_state);
      }
      if (d.summary) {
        setNotice(String(d.summary));
      }
    } catch {
      setNotice("Failed to contact /api/power/control.");
    } finally {
      setBusy(false);
    }
  };

  const p = livePower || DEFAULT_POWER;
  const isCig50 = p.telemetry_authority.includes("cig_grpc_5_0");
  const isCigLive = p.telemetry_authority.includes("cig_grpc");
  const authorityLabel = isCig50
    ? "LIVE STAR CITIZEN 5.0 GRPC POWER + ANNUNCIATORS"
    : isCigLive
    ? "LIVE CIG GRPC ANNUNCIATORS + COMMANDED"
    : keybindEnabled
    ? "COMMANDED + SC FOREGROUND KEYBINDS"
    : "COMMANDED TELEMETRY (KEYBIND BRIDGE OFF)";

  const channels: Array<{
    key: "weapons" | "thrusters" | "shields";
    label: string;
    keyHint: string;
    accent: string;
    on: boolean;
    pct: number;
    pips: number;
    preset: string;
    onField: string;
    pipsField: string;
    deltaField: string;
  }> = [
    {
      key: "weapons",
      label: "WEAPONS CAPACITOR",
      keyHint: "P · F5",
      accent: "#f87171",
      on: p.weapons_on && p.master_on,
      pct: p.weapons_pct,
      pips: p.weapons_pips,
      preset: "WEAPONS",
      onField: "weapons_on",
      pipsField: "weapons_pips",
      deltaField: "delta_weapons_pips",
    },
    {
      key: "thrusters",
      label: "THRUSTERS / IFCS",
      keyHint: "I · F6",
      accent: "#fbbf24",
      on: p.thrusters_on && p.master_on,
      pct: p.thrusters_pct,
      pips: p.thrusters_pips,
      preset: "THRUSTERS",
      onField: "thrusters_on",
      pipsField: "thrusters_pips",
      deltaField: "delta_thrusters_pips",
    },
    {
      key: "shields",
      label: "SHIELD GENERATORS",
      keyHint: "O · F7",
      accent: "#38bdf8",
      on: p.shields_on && p.master_on,
      pct: p.shields_pct,
      pips: p.shields_pips,
      preset: "SHIELDS",
      onField: "shields_on",
      pipsField: "shields_pips",
      deltaField: "delta_shields_pips",
    },
  ];

  const ann = p.annunciators;
  const annStatus = (code?: number) => {
    if (!isCigLive) return "N/A";
    if (!code || code === 0) return "OK";
    if (code <= 2) return "NOM";
    if (code <= 4) return "WARN";
    return "CRIT";
  };

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(2, 8, 12, 0.72)",
        backdropFilter: "blur(8px)",
        zIndex: 60,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 16,
      }}
    >
      <div
        role="dialog"
        aria-label="Ship Power & Engineering MFD"
        style={{
          width: "min(700px, calc(100vw - 36px))",
          maxHeight: "min(670px, calc(100vh - 88px))",
          overflowY: "auto",
          background: "rgba(4, 16, 22, 0.96)",
          border: "1px solid rgba(45, 212, 191, 0.35)",
          borderRadius: 14,
          boxShadow: "0 18px 60px rgba(0, 0, 0, 0.7), 0 0 36px rgba(45, 212, 191, 0.14)",
          padding: 18,
          color: "#dff6f4",
          display: "flex",
          flexDirection: "column",
          gap: 12,
        }}
      >
        {/* Header */}
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
          <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <Zap size={16} color="#5eead4" />
              <span style={{ fontWeight: 700, fontSize: 13.5, letterSpacing: "0.08em", textTransform: "uppercase", color: "#99f6e4" }}>
                Ship Power &amp; Engineering MFD
              </span>
              <span
                style={{
                  fontSize: 10,
                  padding: "2px 7px",
                  borderRadius: 999,
                  border: "1px solid rgba(94, 234, 212, 0.35)",
                  background: p.master_on ? "rgba(16, 185, 129, 0.16)" : "rgba(244, 63, 94, 0.18)",
                  color: p.master_on ? "#6ee7b7" : "#fda4af",
                  fontWeight: 700,
                }}
              >
                {p.preset}
              </span>
            </div>
            <div style={{ fontSize: 10.5, color: "#7ea8ad" }}>
              {config?.ship_name ? config.ship_name : "No Active Vessel"} · {authorityLabel}
            </div>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <button
              className={`btn ${p.master_on ? "active" : "danger"}`}
              disabled={busy}
              onClick={() => void sendPowerCmd({ master_on: !p.master_on })}
              title="Toggle Master Ship Power (SC Key: U)"
              style={{ fontSize: 11, display: "flex", alignItems: "center", gap: 5 }}
            >
              <Power size={12} />
              {p.master_on ? "MASTER: ON" : "MASTER: OFFLINE"}
            </button>
            <button className="btn icon-only" onClick={onClose} aria-label="Close Power MFD" title="Close">
              <X size={14} />
            </button>
          </div>
        </div>

        {/* 3-Channel Interactive Power Matrix */}
        <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          {channels.map((ch) => (
            <div
              key={ch.key}
              style={{
                padding: "10px 12px",
                borderRadius: 10,
                border: `1px solid ${ch.on ? "rgba(94, 234, 212, 0.24)" : "rgba(255,255,255,0.08)"}`,
                background: ch.on ? "rgba(8, 28, 36, 0.72)" : "rgba(8, 14, 18, 0.65)",
                opacity: ch.on ? 1 : 0.72,
                display: "flex",
                flexDirection: "column",
                gap: 8,
              }}
            >
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8, flexWrap: "wrap" }}>
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <span style={{ fontSize: 11.5, fontWeight: 700, letterSpacing: "0.07em", color: ch.accent }}>
                    {ch.label}
                  </span>
                  <span style={{ fontSize: 10, color: "#6c989d" }}>[{ch.keyHint}]</span>
                </div>

                <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                  <span style={{ fontSize: 12, fontWeight: 700, color: "#ecfeff", minWidth: 74, textAlign: "right" }}>
                    {ch.on ? `${ch.pct}% (${ch.pips}/8)` : "OFF (0%)"}
                  </span>
                  <button
                    className={`btn ${ch.on ? "active" : ""}`}
                    disabled={busy}
                    onClick={() => void sendPowerCmd({ [ch.onField]: !ch.on })}
                    style={{ fontSize: 10.5, padding: "3px 8px" }}
                  >
                    {ch.on ? "PWR ON" : "PWR OFF"}
                  </button>
                  <button
                    className="btn"
                    disabled={busy || !ch.on || ch.pips <= 1}
                    onClick={() => void sendPowerCmd({ [ch.deltaField]: -1 })}
                    style={{ fontSize: 11, padding: "3px 8px" }}
                    title="Decrease 1 pip"
                  >
                    -
                  </button>
                  <button
                    className="btn"
                    disabled={busy || ch.pips >= 8}
                    onClick={() => void sendPowerCmd({ [ch.deltaField]: 1 })}
                    style={{ fontSize: 11, padding: "3px 8px" }}
                    title="Increase 1 pip"
                  >
                    +
                  </button>
                  <button
                    className="btn"
                    disabled={busy}
                    onClick={() => void sendPowerCmd({ preset: ch.preset })}
                    style={{ fontSize: 10.5, padding: "3px 8px" }}
                    title={`Focus maximum power to ${ch.key}`}
                  >
                    MAX
                  </button>
                </div>
              </div>

              {/* 8 Interactive Pip Segments */}
              <div style={{ display: "grid", gridTemplateColumns: "repeat(8, minmax(0, 1fr))", gap: 5 }}>
                {[1, 2, 3, 4, 5, 6, 7, 8].map((idx) => {
                  const filled = ch.on && idx <= ch.pips;
                  return (
                    <button
                      key={idx}
                      type="button"
                      disabled={busy}
                      onClick={() => void sendPowerCmd({ [ch.pipsField]: idx })}
                      title={`Set ${ch.key} to ${idx}/8 pips`}
                      style={{
                        height: 12,
                        borderRadius: 4,
                        border: `1px solid ${filled ? ch.accent : "rgba(255,255,255,0.12)"}`,
                        background: filled ? ch.accent : "rgba(255,255,255,0.04)",
                        boxShadow: filled ? `0 0 10px ${ch.accent}55` : "none",
                        cursor: busy ? "wait" : "pointer",
                      }}
                    />
                  );
                })}
              </div>
            </div>
          ))}
        </div>

        {/* Tactical Presets */}
        <div
          style={{
            padding: "10px 12px",
            borderRadius: 10,
            border: "1px solid rgba(45, 212, 191, 0.2)",
            background: "rgba(6, 22, 28, 0.72)",
            display: "flex",
            flexDirection: "column",
            gap: 8,
          }}
        >
          <div style={{ fontSize: 10.5, fontWeight: 700, letterSpacing: "0.08em", color: "#8ac7c3", display: "flex", alignItems: "center", gap: 6 }}>
            <Sliders size={12} /> TACTICAL POWER PRESETS
          </div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
            {[
              { id: "BALANCED", label: "BALANCED (F8)" },
              { id: "WEAPONS", label: "ATTACK · WPN (F5)" },
              { id: "THRUSTERS", label: "PURSUIT · THR (F6)" },
              { id: "SHIELDS", label: "FORTRESS · SHD (F7)" },
              { id: "STEALTH", label: "STEALTH (LOW EM)" },
              { id: "ALL_ON", label: "ALL ON" },
              { id: "COLD_DARK", label: "COLD & DARK" },
            ].map((pr) => (
              <button
                key={pr.id}
                className={`btn ${p.preset === pr.id ? "active" : ""}`}
                disabled={busy}
                onClick={() => void sendPowerCmd({ preset: pr.id })}
                style={{ fontSize: 10.5, padding: "4px 9px" }}
              >
                {pr.label}
              </button>
            ))}
          </div>
        </div>

        {/* Reactor Output Throttle & Shield Quadrant Bias */}
        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(260px, 1fr))", gap: 10 }}>
          <div
            style={{
              padding: "10px 12px",
              borderRadius: 10,
              border: "1px solid rgba(45, 212, 191, 0.2)",
              background: "rgba(6, 22, 28, 0.72)",
              display: "flex",
              flexDirection: "column",
              gap: 8,
            }}
          >
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontSize: 10.5, fontWeight: 700, letterSpacing: "0.08em", color: "#8ac7c3", display: "flex", alignItems: "center", gap: 5 }}>
                <Flame size={12} color="#fbbf24" /> REACTOR THROTTLE
              </span>
              <span style={{ fontSize: 12, fontWeight: 700, color: "#fef3c7" }}>{p.throttle_pct}%</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              step={5}
              value={p.throttle_pct}
              disabled={busy}
              onChange={(e) => void sendPowerCmd({ throttle_pct: Number(e.target.value) })}
              style={{ width: "100%", accentColor: "#2dd4bf" }}
            />
            <div style={{ display: "flex", gap: 6 }}>
              {[25, 50, 75, 100].map((v) => (
                <button
                  key={v}
                  className={`btn ${p.throttle_pct === v ? "active" : ""}`}
                  disabled={busy}
                  onClick={() => void sendPowerCmd({ throttle_pct: v })}
                  style={{ flex: 1, fontSize: 10.5, padding: "3px 6px" }}
                >
                  {v}%
                </button>
              ))}
            </div>
          </div>

          <div
            style={{
              padding: "10px 12px",
              borderRadius: 10,
              border: "1px solid rgba(45, 212, 191, 0.2)",
              background: "rgba(6, 22, 28, 0.72)",
              display: "flex",
              flexDirection: "column",
              gap: 8,
            }}
          >
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontSize: 10.5, fontWeight: 700, letterSpacing: "0.08em", color: "#8ac7c3", display: "flex", alignItems: "center", gap: 5 }}>
                <Shield size={12} color="#38bdf8" /> SHIELD QUADRANT BIAS
              </span>
              <span style={{ fontSize: 10.5, fontWeight: 700, color: "#7dd3fc" }}>{p.shield_bias}</span>
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
              {[
                { id: "FRONT", lbl: "FWD (8)" },
                { id: "BACK", lbl: "AFT (2)" },
                { id: "LEFT", lbl: "PORT (4)" },
                { id: "RIGHT", lbl: "STBD (6)" },
                { id: "BALANCED", lbl: "EQUAL (5)" },
              ].map((sb) => (
                <button
                  key={sb.id}
                  className={`btn ${p.shield_bias === sb.id ? "active" : ""}`}
                  disabled={busy}
                  onClick={() => void sendPowerCmd({ shield_bias: sb.id })}
                  style={{ fontSize: 10.5, padding: "4px 8px" }}
                >
                  {sb.lbl}
                </button>
              ))}
            </div>
          </div>
        </div>

        {/* Footer: CIG gRPC Annunciators + Notice */}
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
            paddingTop: 4,
            borderTop: "1px solid rgba(45, 212, 191, 0.14)",
            fontSize: 10.5,
            color: "#7ea8ad",
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
            <Cpu size={12} color="#5eead4" />
            <span>
              CIG Annunciators: PWR {annStatus(ann?.pwr)} · WPN {annStatus(ann?.wpn)} · THR {annStatus(ann?.thr)} · SHLD {annStatus(ann?.shld)} · COOL {annStatus(ann?.cool)}
            </span>
            {isCig50 && (
              <span style={{ color: "#5eead4" }}>
                · 5.0 Sys: COOL {p.coolers_on !== false ? "ON" : "OFF"} · LIFE {p.life_support_on !== false ? "ON" : "OFF"} · GRAV {p.gravity_generators_on !== false ? "ON" : "OFF"} · SENS {p.sensors_on !== false ? "ON" : "OFF"} · EMIT {p.shield_emitters_on !== false ? "ON" : "OFF"}
              </span>
            )}
          </div>
          <span>
            {xmlFound ? "actionmaps.xml synced" : "SC 4.x defaults"} · Voice: &ldquo;Hey {config?.persona?.ai_name || "Aether"}, max power to shields&rdquo;
          </span>
        </div>

        {notice && (
          <div
            style={{
              padding: "6px 10px",
              borderRadius: 8,
              background: "rgba(45, 212, 191, 0.08)",
              border: "1px solid rgba(45, 212, 191, 0.28)",
              color: "#ccfbf1",
              fontSize: 11,
            }}
          >
            {notice}
          </div>
        )}
      </div>
    </div>
  );
};
