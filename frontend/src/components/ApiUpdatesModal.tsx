import React, { useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  Check,
  CheckCircle2,
  Copy,
  FileCode2,
  RefreshCw,
  ShieldCheck,
  X,
} from "lucide-react";
import {
  AetherConfigData,
  CigApiChangeEvent,
  CigApiProtoPayload,
  CigApiWatchStatus,
  UpdaterStatusInfo,
} from "../types";

interface ApiUpdatesModalProps {
  visible: boolean;
  status: CigApiWatchStatus | null;
  config: AetherConfigData | null;
  onClose: () => void;
  onStatusChange: (status: CigApiWatchStatus) => void;
  onSaveConfig: (patch: Record<string, unknown>) => Promise<void>;
}

const SOURCE_LABELS: Record<string, string> = {
  cig_grpc_proto: "CIG gRPC Proto",
  cig_gamelog_build: "Game.log Build",
  sc_wiki_api: "SC Wiki v2",
  uex_economy_api: "UEX 2.0",
};

function formatTime(epoch: number): string {
  if (!epoch || epoch <= 0) return "—";
  try {
    return new Date(epoch * 1000).toLocaleString();
  } catch {
    return "—";
  }
}

export const ApiUpdatesModal: React.FC<ApiUpdatesModalProps> = ({
  visible,
  status,
  config,
  onClose,
  onStatusChange,
  onSaveConfig,
}) => {
  const [subTab, setSubTab] = useState<"changes" | "proto">("changes");
  const [filterMode, setFilterMode] = useState<"all" | "unread" | "breaking">("all");
  const [events, setEvents] = useState<CigApiChangeEvent[]>([]);
  const [protoPayload, setProtoPayload] = useState<CigApiProtoPayload | null>(null);
  const [protoFilter, setProtoFilter] = useState("");
  const [checking, setChecking] = useState(false);
  const [ackBusy, setAckBusy] = useState(false);
  const [copiedProto, setCopiedProto] = useState(false);
  const [updaterInfo, setUpdaterInfo] = useState<UpdaterStatusInfo | null>(config?.updater ?? null);
  const [updaterBusy, setUpdaterBusy] = useState(false);

  const loadHistoryAndProto = async () => {
    try {
      const [stRes, hRes, pRes] = await Promise.all([
        fetch("/api/cig-api/status"),
        fetch("/api/cig-api/history?limit=120"),
        fetch("/api/cig-api/proto"),
      ]);
      if (stRes.ok) {
        onStatusChange(await stRes.json());
      }
      if (hRes.ok) {
        const hd = await hRes.json();
        setEvents(hd.events || []);
      }
      if (pRes.ok) {
        setProtoPayload(await pRes.json());
      }
    } catch {
      // ignore transient network errors while local server reloads
    }
  };

  useEffect(() => {
    if (!visible) return;
    setUpdaterInfo(config?.updater ?? null);
    void loadHistoryAndProto();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [visible]);

  if (!visible) return null;

  const runCheckNow = async () => {
    setChecking(true);
    try {
      const res = await fetch("/api/cig-api/check", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ force_rescan: true, include_remote: true }),
      });
      if (res.ok) {
        const data = await res.json();
        if (data.status) onStatusChange(data.status);
      }
      await loadHistoryAndProto();
    } finally {
      setChecking(false);
    }
  };

  const acknowledgeChanges = async (eventId?: string) => {
    setAckBusy(true);
    try {
      const res = await fetch("/api/cig-api/ack", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(eventId ? { id: eventId } : {}),
      });
      if (res.ok) {
        const data = await res.json();
        if (data.status) onStatusChange(data.status);
      }
      await loadHistoryAndProto();
    } finally {
      setAckBusy(false);
    }
  };

  const checkAppUpdate = async () => {
    setUpdaterBusy(true);
    try {
      const res = await fetch("/api/updater/check", { method: "POST" });
      if (res.ok) setUpdaterInfo(await res.json());
    } finally {
      setUpdaterBusy(false);
    }
  };

  const stageAppUpdate = async () => {
    setUpdaterBusy(true);
    try {
      const res = await fetch("/api/updater/stage", { method: "POST" });
      if (res.ok) setUpdaterInfo(await res.json());
    } finally {
      setUpdaterBusy(false);
    }
  };

  const unreadCount = status?.unread_count ?? events.filter((e) => !e.acknowledged).length;
  const breakingCount =
    status?.breaking_unread_count ??
    events.filter((e) => !e.acknowledged && e.severity === "BREAKING").length;

  const visibleEvents = events.filter((ev) => {
    if (filterMode === "unread" && ev.acknowledged) return false;
    if (filterMode === "breaking" && ev.severity !== "BREAKING") return false;
    return true;
  });

  const watchIntervalValue =
    config?.api_watch_enabled === false ? 0 : config?.api_watch_interval_minutes ?? status?.interval_minutes ?? 60;

  const filteredProtoLines = protoPayload?.proto_text
    ? protoFilter.trim()
      ? protoPayload.proto_text
          .split("\n")
          .filter((l) => l.toLowerCase().includes(protoFilter.trim().toLowerCase()))
          .join("\n")
      : protoPayload.proto_text
    : "";

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-panel api-updates-modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <Activity size={15} color="#5eead4" />
              <span style={{ fontSize: 13, fontWeight: 700, letterSpacing: "0.2em", color: "var(--teal-bright)" }}>
                CIG / STAR CITIZEN API MONITOR
              </span>
              {unreadCount > 0 && (
                <span className={`api-sev-pill ${breakingCount > 0 ? "breaking" : "minor"}`}>
                  {unreadCount} NEW{breakingCount > 0 ? ` · ${breakingCount} BREAKING` : ""}
                </span>
              )}
            </div>
            <div style={{ fontSize: 10.5, color: "var(--text-muted)", marginTop: 3 }}>
              Passive disk-only <code>StarCitizen.exe</code> Protobuf Extractor, <code>Game.log</code> Build &amp; Live Upstream Schemas
            </div>
          </div>
          <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
            <button className="btn active" onClick={() => void runCheckNow()} disabled={checking}>
              <RefreshCw size={12} className={checking ? "spin-icon" : ""} />
              {checking ? "Scanning..." : "Check Now"}
            </button>
            <button
              className="btn"
              onClick={() => void acknowledgeChanges()}
              disabled={ackBusy || unreadCount === 0}
              title="Mark all API change alerts as read"
            >
              <Check size={12} /> Mark All Read
            </button>
            <button className="btn icon-only" onClick={onClose} title="Close API Monitor" aria-label="Close API Monitor">
              <X size={15} />
            </button>
          </div>
        </div>

        <div className="api-modal-body">
          {/* Watched Sources 2x2 Grid */}
          <div className="api-source-grid">
            {(status?.sources || []).map((src) => {
              const ok = src.status === "OK";
              const warn = src.status === "NOT_FOUND" || src.status === "OFFLINE";
              return (
                <div key={src.source} className="api-source-card">
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6 }}>
                    <span style={{ fontSize: 11, fontWeight: 600, color: "#e6f7f6" }}>{src.label}</span>
                    <span
                      style={{
                        fontSize: 9.5,
                        fontWeight: 700,
                        padding: "2px 7px",
                        borderRadius: 999,
                        border: `1px solid ${
                          ok ? "rgba(16, 185, 129, 0.45)" : warn ? "rgba(245, 158, 11, 0.45)" : "rgba(239, 68, 68, 0.45)"
                        }`,
                        color: ok ? "#6ee7b7" : warn ? "#fde68a" : "#fca5a5",
                        background: ok
                          ? "rgba(16, 185, 129, 0.12)"
                          : warn
                            ? "rgba(245, 158, 11, 0.12)"
                            : "rgba(239, 68, 68, 0.12)",
                      }}
                    >
                      {src.status}
                    </span>
                  </div>
                  <div style={{ fontSize: 11.5, color: "#5eead4", fontFamily: "Consolas, monospace", marginTop: 4 }}>
                    {src.version_label || "No baseline captured yet"}
                  </div>
                  <div style={{ fontSize: 10, color: "var(--text-muted)", marginTop: 3, lineHeight: 1.35 }}>
                    {src.detail || (src.eac_safe ? "100% EAC-safe passive monitor" : "")}
                  </div>
                </div>
              );
            })}
          </div>

          {/* Cadence + App Release Binary Strip */}
          <div className="api-cadence-bar">
            <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
              <ShieldCheck size={13} color="#34d399" />
              <span style={{ fontSize: 10.5, color: "#cbd5e1" }}>
                Auto-Watch Interval:
              </span>
              <select
                className="select-input"
                style={{ width: "auto", padding: "3px 8px", fontSize: 10.5 }}
                value={watchIntervalValue}
                onChange={(e) => {
                  const mins = Number(e.target.value);
                  if (mins <= 0) {
                    void onSaveConfig({ api_watch_enabled: false });
                  } else {
                    void onSaveConfig({ api_watch_enabled: true, api_watch_interval_minutes: mins });
                  }
                }}
              >
                <option value={0}>Off (Manual Only)</option>
                <option value={15}>Every 15 min</option>
                <option value={30}>Every 30 min</option>
                <option value={60}>Every 60 min</option>
                <option value={360}>Every 6 hours</option>
              </select>
              <span style={{ fontSize: 10, color: "var(--text-muted)" }}>
                Data catalogs &amp; Auto-RAG sync automatically; breaking gRPC schema shifts alert for an AETHER binary update.
              </span>
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
              <button className="btn" onClick={() => void checkAppUpdate()} disabled={updaterBusy}>
                {updaterBusy ? "Checking..." : "Check AETHER Release"}
              </button>
              {updaterInfo?.update_available && (
                <button className="btn amber" onClick={() => void stageAppUpdate()} disabled={updaterBusy}>
                  Stage SHA-256 Update
                </button>
              )}
            </div>
          </div>

          {updaterInfo?.detail && (
            <div style={{ fontSize: 10.5, color: updaterInfo.update_available ? "#fde68a" : "#94a3b8" }}>
              App Release Check: {updaterInfo.detail}
            </div>
          )}

          {/* Sub-Tabs */}
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                className={`btn ${subTab === "changes" ? "active" : ""}`}
                onClick={() => setSubTab("changes")}
              >
                API Changes ({events.length})
              </button>
              <button
                className={`btn ${subTab === "proto" ? "active" : ""}`}
                onClick={() => setSubTab("proto")}
              >
                <FileCode2 size={12} /> Extracted CIG .proto ({protoPayload?.game_protos?.length ?? 0})
              </button>
            </div>

            {subTab === "changes" && (
              <div style={{ display: "flex", gap: 4 }}>
                {(["all", "unread", "breaking"] as const).map((m) => (
                  <button
                    key={m}
                    className={`btn ${filterMode === m ? "active" : ""}`}
                    onClick={() => setFilterMode(m)}
                  >
                    {m === "all" ? "All" : m === "unread" ? `Unread (${unreadCount})` : `Breaking (${breakingCount})`}
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Sub-Tab Content */}
          {subTab === "changes" && (
            <div className="api-diff-list">
              {visibleEvents.length === 0 ? (
                <div className="api-empty-state">
                  <CheckCircle2 size={18} color="#2dd4bf" />
                  <span>
                    {filterMode === "all"
                      ? "No CIG / Star Citizen API diffs recorded yet. Click Check Now to scan StarCitizen.exe and upstream APIs."
                      : `No ${filterMode} API changes pending.`}
                  </span>
                </div>
              ) : (
                visibleEvents.map((ev) => {
                  const sevClass =
                    ev.severity === "BREAKING" ? "breaking" : ev.severity === "MINOR" ? "minor" : "info";
                  return (
                    <div
                      key={ev.id}
                      className={`api-diff-card ${sevClass} ${ev.acknowledged ? "acked" : ""}`}
                    >
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                          <span className={`api-sev-pill ${sevClass}`}>
                            {ev.severity === "BREAKING" && <AlertTriangle size={10} />}
                            {ev.severity}
                          </span>
                          <span className="api-kind-pill">{ev.change_kind}</span>
                          <span style={{ fontSize: 10, color: "var(--text-muted)" }}>
                            {SOURCE_LABELS[ev.source] || ev.source}
                          </span>
                          <code style={{ fontSize: 11, color: "#5eead4" }}>{ev.target_path}</code>
                        </div>
                        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                          <span style={{ fontSize: 9.5, color: "var(--text-muted)" }}>
                            {formatTime(ev.detected_at)}
                          </span>
                          {!ev.acknowledged && (
                            <button
                              className="btn"
                              style={{ padding: "2px 7px", fontSize: 9.5 }}
                              onClick={() => void acknowledgeChanges(ev.id)}
                              disabled={ackBusy}
                            >
                              Ack
                            </button>
                          )}
                        </div>
                      </div>
                      <div style={{ fontSize: 11.5, color: "#e6f7f6", marginTop: 5, lineHeight: 1.4 }}>
                        {ev.summary}
                      </div>
                      {(ev.old_value || ev.new_value) && (
                        <div className="api-diff-values">
                          {ev.old_value && <span className="api-val-old">- {ev.old_value}</span>}
                          {ev.new_value && <span className="api-val-new">+ {ev.new_value}</span>}
                        </div>
                      )}
                    </div>
                  );
                })
              )}
            </div>
          )}

          {subTab === "proto" && (
            <div style={{ display: "flex", flexDirection: "column", gap: 8, minHeight: 0, flex: 1 }}>
              <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                <input
                  className="text-input"
                  placeholder="Filter extracted CIG proto (e.g. TelemetryStream, VehicleState, Trigger)..."
                  value={protoFilter}
                  onChange={(e) => setProtoFilter(e.target.value)}
                />
                <button
                  className="btn active"
                  onClick={() => {
                    if (protoPayload?.proto_text) {
                      navigator.clipboard?.writeText(protoPayload.proto_text);
                      setCopiedProto(true);
                      window.setTimeout(() => setCopiedProto(false), 2000);
                    }
                  }}
                >
                  <Copy size={12} /> {copiedProto ? "Copied" : "Copy .proto"}
                </button>
              </div>
              <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                Extracted from local <code>StarCitizen.exe</code> ({protoPayload?.total_sc_proto_count ?? 0} total <code>sc/*.proto</code> paths indexed; {protoPayload?.game_protos?.length ?? 0} live game telemetry descriptors decoded)
              </div>
              <pre className="api-proto-pre">
                {filteredProtoLines || "No embedded sc/game/telemetry protobuf descriptors extracted yet — run Check Now."}
              </pre>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
