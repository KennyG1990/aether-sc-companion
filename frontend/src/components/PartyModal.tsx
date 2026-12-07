import React, { useEffect, useState } from "react";
import {
  Check,
  ChevronDown,
  ChevronUp,
  Compass,
  Copy,
  Crosshair,
  Navigation,
  RefreshCw,
  Rocket,
  Shield,
  Trash2,
  UserPlus,
  Users,
  X,
} from "lucide-react";
import type {
  AetherConfigData,
  AllyShipState,
  PartyStatusData,
  PendingPartyInvite,
} from "../types";

interface PartyModalProps {
  visible: boolean;
  status: PartyStatusData | null;
  config: AetherConfigData | null;
  localShard?: string;
  fleet: AllyShipState[];
  onClose: () => void;
  onRefresh: () => Promise<void>;
  onSaveConfig: (patch: Record<string, any>) => Promise<void>;
  onLocateAlly: (ally: AllyShipState) => void;
  onInspectAllyShip?: (ally: AllyShipState) => void;
  onPlotRouteToAlly: (ally: AllyShipState) => void;
  onRespondInvite: (inviteId: string, accept: boolean) => Promise<void>;
}

export const PartyModal: React.FC<PartyModalProps> = ({
  visible,
  status,
  config,
  localShard = "",
  fleet,
  onClose,
  onRefresh,
  onSaveConfig,
  onLocateAlly,
  onInspectAllyShip,
  onPlotRouteToAlly,
  onRespondInvite,
}) => {
  const [joinInput, setJoinInput] = useState("");
  const [friendCodeInput, setFriendCodeInput] = useState("");
  const [friendNickInput, setFriendNickInput] = useState("");
  const [peerSearch, setPeerSearch] = useState("");
  const [callsignDraft, setCallsignDraft] = useState(config?.pilot_callsign || "CMDR-01");
  const [roleDraft, setRoleDraft] = useState(config?.pilot_role || "PILOT");
  const [rallyPlanetDraft, setRallyPlanetDraft] = useState("");
  const [rallyZoneDraft, setRallyZoneDraft] = useState("");
  const [rallyNoteDraft, setRallyNoteDraft] = useState("");
  const [customRelayDraft, setCustomRelayDraft] = useState(status?.custom_relay_url || "");
  const [relayModeDraft, setRelayModeDraft] = useState(
    status?.party_relay_mode || config?.party_relay_mode || "internet_free"
  );
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  useEffect(() => {
    if (visible) {
      setCallsignDraft(config?.pilot_callsign || status?.pilot_callsign || "CMDR-01");
      setRoleDraft(config?.pilot_role || status?.pilot_role || "PILOT");
      setCustomRelayDraft(status?.custom_relay_url || config?.custom_relay_url || "");
      setRelayModeDraft(status?.party_relay_mode || config?.party_relay_mode || "internet_free");
      void onRefresh();
    }
  }, [visible]);

  useEffect(() => {
    if (!visible) return;
    const id = window.setInterval(() => {
      void onRefresh();
    }, 3000);
    return () => window.clearInterval(id);
  }, [visible]);

  if (!visible) return null;

  const lobby = status?.lobby;
  const p2p = status?.p2p;
  const partyActive = Boolean(lobby?.active || p2p?.active);
  const myFriendCode = status?.my_friend_code || config?.friend_code || "GENERATING...";
  const partyCode = lobby?.invite_code || p2p?.p2p_invite_token || p2p?.invite_code || "";
  const friends = status?.friends || [];
  const pendingInvites: PendingPartyInvite[] = status?.pending_invites || [];
  const localLoc = status?.local_location;

  const partyPeers: AllyShipState[] = partyActive
    ? fleet.length > 0
      ? fleet
      : (lobby?.peers || []).map((p) => ({
          callsign: p.callsign,
          pilot_name: p.pilot_name || p.callsign,
          ship_name: p.ship_name,
          ship_class: p.ship_class || "Co-Pilot",
          squad: p.squad || "Party Wing",
          role: p.role || "PILOT",
          planet: p.planet || "Crusader",
          zone: p.zone || "Stanton",
          orbit_angle_rad: 0.4,
          orbit_radius: 1.9,
          shields_pct: p.shields_pct ?? 100,
          shield_front_pct: p.shield_front_pct ?? p.shields_pct ?? 100,
          shield_back_pct: p.shield_back_pct ?? p.shields_pct ?? 100,
          shield_left_pct: p.shield_left_pct ?? p.shields_pct ?? 100,
          shield_right_pct: p.shield_right_pct ?? p.shields_pct ?? 100,
          hull_pct: p.hull_pct ?? 100,
          fuel_pct: p.fuel_pct ?? 100,
          quantum_fuel_pct: p.quantum_fuel_pct ?? 100,
          ammo_pct: p.ammo_pct ?? 100,
          health_pct: p.health_pct ?? 100,
          oxygen_pct: p.oxygen_pct ?? 100,
          missiles_remaining: p.missiles_remaining ?? 0,
          missiles_max: p.missiles_max ?? 0,
          weapons_summary: p.weapons_summary || "",
          missiles_summary: p.missiles_summary || "",
          shields_summary: p.shields_summary || "",
          power_summary: p.power_summary || "",
          telemetry_authority: p.telemetry_authority || "encrypted_lobby",
          status: p.status || "PATROL",
          under_fire: Boolean(p.under_fire || p.status === "DISTRESS" || p.status === "UNDER FIRE"),
          incoming_missile: Boolean(p.incoming_missile),
          incapacitated: Boolean(p.incapacitated),
          last_seen: p.last_seen ?? Date.now() / 1000,
          relay_source: "mqtt_ws",
          shard_id: p.shard_id || "",
        }))
    : [];

  const filteredPeers = peerSearch.trim()
    ? partyPeers.filter((a) =>
        `${a.callsign} ${a.pilot_name} ${a.ship_name} ${a.planet} ${a.zone} ${a.squad}`
          .toLowerCase()
          .includes(peerSearch.trim().toLowerCase())
      )
    : partyPeers;

  const copyText = (key: string, text: string, label: string) => {
    if (!text) return;
    navigator.clipboard?.writeText(text);
    setCopiedKey(key);
    setNotice(`${label} copied to clipboard.`);
    window.setTimeout(() => setCopiedKey(null), 1800);
  };

  const handleCreateParty = async () => {
    setBusy(true);
    setNotice(null);
    try {
      const res = await fetch("/api/party/create", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          relay_mode: relayModeDraft,
          relay_url: relayModeDraft === "custom_ws" ? customRelayDraft : undefined,
        }),
      });
      const d = await res.json();
      if (res.ok && d.ok) {
        setNotice("Party active — share your Party Code or click Invite beside a friend.");
      } else {
        setNotice(d.error || "Could not create party.");
      }
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const handleJoinParty = async () => {
    const code = joinInput.trim();
    if (!code) return;
    setBusy(true);
    setNotice(null);
    try {
      const res = await fetch("/api/party/join", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          invite_code: code,
          relay_url: relayModeDraft === "custom_ws" ? customRelayDraft : undefined,
        }),
      });
      const d = await res.json();
      if (res.ok && d.ok) {
        setJoinInput("");
        setNotice("Joined encrypted party — syncing live game locations.");
      } else {
        setNotice(d.error || d.detail || "Could not join party code.");
      }
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const handleLeaveParty = async () => {
    setBusy(true);
    try {
      await fetch("/api/party/leave", { method: "POST" });
      setNotice("Left party and wiped session keys.");
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const handleSimulateParty = async (preset: "duo" | "trio" | "org_24" | "clear") => {
    setBusy(true);
    setNotice(null);
    try {
      const res = await fetch("/api/party/simulate", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ preset }),
      });
      const d = await res.json();
      if (res.ok && d.ok) {
        if (preset === "clear") {
          setNotice("Stopped loopback party simulation.");
        } else {
          const cnt = d.lobby?.peer_count || (preset === "org_24" ? 24 : 2);
          setNotice(
            `Simulated ${cnt}-pilot encrypted party active — ask Aether about your buddy's health, guns, missiles, or say "Show me my buddy's ship".`
          );
        }
      } else {
        setNotice(d.error || "Could not toggle simulated party.");
      }
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const handleAddFriend = async () => {
    if (!friendCodeInput.trim()) return;
    setBusy(true);
    setNotice(null);
    try {
      const res = await fetch("/api/party/friends", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          friend_code: friendCodeInput.trim(),
          nickname: friendNickInput.trim() || "Wingman",
        }),
      });
      const d = await res.json();
      if (res.ok && d.ok) {
        setFriendCodeInput("");
        setFriendNickInput("");
        setNotice(`Saved friend ${d.friend?.nickname || ""} (${d.friend?.friend_code || ""}).`);
      } else {
        setNotice(d.error || "Invalid friend code.");
      }
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const handleInviteFriend = async (fc: string, nick: string) => {
    setBusy(true);
    setNotice(null);
    try {
      const res = await fetch("/api/party/invite", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ friend_code: fc }),
      });
      const d = await res.json();
      if (res.ok && d.ok) {
        setNotice(`Encrypted in-app party invite sent to ${nick}!`);
      } else {
        setNotice(d.error || "Could not deliver invite.");
      }
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveFriend = async (fc: string) => {
    await fetch("/api/party/friends/remove", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ friend_code: fc }),
    });
    await onRefresh();
  };

  const handleRotateFriendCode = async () => {
    setBusy(true);
    try {
      await fetch("/api/party/friend-code/regenerate", { method: "POST" });
      setNotice("Rotated your personal Friend Code.");
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-panel"
        style={{ maxWidth: 680 }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <Users size={16} color="#5eead4" />
              <span style={{ fontWeight: 700, letterSpacing: "0.1em", fontSize: 13.5, color: "#ecfeff" }}>
                WINGMAN PARTY &amp; LIVE MAP SYNC
              </span>
            </div>
            <div style={{ fontSize: 10.5, color: "var(--teal-dim)", marginTop: 3 }}>
              <Shield size={10} style={{ display: "inline", marginRight: 5 }} />
              END-TO-END ENCRYPTED (AES-256-GCM) · $0 FREE · ZERO ACCOUNTS REQUIRED
            </div>
          </div>
          <button className="btn icon-only" onClick={onClose} title="Close" aria-label="Close Party">
            <X size={15} />
          </button>
        </div>

        <div className="modal-body" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          {/* Pending Invites */}
          {pendingInvites.length > 0 && (
            <div
              className="card"
              style={{
                borderColor: "rgba(94, 234, 212, 0.55)",
                background: "rgba(6, 36, 42, 0.72)",
              }}
            >
              <div className="card-title" style={{ color: "#5eead4" }}>
                INCOMING PARTY INVITES ({pendingInvites.length})
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                {pendingInvites.map((inv) => (
                  <div
                    key={inv.invite_id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      gap: 8,
                      flexWrap: "wrap",
                    }}
                  >
                    <div style={{ fontSize: 12, color: "#ecfeff" }}>
                      <strong>{inv.sender_callsign}</strong> ({inv.sender_pilot_name}) invited you ·{" "}
                      <code style={{ color: "#5eead4" }}>{inv.party_invite_code}</code>
                    </div>
                    <div style={{ display: "flex", gap: 6 }}>
                      <button
                        className="btn active"
                        disabled={busy}
                        onClick={() => void onRespondInvite(inv.invite_id, true)}
                      >
                        <Check size={12} /> Accept &amp; Join
                      </button>
                      <button
                        className="btn"
                        disabled={busy}
                        onClick={() => void onRespondInvite(inv.invite_id, false)}
                      >
                        Decline
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Your Pilot & Friend Code */}
          <div className="card">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
              <div className="card-title" style={{ marginBottom: 0 }}>
                Your In-App Friend Code &amp; Live Broadcast Identity
              </div>
              <span
                style={{
                  fontSize: 10,
                  fontWeight: 700,
                  color: status?.inbox_connected ? "#6ee7b7" : "#fbbf24",
                }}
              >
                {status?.inbox_connected ? "● INBOX ONLINE" : "○ CONNECTING INBOX"}
              </span>
            </div>

            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                gap: 8,
                padding: "8px 10px",
                borderRadius: 8,
                background: "rgba(4, 24, 28, 0.72)",
                border: "1px solid rgba(94, 234, 212, 0.28)",
                marginBottom: 8,
              }}
            >
              <code style={{ fontSize: 13.5, fontWeight: 700, color: "#5eead4", letterSpacing: "0.06em" }}>
                {myFriendCode}
              </code>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  className="btn active"
                  onClick={() => copyText("friend", myFriendCode, "Friend Code")}
                >
                  {copiedKey === "friend" ? <Check size={12} /> : <Copy size={12} />} Copy Code
                </button>
                <button
                  className="btn"
                  disabled={busy}
                  onClick={() => void handleRotateFriendCode()}
                  title="Generate a new Friend Code"
                >
                  <RefreshCw size={12} />
                </button>
              </div>
            </div>

            <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
              <input
                className="text-input"
                style={{ maxWidth: 165 }}
                value={callsignDraft}
                onChange={(e) => setCallsignDraft(e.target.value)}
                placeholder="Pilot Callsign"
              />
              <select
                className="select-input"
                aria-label="Squad Role"
                style={{ maxWidth: 135 }}
                value={roleDraft}
                onChange={async (e) => {
                  const nextRole = e.target.value;
                  setRoleDraft(nextRole);
                  await onSaveConfig({ pilot_role: nextRole });
                  setNotice(`Role updated to ${nextRole}.`);
                  await onRefresh();
                }}
              >
                <option value="PILOT">Role: PILOT</option>
                <option value="FLIGHT LEAD">Role: FLIGHT LEAD</option>
                <option value="CAP ESCORT">Role: CAP ESCORT</option>
                <option value="MINER">Role: MINER</option>
                <option value="SALVAGE">Role: SALVAGE</option>
                <option value="MEDEVAC">Role: MEDEVAC</option>
                <option value="HAULER">Role: HAULER</option>
              </select>
              <button
                className="btn"
                onClick={async () => {
                  await onSaveConfig({ pilot_callsign: callsignDraft.trim() || "CMDR-01", pilot_role: roleDraft });
                  setNotice("Updated callsign & role.");
                  await onRefresh();
                }}
              >
                Save Identity
              </button>
              <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                Broadcasting:{" "}
                <strong style={{ color: "#ecfeff" }}>
                  {localLoc?.zone || localLoc?.planet || "Crusader"}
                </strong>
                {localLoc?.ship_name ? ` · ${localLoc.ship_name}` : ""}
              </span>
            </div>

            {/* Squad Leader Rally Waypoint Pin */}
            <div
              style={{
                marginTop: 10,
                paddingTop: 8,
                borderTop: "1px solid rgba(94, 234, 212, 0.14)",
              }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 6 }}>
                <span style={{ fontSize: 10.5, fontWeight: 700, color: "#67e8f9", letterSpacing: "0.08em" }}>
                  ◈ SQUAD RALLY WAYPOINT
                </span>
                {status?.rally_pin && (
                  <span style={{ fontSize: 10, color: "#fbbf24" }}>
                    ACTIVE: {status.rally_pin.zone} ({status.rally_pin.planet})
                  </span>
                )}
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1.2fr 1.2fr auto auto", gap: 6, alignItems: "center" }}>
                <input
                  className="text-input"
                  value={rallyPlanetDraft}
                  onChange={(e) => setRallyPlanetDraft(e.target.value)}
                  placeholder="Planet (e.g. Crusader)"
                />
                <input
                  className="text-input"
                  value={rallyZoneDraft}
                  onChange={(e) => setRallyZoneDraft(e.target.value)}
                  placeholder="Rally zone (e.g. Grim HEX)"
                />
                <input
                  className="text-input"
                  value={rallyNoteDraft}
                  onChange={(e) => setRallyNoteDraft(e.target.value)}
                  placeholder="Order / note..."
                />
                <button
                  className="btn active"
                  disabled={busy}
                  onClick={async () => {
                    const pl = rallyPlanetDraft.trim() || localLoc?.planet || "Crusader";
                    const zn = rallyZoneDraft.trim() || localLoc?.zone || pl;
                    await fetch("/api/party/rally", {
                      method: "POST",
                      headers: { "Content-Type": "application/json" },
                      body: JSON.stringify({ action: "set", planet: pl, zone: zn, note: rallyNoteDraft.trim() }),
                    });
                    setNotice(`Broadcasted ◈ RALLY waypoint: ${zn} (${pl}).`);
                    await onRefresh();
                  }}
                >
                  Broadcast Rally
                </button>
                {status?.rally_pin && (
                  <button
                    className="btn"
                    onClick={async () => {
                      await fetch("/api/party/rally", {
                        method: "POST",
                        headers: { "Content-Type": "application/json" },
                        body: JSON.stringify({ action: "clear" }),
                      });
                      setNotice("Cleared Squad Rally waypoint.");
                      await onRefresh();
                    }}
                  >
                    Clear
                  </button>
                )}
              </div>
            </div>
          </div>

          {/* Active Party / Join Party */}
          <div className="card">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
              <div className="card-title" style={{ marginBottom: 0 }}>
                Encrypted Wingman Party
              </div>
              <span
                style={{
                  fontSize: 10,
                  fontWeight: 700,
                  color: partyActive
                    ? lobby?.connected || p2p?.active
                      ? "#6ee7b7"
                      : "#fbbf24"
                    : "#94a3b8",
                }}
              >
                {partyActive
                  ? lobby?.connected || p2p?.active
                    ? `CONNECTED (${partyPeers.length} ALLY)`
                    : "CONNECTING..."
                  : "SOLO / IDLE"}
              </span>
            </div>

            {partyActive ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                {partyCode && (
                  <div
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      gap: 8,
                      padding: "7px 10px",
                      borderRadius: 8,
                      background: "rgba(4, 24, 28, 0.68)",
                      border: "1px solid rgba(94, 234, 212, 0.25)",
                    }}
                  >
                    <div>
                      <div style={{ fontSize: 9.5, color: "var(--teal-dim)", letterSpacing: "0.1em" }}>
                        SHAREABLE PARTY CODE
                      </div>
                      <code style={{ fontSize: 12.5, color: "#5eead4", wordBreak: "break-all" }}>
                        {partyCode}
                      </code>
                    </div>
                    <button
                      className="btn active"
                      onClick={() => copyText("party", partyCode, "Party Code")}
                    >
                      {copiedKey === "party" ? <Check size={12} /> : <Copy size={12} />} Copy
                    </button>
                  </div>
                )}

                <div style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                  Sent: {lobby?.packets_sent ?? p2p?.packets_sent ?? 0} · Recv:{" "}
                  {lobby?.packets_received ?? p2p?.packets_received ?? 0}
                  {lobby?.active_broker ? ` · Relay: ${lobby.active_broker}` : ""}
                </div>

                {partyPeers.length === 0 ? (
                  <div style={{ fontSize: 11.5, color: "var(--text-muted)", padding: "6px 0" }}>
                    Waiting for friends to join or accept your invite...
                  </div>
                ) : (
                  <>
                    {partyPeers.length > 4 && (
                      <input
                        className="text-input"
                        value={peerSearch}
                        onChange={(e) => setPeerSearch(e.target.value)}
                        placeholder={`Filter ${partyPeers.length} wingmen by callsign, ship, planet...`}
                      />
                    )}
                    <div
                      style={{
                        display: "flex",
                        flexDirection: "column",
                        gap: 6,
                        maxHeight: partyPeers.length > 4 ? 260 : undefined,
                        overflowY: partyPeers.length > 4 ? "auto" : undefined,
                      }}
                    >
                      {filteredPeers.map((ally) => {
                        const sameShard = Boolean(ally.shard_id && localShard && ally.shard_id === localShard);
                        const diffShard = Boolean(ally.shard_id && localShard && ally.shard_id !== localShard);
                        return (
                          <div
                            key={ally.callsign}
                            style={{
                              display: "flex",
                              justifyContent: "space-between",
                              alignItems: "center",
                              gap: 8,
                              padding: "8px 10px",
                              borderRadius: 8,
                              background: ally.under_fire ? "rgba(42, 12, 16, 0.56)" : "rgba(4, 24, 28, 0.56)",
                              border: `1px solid ${ally.under_fire ? "rgba(248, 113, 113, 0.42)" : "rgba(94, 234, 212, 0.22)"}`,
                              flexWrap: "wrap",
                            }}
                          >
                            <div style={{ flex: 1, minWidth: 210 }}>
                              <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                                <strong style={{ color: ally.under_fire ? "#fca5a5" : "#5eead4", fontSize: 12.5 }}>
                                  {ally.callsign}
                                </strong>
                                <span style={{ fontSize: 11, color: "#ecfeff" }}>
                                  {ally.ship_name}
                                </span>
                                {ally.pilot_name && ally.pilot_name !== ally.callsign && (
                                  <span style={{ fontSize: 10, color: "var(--text-muted)" }}>({ally.pilot_name})</span>
                                )}
                                {sameShard && (
                                  <span style={{ fontSize: 9, fontWeight: 700, color: "#6ee7b7" }}>● SAME SHARD</span>
                                )}
                                {diffShard && (
                                  <span style={{ fontSize: 9, fontWeight: 700, color: "#fbbf24" }}>▲ DIFFERENT SHARD</span>
                                )}
                              </div>
                              <div style={{ fontSize: 10.5, color: "var(--text-muted)", marginTop: 2 }}>
                                <strong style={{ color: "#ecfeff" }}>{ally.zone || ally.planet}</strong> ({ally.planet}) ·{" "}
                                SHD {Number(ally.shields_pct ?? 100).toFixed(0)}% · HULL{" "}
                                {Number(ally.hull_pct ?? 100).toFixed(0)}% · HP{" "}
                                {Number(ally.health_pct ?? 100).toFixed(0)}%
                              </div>
                              {(ally.weapons_summary || ally.missiles_summary || (ally.missiles_max ?? 0) > 0) && (
                                <div style={{ fontSize: 10, color: "#99f6e4", marginTop: 2 }}>
                                  {ally.weapons_summary ? `Guns: ${ally.weapons_summary}` : ""}
                                  {ally.weapons_summary && (ally.missiles_summary || (ally.missiles_max ?? 0) > 0) ? " · " : ""}
                                  {(ally.missiles_max ?? 0) > 0
                                    ? `Missiles: ${ally.missiles_remaining ?? 0}/${ally.missiles_max}`
                                    : ally.missiles_summary
                                      ? `Load: ${ally.missiles_summary}`
                                      : ""}
                                </div>
                              )}
                            </div>
                            <div style={{ display: "flex", gap: 5, flexWrap: "wrap" }}>
                              {onInspectAllyShip && (
                                <button
                                  className="btn active"
                                  onClick={() => {
                                    onInspectAllyShip(ally);
                                    onClose();
                                  }}
                                  title="Open secondary 3D Buddy Ship Tactical View"
                                >
                                  <Rocket size={12} /> Inspect Ship
                                </button>
                              )}
                              <button
                                className="btn"
                                onClick={() => {
                                  onLocateAlly(ally);
                                  onClose();
                                }}
                                title="Open 3D StarMap focused on this friend"
                              >
                                <Compass size={12} /> Locate
                              </button>
                              <button
                                className="btn"
                                onClick={() => {
                                  onPlotRouteToAlly(ally);
                                  onClose();
                                }}
                                title="Set quantum route to friend's location"
                              >
                                <Navigation size={12} /> Route
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  </>
                )}

                <button className="btn danger" disabled={busy} onClick={() => void handleLeaveParty()}>
                  {lobby?.simulated ? "Stop Simulation & Leave" : "Leave Party & Wipe Session Key"}
                </button>
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                <button
                  className="btn active"
                  style={{ justifyContent: "center" }}
                  disabled={busy}
                  onClick={() => void handleCreateParty()}
                >
                  <Users size={13} /> CREATE PARTY (GENERATE CODE)
                </button>
                <div style={{ display: "flex", gap: 6 }}>
                  <input
                    className="text-input"
                    value={joinInput}
                    onChange={(e) => setJoinInput(e.target.value)}
                    placeholder="Paste friend's AETHER-XXXX-XXXX-XXXX (or P2P token)..."
                  />
                  <button className="btn" disabled={busy} onClick={() => void handleJoinParty()}>
                    JOIN PARTY
                  </button>
                </div>
              </div>
            )}
          </div>

          {/* Loopback Party Simulation Controls */}
          <div className="card">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, marginBottom: 6 }}>
              <div className="card-title" style={{ marginBottom: 0 }}>
                Simulate Party Connection (Live Encrypted Loopback)
              </div>
              {lobby?.simulated && (
                <span style={{ fontSize: 9.5, fontWeight: 700, color: "#5eead4" }}>SIMULATION ACTIVE</span>
              )}
            </div>
            <div style={{ fontSize: 10.5, color: "var(--text-muted)", marginBottom: 8, lineHeight: 1.4 }}>
              Generates real AES-256-GCM party packets so you can test buddy queries (location, health, guns, missiles),
              &ldquo;Show me my buddy&apos;s ship&rdquo;, and 20–30 pilot fleet scaling immediately.
            </div>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              <button
                className="btn active"
                disabled={busy}
                onClick={() => void handleSimulateParty("duo")}
              >
                <Crosshair size={12} /> Simulate 2-Buddy Squad
              </button>
              <button
                className="btn"
                disabled={busy}
                onClick={() => void handleSimulateParty("org_24")}
              >
                <Users size={12} /> Simulate 24-Pilot Org Wing
              </button>
              {lobby?.simulated && (
                <button
                  className="btn danger"
                  disabled={busy}
                  onClick={() => void handleSimulateParty("clear")}
                >
                  Stop Simulation
                </button>
              )}
            </div>
          </div>

          {/* Friends List & One-Click In-App Invites */}
          <div className="card">
            <div className="card-title">Friends List — Send One-Click In-App Invites</div>
            <div style={{ display: "flex", gap: 6, marginBottom: 8, flexWrap: "wrap" }}>
              <input
                className="text-input"
                style={{ flex: 2, minWidth: 180 }}
                value={friendCodeInput}
                onChange={(e) => setFriendCodeInput(e.target.value)}
                placeholder="FRIEND-XXXX-XXXX-XXXX"
              />
              <input
                className="text-input"
                style={{ flex: 1, minWidth: 110 }}
                value={friendNickInput}
                onChange={(e) => setFriendNickInput(e.target.value)}
                placeholder="Nickname"
              />
              <button className="btn" disabled={busy} onClick={() => void handleAddFriend()}>
                <UserPlus size={12} /> Add Friend
              </button>
            </div>

            {friends.length === 0 ? (
              <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                Add your friend&apos;s <code>FRIEND-...</code> code above to send live one-click party invites straight into their app.
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {friends.map((f) => (
                  <div
                    key={f.friend_code}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      gap: 8,
                      padding: "6px 9px",
                      borderRadius: 7,
                      background: "rgba(4, 20, 24, 0.55)",
                      border: "1px solid rgba(94, 234, 212, 0.16)",
                      flexWrap: "wrap",
                    }}
                  >
                    <div>
                      <strong style={{ color: "#ecfeff", fontSize: 12 }}>{f.nickname}</strong>{" "}
                      <code style={{ fontSize: 10.5, color: "#5eead4" }}>{f.friend_code}</code>
                      {(f.last_zone || f.last_ship) && (
                        <div style={{ fontSize: 10, color: "var(--text-muted)" }}>
                          Last seen: {f.last_ship || "Ship"} · {f.last_zone || "Space"}
                        </div>
                      )}
                    </div>
                    <div style={{ display: "flex", gap: 6 }}>
                      <button
                        className="btn active"
                        disabled={busy}
                        onClick={() => void handleInviteFriend(f.friend_code, f.nickname)}
                      >
                        Invite to Party
                      </button>
                      <button
                        className="btn icon-only"
                        onClick={() => void handleRemoveFriend(f.friend_code)}
                        title="Remove friend"
                      >
                        <Trash2 size={11} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Collapsible Advanced Network Mode */}
          <div>
            <button
              className="btn"
              style={{ width: "100%", justifyContent: "space-between" }}
              onClick={() => setShowAdvanced(!showAdvanced)}
            >
              <span>Network Mode: {relayModeDraft === "custom_ws" ? "Custom WebSocket Relay" : relayModeDraft === "p2p_udp" ? "Direct UDP P2P" : "Free Encrypted Internet Mesh (Default)"}</span>
              {showAdvanced ? <ChevronUp size={13} /> : <ChevronDown size={13} />}
            </button>
            {showAdvanced && (
              <div className="card" style={{ marginTop: 8, display: "flex", flexDirection: "column", gap: 8 }}>
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  {[
                    ["internet_free", "Free Internet Mesh ($0)"],
                    ["custom_ws", "Custom WebSocket Relay"],
                    ["p2p_udp", "Direct UDP P2P"],
                  ].map(([val, lbl]) => (
                    <button
                      key={val}
                      className={`btn ${relayModeDraft === val ? "active" : ""}`}
                      onClick={() => {
                        setRelayModeDraft(val);
                        void onSaveConfig({ party_relay_mode: val });
                      }}
                    >
                      {lbl}
                    </button>
                  ))}
                </div>
                {relayModeDraft === "custom_ws" && (
                  <div style={{ display: "flex", gap: 6 }}>
                    <input
                      className="text-input"
                      value={customRelayDraft}
                      onChange={(e) => setCustomRelayDraft(e.target.value)}
                      placeholder="wss://your-relay.example.com or ws://127.0.0.1:8785"
                    />
                    <button
                      className="btn"
                      onClick={async () => {
                        await onSaveConfig({
                          party_relay_mode: "custom_ws",
                          custom_relay_url: customRelayDraft.trim(),
                        });
                        setNotice("Saved custom relay endpoint.");
                      }}
                    >
                      Save URL
                    </button>
                  </div>
                )}
              </div>
            )}
          </div>

          {notice && <div style={{ fontSize: 11.5, color: "#6ee7b7" }}>{notice}</div>}
        </div>
      </div>
    </div>
  );
};
