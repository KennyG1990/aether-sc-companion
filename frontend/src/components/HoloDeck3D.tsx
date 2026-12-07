import React, { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { Crosshair, MapPin, Minus, Navigation, Plus, RotateCcw, Skull, Users, X } from "lucide-react";
import { AllyShipState, DeathMarker, HoloLocationDossier, HoloRouteDescriptor, RadarContact, RallyPinData, ShipTelemetry } from "../types";
import {
  attachWebGLContextGuards,
  createSafeWebGLRenderer,
  disposeWebGLResources,
} from "../utils/webglSafe";

export type StarSystemKey = "Stanton" | "Pyro" | "Nyx";

export interface HologramCommand {
  id: number;
  action:
    | "open"
    | "close"
    | "focus_self"
    | "focus_ally"
    | "inspect_ally_ship"
    | "focus_planet"
    | "focus_location"
    | "switch_system"
    | "focus_corpse"
    | "plot_route"
    | "zoom_in"
    | "zoom_out"
    | "reset_view"
    | "set_view_mode";
  target?: string;
  system?: string;
  steps?: number;
  view_mode?: "fleet" | "ship" | "ally_ship";
  route?: HoloRouteDescriptor;
  location_info?: HoloLocationDossier;
}

interface HoloDeck3DProps {
  ship: ShipTelemetry;
  fleet: AllyShipState[];
  selectedAlly: AllyShipState | null;
  onSelectAlly: (ally: AllyShipState) => void;
  shipName?: string;
  holoCommand?: HologramCommand | null;
  lastDeath?: DeathMarker | null;
  localShard?: string;
  rallyPin?: RallyPinData | null;
  onSetRallyPin?: (planet: string, zone: string, note?: string) => Promise<void> | void;
  onClearRallyPin?: () => Promise<void> | void;
  onOpenParty?: () => void;
  onRequestRouteToAlly?: (ally: AllyShipState) => void;
  onOpenPower?: () => void;
  onInspectAllyInShipyard?: (shipName: string) => void;
}

interface MoonDef {
  name: string;
  orbit: number;
  angle: number;
  speed: number;
  size: number;
  color: number;
  ring?: boolean;
}

interface PlanetDef {
  name: string;
  subtitle?: string;
  orbit: number;
  angle: number;
  size: number;
  primary: number;
  rim: number;
  gasBands?: boolean;
  asteroidBelt?: boolean;
  isJumpGate?: boolean;
  moons: MoonDef[];
}

interface StarSystemDef {
  key: StarSystemKey;
  starName: string;
  spectral: string;
  starPrimary: number;
  starRim: number;
  starSize: number;
  bodies: PlanetDef[];
}

// Multi-System Star Citizen 4.x Celestial & Jump Point Catalog (Stanton + Pyro + Nyx)
const STAR_SYSTEMS: Record<StarSystemKey, StarSystemDef> = {
  Stanton: {
    key: "Stanton",
    starName: "STANTON",
    spectral: "G2V MAIN SEQ",
    starPrimary: 0xf59e0b,
    starRim: 0xfef08a,
    starSize: 1.18,
    bodies: [
      {
        name: "Hurston",
        subtitle: "LORVILLE · 4 MOONS",
        orbit: 5.4,
        angle: 0.45,
        size: 0.62,
        primary: 0xb45309,
        rim: 0xfbbf24,
        moons: [
          { name: "Arial", orbit: 1.15, angle: 0.5, speed: 0.32, size: 0.12, color: 0xf59e0b },
          { name: "Aberdeen", orbit: 1.52, angle: 2.1, speed: 0.24, size: 0.14, color: 0xd97706 },
          { name: "Magda", orbit: 1.9, angle: 3.9, speed: 0.19, size: 0.12, color: 0x38bdf8 },
          { name: "Ita", orbit: 2.26, angle: 5.4, speed: 0.15, size: 0.13, color: 0x5eead4 },
        ],
      },
      {
        name: "Crusader",
        subtitle: "ORISON · 3 MOONS",
        orbit: 9.4,
        angle: 2.15,
        size: 0.96,
        primary: 0x0d9488,
        rim: 0x5eead4,
        gasBands: true,
        moons: [
          { name: "Cellin", orbit: 1.55, angle: 0.8, speed: 0.28, size: 0.14, color: 0x99f6e4 },
          { name: "Daymar", orbit: 2.02, angle: 2.7, speed: 0.21, size: 0.16, color: 0xfcd34d },
          { name: "Yela", orbit: 2.55, angle: 4.9, speed: 0.16, size: 0.15, color: 0x67e8f9, ring: true },
        ],
      },
      {
        name: "ArcCorp",
        subtitle: "AREA18 · 2 MOONS",
        orbit: 13.6,
        angle: 4.0,
        size: 0.68,
        primary: 0xbe123c,
        rim: 0xfb7185,
        moons: [
          { name: "Lyria", orbit: 1.25, angle: 1.4, speed: 0.26, size: 0.13, color: 0x7dd3fc },
          { name: "Wala", orbit: 1.72, angle: 4.2, speed: 0.19, size: 0.14, color: 0x5eead4 },
        ],
      },
      {
        name: "MicroTech",
        subtitle: "NEW BABBAGE · 3 MOONS",
        orbit: 18.0,
        angle: 5.42,
        size: 0.76,
        primary: 0x0284c7,
        rim: 0xa5f3fc,
        moons: [
          { name: "Calliope", orbit: 1.32, angle: 0.3, speed: 0.25, size: 0.13, color: 0xbae6fd },
          { name: "Clio", orbit: 1.78, angle: 2.5, speed: 0.19, size: 0.14, color: 0x67e8f9 },
          { name: "Euterpe", orbit: 2.22, angle: 4.7, speed: 0.15, size: 0.12, color: 0xcffafe },
        ],
      },
      {
        name: "Pyro Gateway",
        subtitle: "JUMP POINT -> PYRO",
        orbit: 21.2,
        angle: -0.78,
        size: 0.55,
        primary: 0x9333ea,
        rim: 0xe9d5ff,
        isJumpGate: true,
        moons: [],
      },
    ],
  },
  Pyro: {
    key: "Pyro",
    starName: "PYRO",
    spectral: "M-TYPE FLARE DWARF",
    starPrimary: 0xdc2626,
    starRim: 0xfdba74,
    starSize: 1.34,
    bodies: [
      {
        name: "Pyro I",
        subtitle: "SCORCHED CORE",
        orbit: 4.5,
        angle: 0.45,
        size: 0.48,
        primary: 0x991b1b,
        rim: 0xf97316,
        moons: [],
      },
      {
        name: "Monox",
        subtitle: "CHECKMATE STATION",
        orbit: 7.6,
        angle: 1.55,
        size: 0.58,
        primary: 0xb45309,
        rim: 0xfde68a,
        moons: [],
      },
      {
        name: "Bloom",
        subtitle: "ORBITUARY · PYRO III",
        orbit: 11.0,
        angle: -0.58,
        size: 0.72,
        primary: 0x0f766e,
        rim: 0x6ee7b7,
        moons: [],
      },
      {
        name: "Stanton Gateway",
        subtitle: "JUMP POINT -> STANTON",
        orbit: 13.8,
        angle: 2.48,
        size: 0.55,
        primary: 0x9333ea,
        rim: 0xe9d5ff,
        isJumpGate: true,
        moons: [],
      },
      {
        name: "Pyro V",
        subtitle: "GAS GIANT · 6 MOONS",
        orbit: 16.4,
        angle: 3.92,
        size: 1.04,
        primary: 0x15803d,
        rim: 0xbef264,
        gasBands: true,
        moons: [
          { name: "Pyro IV", orbit: 2.75, angle: 0.2, speed: 0.14, size: 0.2, color: 0xfbbf24 },
          { name: "Ignis", orbit: 1.45, angle: 1.1, speed: 0.31, size: 0.12, color: 0xfb923c },
          { name: "Vatra", orbit: 1.72, angle: 2.2, speed: 0.26, size: 0.13, color: 0x38bdf8 },
          { name: "Adir", orbit: 1.98, angle: 3.4, speed: 0.22, size: 0.12, color: 0xa7f3d0 },
          { name: "Fairo", orbit: 2.22, angle: 4.5, speed: 0.18, size: 0.13, color: 0xfca5a5 },
          { name: "Fuego", orbit: 2.46, angle: 5.5, speed: 0.16, size: 0.12, color: 0xfdba74 },
        ],
      },
      {
        name: "Terminus",
        subtitle: "RUIN STATION · PYRO VI",
        orbit: 20.6,
        angle: -1.24,
        size: 0.66,
        primary: 0x334155,
        rim: 0xf87171,
        moons: [],
      },
      {
        name: "Nyx Gateway",
        subtitle: "JUMP POINT -> NYX",
        orbit: 22.2,
        angle: 2.02,
        size: 0.52,
        primary: 0x7e22ce,
        rim: 0xd8b4fe,
        isJumpGate: true,
        moons: [],
      },
    ],
  },
  Nyx: {
    key: "Nyx",
    starName: "NYX",
    spectral: "F-TYPE WHITE STAR",
    starPrimary: 0x0284c7,
    starRim: 0xe0f2fe,
    starSize: 1.14,
    bodies: [
      {
        name: "Glaciem Ring",
        subtitle: "DENSE MINING BELT",
        orbit: 9.2,
        angle: -0.45,
        size: 0.44,
        primary: 0x0891b2,
        rim: 0x67e8f9,
        asteroidBelt: true,
        moons: [],
      },
      {
        name: "Pyro Gateway",
        subtitle: "JUMP POINT -> PYRO",
        orbit: 12.6,
        angle: 2.38,
        size: 0.52,
        primary: 0x9333ea,
        rim: 0xe9d5ff,
        isJumpGate: true,
        moons: [],
      },
      {
        name: "Delamar",
        subtitle: "LEVSKI FREEPORT",
        orbit: 15.8,
        angle: -1.12,
        size: 0.56,
        primary: 0x475569,
        rim: 0xbae6fd,
        moons: [],
      },
    ],
  },
};

function inferSystemForPlanet(rawName: string): StarSystemKey | null {
  const low = (rawName || "").trim().toLowerCase();
  if (!low) return null;
  if (low === "stanton" || low.includes("lorville") || low.includes("orison") || low.includes("area18") || low.includes("area 18") || low.includes("new babbage") || low.includes("grim hex") || low.includes("grimhex") || low.includes("seraphim") || low.includes("everus") || low.includes("baijini") || low.includes("tressler") || low.includes("hur-l") || low.includes("cru-l") || low.includes("arc-l") || low.includes("mic-l")) return "Stanton";
  if (low === "pyro" || low.includes("checkmate") || low.includes("orbituary") || low.includes("ruin") || low.includes("patch city")) return "Pyro";
  if (low === "nyx" || low.includes("levski") || low.includes("delamar") || low.includes("glaciem")) return "Nyx";
  for (const sysKey of ["Stanton", "Pyro", "Nyx"] as StarSystemKey[]) {
    for (const b of STAR_SYSTEMS[sysKey].bodies) {
      if (b.name.toLowerCase() === low || low.includes(b.name.toLowerCase())) {
        return sysKey;
      }
      if (b.moons.some((m) => m.name.toLowerCase() === low || low.includes(m.name.toLowerCase()))) {
        return sysKey;
      }
    }
  }
  return null;
}

function resolveBodyAnchor(
  planet: string,
  zone: string,
  planetPositions: Record<string, THREE.Vector3>,
  moonPositions: Record<string, THREE.Vector3>
): { pos: THREE.Vector3; isMoon: boolean } {
  const hay = `${zone || ""} ${planet || ""}`.toLowerCase();
  const moonAliases: Array<[string, string]> = [
    ["grim hex", "Yela"],
    ["grimhex", "Yela"],
    ["brio", "Daymar"],
    ["kudre", "Daymar"],
    ["scd-1", "Daymar"],
    ["smo-18", "MicroTech"],
    ["norgaard", "Aberdeen"],
    ["klescher", "Aberdeen"],
    ["bezdek", "Arial"],
  ];
  for (const [alias, moonName] of moonAliases) {
    if (hay.includes(alias) && moonPositions[moonName]) {
      return { pos: moonPositions[moonName], isMoon: true };
    }
  }
  for (const mName of Object.keys(moonPositions)) {
    if (hay.includes(mName.toLowerCase())) {
      return { pos: moonPositions[mName], isMoon: true };
    }
  }
  const planetAliases: Array<[string, string]> = [
    ["everus", "Hurston"],
    ["lorville", "Hurston"],
    ["hur-l", "Hurston"],
    ["seraphim", "Crusader"],
    ["orison", "Crusader"],
    ["cru-l", "Crusader"],
    ["baijini", "ArcCorp"],
    ["area18", "ArcCorp"],
    ["area 18", "ArcCorp"],
    ["arc-l", "ArcCorp"],
    ["tressler", "MicroTech"],
    ["babbage", "MicroTech"],
    ["mic-l", "MicroTech"],
    ["checkmate", "Monox"],
    ["orbituary", "Bloom"],
    ["ruin", "Terminus"],
    ["patch city", "Pyro V"],
    ["levski", "Delamar"],
    ["glaciem", "Glaciem Ring"],
  ];
  for (const [alias, pName] of planetAliases) {
    if (hay.includes(alias) && planetPositions[pName]) {
      return { pos: planetPositions[pName], isMoon: false };
    }
  }
  if (planetPositions[planet]) {
    return { pos: planetPositions[planet], isMoon: false };
  }
  return { pos: Object.values(planetPositions)[1] ?? new THREE.Vector3(0, 0, 0), isMoon: false };
}

const HOLO_PLANET_VERT = /* glsl */ `
varying vec3 vNormalView;
varying vec3 vViewDir;
varying vec3 vLocalPos;

void main() {
  vLocalPos = position;
  vec4 mvPos = modelViewMatrix * vec4(position, 1.0);
  vNormalView = normalize(normalMatrix * normal);
  vViewDir = normalize(-mvPos.xyz);
  gl_Position = projectionMatrix * mvPos;
}
`;

const HOLO_PLANET_FRAG = /* glsl */ `
uniform float uTime;
uniform vec3 uPrimary;
uniform vec3 uRim;
uniform float uBands;
uniform float uOpacity;

varying vec3 vNormalView;
varying vec3 vViewDir;
varying vec3 vLocalPos;

void main() {
  float ndv = abs(dot(normalize(vNormalView), normalize(vViewDir)));
  float fresnel = pow(1.0 - ndv, 2.35);
  float innerGlow = pow(1.0 - ndv, 1.25) * 0.28;

  float latScan = sin(vLocalPos.y * 34.0 - uTime * 1.4) * 0.5 + 0.5;
  float bandWave = uBands > 0.5 ? (sin(vLocalPos.y * 12.0 + sin(vLocalPos.x * 4.0 + uTime * 0.4)) * 0.5 + 0.5) : 0.0;
  float sweep = smoothstep(0.92, 1.0, sin(vLocalPos.y * 2.2 - uTime * 0.95));

  vec3 col = mix(uPrimary, uRim, clamp(fresnel * 1.15 + sweep * 0.45, 0.0, 1.0));
  col += uRim * (sweep * 0.35 + bandWave * 0.14);

  float alpha = (innerGlow + fresnel * 0.88 + latScan * 0.06 + sweep * 0.18 + bandWave * 0.08) * uOpacity;
  gl_FragColor = vec4(col, clamp(alpha, 0.0, 0.95));
}
`;

function createDottedGlobe(radius: number, colorHex: number, latRings: number, dotSize: number, opacity: number): THREE.Points {
  const pts: number[] = [];
  for (let li = 1; li < latRings; li++) {
    const phi = (li / latRings) * Math.PI;
    const r = Math.sin(phi) * radius;
    const y = Math.cos(phi) * radius;
    const count = Math.max(8, Math.round(latRings * 2.5 * Math.sin(phi)));
    for (let di = 0; di < count; di++) {
      const th = (di / count) * Math.PI * 2;
      pts.push(r * Math.cos(th), y, r * Math.sin(th));
    }
  }
  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.Float32BufferAttribute(pts, 3));
  const mat = new THREE.PointsMaterial({
    color: colorHex,
    size: dotSize,
    transparent: true,
    opacity,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });
  return new THREE.Points(geo, mat);
}

function createOrbitLine(radius: number, colorHex: number, opacity: number, segments = 128): THREE.LineLoop {
  const pts: number[] = [];
  for (let i = 0; i < segments; i++) {
    const a = (i / segments) * Math.PI * 2;
    pts.push(Math.cos(a) * radius, 0, Math.sin(a) * radius);
  }
  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.Float32BufferAttribute(pts, 3));
  const mat = new THREE.LineBasicMaterial({
    color: colorHex,
    transparent: true,
    opacity,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });
  return new THREE.LineLoop(geo, mat);
}

const resolveContactIff = (rc: RadarContact): "hostile" | "friendly" | "unknown" => {
  if (rc.hostile || rc.iff?.toLowerCase() === "hostile") return "hostile";
  if (rc.iff?.toLowerCase() === "friendly") return "friendly";
  return "unknown";
};

const F16_IFF_HEX: Record<"self" | "party" | "friendly" | "hostile" | "unknown", number> = {
  self: 0xe2e8f0,
  party: 0x22c55e,
  friendly: 0x38bdf8,
  hostile: 0xef4444,
  unknown: 0xfacc15,
};

interface ProjectedLabel {
  id: string;
  text: string;
  sub?: string;
  kind: "star" | "planet" | "moon" | "self" | "party" | "friendly" | "hostile" | "unknown" | "ally" | "alert" | "gate" | "corpse" | "rally";
  x: number;
  y: number;
  visible: boolean;
}

interface ProjectedBlip {
  id: string;
  iff: "self" | "party" | "friendly" | "hostile" | "unknown" | "rally";
  callsign: string;
  sub: string;
  x: number;
  y: number;
  vx: number;
  vy: number;
  locked: boolean;
  distressed: boolean;
  ally?: AllyShipState;
  contact?: RadarContact;
}

export const HoloDeck3D: React.FC<HoloDeck3DProps> = ({
  ship,
  fleet,
  selectedAlly,
  onSelectAlly,
  shipName,
  holoCommand,
  lastDeath,
  localShard,
  rallyPin,
  onSetRallyPin,
  onClearRallyPin,
  onOpenParty,
  onRequestRouteToAlly,
  onOpenPower,
  onInspectAllyInShipyard,
}) => {
  const [viewMode, setViewMode] = useState<"fleet" | "ship" | "ally_ship">("fleet");
  const [activeSystem, setActiveSystem] = useState<StarSystemKey>(() => inferSystemForPlanet(ship.planet) || "Stanton");
  const [activeRoute, setActiveRoute] = useState<HoloRouteDescriptor | null>(null);
  const [activeLocation, setActiveLocation] = useState<HoloLocationDossier | null>(null);
  const [focusLabel, setFocusLabel] = useState<string>("STANTON SYSTEM OVERVIEW");
  const [zoomBand, setZoomBand] = useState<string>("SYSTEM");
  const [labels, setLabels] = useState<ProjectedLabel[]>([]);
  const [blips, setBlips] = useState<ProjectedBlip[]>([]);
  const [selectedContact, setSelectedContact] = useState<RadarContact | null>(null);
  const [iffDemoBusy, setIffDemoBusy] = useState<boolean>(false);
  const [rosterOpen, setRosterOpen] = useState<boolean>(false);
  const [rosterSearch, setRosterSearch] = useState<string>("");

  const mountRef = useRef<HTMLDivElement | null>(null);
  const hudRef = useRef<HTMLDivElement | null>(null);
  const dataRef = useRef({ ship, fleet, viewMode, selectedAlly, selectedContact, shipName, activeSystem, activeRoute, lastDeath, rallyPin });

  const camCtrlRef = useRef({
    focusMode: "system" as "system" | "self" | "ally" | "contact" | "planet" | "moon" | "corpse",
    focusKey: "Stanton",
    desiredDist: 25.0,
    currentDist: 25.0,
    desiredYaw: 0.32,
    currentYaw: 0.32,
    desiredPitch: 0.56,
    currentPitch: 0.56,
    currentTarget: new THREE.Vector3(0, 0, 0),
    dragging: false,
    lastX: 0,
    lastY: 0,
  });

  useEffect(() => {
    dataRef.current = { ship, fleet, viewMode, selectedAlly, selectedContact, shipName, activeSystem, activeRoute, lastDeath, rallyPin };
  }, [ship, fleet, viewMode, selectedAlly, selectedContact, shipName, activeSystem, activeRoute, lastDeath, rallyPin]);

  useEffect(() => {
    if (!selectedContact) return;
    const match = (ship.radar_contacts || []).find((c) => c.contact_id === selectedContact.contact_id);
    if (!match) {
      setSelectedContact(null);
    } else if (match !== selectedContact) {
      setSelectedContact(match);
    }
  }, [ship.radar_contacts, selectedContact]);

  // Execute voice/LLM & UI Hologram Director commands smoothly across Stanton, Pyro, and Nyx
  useEffect(() => {
    if (!holoCommand) return;
    const ctrl = camCtrlRef.current;
    const steps = Math.max(1, Math.min(4, holoCommand.steps || 1));

    if (holoCommand.action === "set_view_mode") {
      const vm =
        holoCommand.view_mode === "ship"
          ? "ship"
          : holoCommand.view_mode === "ally_ship"
            ? "ally_ship"
            : "fleet";
      setViewMode(vm);
      setRosterOpen(false);
      setFocusLabel(
        vm === "ship"
          ? "OWN SHIP TACTICAL WIREFRAME"
          : vm === "ally_ship"
            ? `WINGMAN HULL · ${(dataRef.current.selectedAlly?.callsign || "BUDDY").toUpperCase()}`
            : `${dataRef.current.activeSystem.toUpperCase()} SYSTEM OVERVIEW`
      );
      return;
    }

    if (holoCommand.action === "inspect_ally_ship") {
      const rawT = (holoCommand.target || "").toLowerCase();
      const all = dataRef.current.fleet;
      const found =
        all.find(
          (a) =>
            rawT &&
            !["buddy", "friend", "wingman", "ship"].includes(rawT) &&
            `${a.callsign} ${a.pilot_name} ${a.ship_name} ${a.squad}`.toLowerCase().includes(rawT)
        ) ||
        all.find((a) => a.under_fire || a.incapacitated || a.status === "DISTRESS") ||
        all[0];
      if (found) {
        setSelectedContact(null);
        onSelectAlly(found);
        setViewMode("ally_ship");
        setRosterOpen(false);
        setFocusLabel(`WINGMAN HULL · ${found.callsign.toUpperCase()} (${found.ship_name.toUpperCase()})`);
      } else {
        setSelectedContact(null);
        setViewMode("ally_ship");
        setRosterOpen(false);
        setFocusLabel("WINGMAN HULL // NO BUDDY SYNCED");
      }
      return;
    }

    if (holoCommand.action === "switch_system") {
      const nextSys = inferSystemForPlanet(holoCommand.target || holoCommand.system || "Stanton") || "Stanton";
      setViewMode("fleet");
      setActiveSystem(nextSys);
      ctrl.focusMode = "system";
      ctrl.focusKey = nextSys;
      ctrl.desiredDist = 25.5;
      ctrl.desiredPitch = 0.56;
      setFocusLabel(`${nextSys.toUpperCase()} SYSTEM OVERVIEW`);
      return;
    }

    if (holoCommand.action === "plot_route" && holoCommand.route) {
      const rt = holoCommand.route;
      const rtSys = (inferSystemForPlanet(rt.system) || "Stanton") as StarSystemKey;
      setViewMode("fleet");
      setActiveSystem(rtSys);
      setActiveRoute(rt);
      ctrl.focusMode = "system";
      ctrl.focusKey = rtSys;
      ctrl.desiredDist = 24.5;
      ctrl.desiredPitch = 0.6;
      setFocusLabel(`QUANTUM VECTOR · ${rt.from_node.toUpperCase()} -> ${rt.to_node.toUpperCase()} (${rt.distance_gm} GM)`);
      return;
    }

    if (holoCommand.action === "focus_corpse") {
      const dm = dataRef.current.lastDeath;
      if (dm) {
        const dSys = inferSystemForPlanet(dm.planet) || "Stanton";
        setViewMode("fleet");
        setActiveSystem(dSys);
        ctrl.focusMode = "corpse";
        ctrl.focusKey = dm.planet;
        ctrl.desiredDist = 5.4;
        ctrl.desiredPitch = 0.58;
        setFocusLabel(`CORPSE BEACON · ${dm.zone.toUpperCase()}`);
      }
      return;
    }

    if (holoCommand.action === "zoom_in") {
      setViewMode("fleet");
      ctrl.desiredDist = Math.max(2.3, ctrl.desiredDist * Math.pow(0.58, steps));
      return;
    }

    if (holoCommand.action === "zoom_out") {
      setViewMode("fleet");
      ctrl.desiredDist = Math.min(38.0, ctrl.desiredDist * Math.pow(1.68, steps));
      if (ctrl.desiredDist >= 22.0 && ctrl.focusMode !== "system") {
        ctrl.focusMode = "system";
        ctrl.focusKey = dataRef.current.activeSystem;
        setFocusLabel(`${dataRef.current.activeSystem.toUpperCase()} SYSTEM OVERVIEW`);
      }
      return;
    }

    if (holoCommand.action === "reset_view") {
      setViewMode("fleet");
      ctrl.focusMode = "system";
      ctrl.focusKey = dataRef.current.activeSystem;
      ctrl.desiredDist = 25.0;
      ctrl.desiredPitch = 0.56;
      setFocusLabel(`${dataRef.current.activeSystem.toUpperCase()} SYSTEM OVERVIEW`);
      return;
    }

    if (holoCommand.action === "focus_self") {
      const ownSys = inferSystemForPlanet(dataRef.current.ship.planet) || "Stanton";
      setViewMode("fleet");
      setActiveSystem(ownSys);
      ctrl.focusMode = "self";
      ctrl.focusKey = "SELF";
      ctrl.desiredDist = 4.2;
      ctrl.desiredPitch = 0.62;
      setFocusLabel(`OWN SHIP GRID · ${dataRef.current.ship.zone.toUpperCase()}`);
      return;
    }

    if (holoCommand.action === "focus_ally") {
      setViewMode("fleet");
      const rawT = (holoCommand.target || "").toLowerCase();
      const all = dataRef.current.fleet;
      const found =
        all.find(
          (a) =>
            rawT &&
            `${a.callsign} ${a.pilot_name} ${a.ship_name} ${a.squad}`.toLowerCase().includes(rawT)
        ) ||
        all.find((a) => a.relay_source && a.relay_source !== "simulator") ||
        all[0];

      if (found) {
        const allySys = inferSystemForPlanet(found.planet) || "Stanton";
        setActiveSystem(allySys);
        onSelectAlly(found);
        ctrl.focusMode = "ally";
        ctrl.focusKey = found.callsign;
        ctrl.desiredDist = 4.4;
        ctrl.desiredPitch = 0.58;
        setFocusLabel(`ALLY LOCK · ${found.callsign.toUpperCase()} (${found.planet.toUpperCase()})`);
      }
      return;
    }

    if (holoCommand.action === "focus_planet" || holoCommand.action === "focus_location") {
      setViewMode("fleet");
      if (holoCommand.location_info) {
        setActiveLocation(holoCommand.location_info);
      }
      const rawT = (holoCommand.target || holoCommand.location_info?.orbit_anchor || "Crusader").trim();
      const lowT = rawT.toLowerCase();
      if (lowT === "stanton" || lowT === "pyro" || lowT === "nyx") {
        const sysName = (lowT.charAt(0).toUpperCase() + lowT.slice(1)) as StarSystemKey;
        setActiveSystem(sysName);
        ctrl.focusMode = "system";
        ctrl.focusKey = sysName;
        ctrl.desiredDist = 24.5;
        setFocusLabel(`${sysName.toUpperCase()} SYSTEM OVERVIEW`);
        return;
      }

      const aliasMap: Record<string, string> = {
        checkmate: "Monox",
        "checkmate station": "Monox",
        orbituary: "Bloom",
        "ruin station": "Terminus",
        ruin: "Terminus",
        levski: "Delamar",
        orison: "Crusader",
        lorville: "Hurston",
        herston: "Hurston",
        "everus harbor": "Hurston",
        "everest harbor": "Hurston",
        "baijini point": "ArcCorp",
        baijini: "ArcCorp",
        area18: "ArcCorp",
        "new babbage": "MicroTech",
        "port tressler": "MicroTech",
        tressler: "MicroTech",
        seraphim: "Crusader",
        "seraphim station": "Crusader",
        "grim hex": "Yela",
        kareah: "Cellin",
        "security post kareah": "Cellin",
        klescher: "Aberdeen",
        "hur-l1": "Hurston",
        "hur-l2": "Hurston",
        "cru-l1": "Crusader",
        "arc-l1": "ArcCorp",
        "mic-l1": "MicroTech",
      };
      const canonical = aliasMap[lowT] || rawT;
      const explicitSys = holoCommand.location_info?.star_system;
      const targetSys =
        explicitSys === "Stanton" || explicitSys === "Pyro" || explicitSys === "Nyx"
          ? explicitSys
          : inferSystemForPlanet(canonical) || dataRef.current.activeSystem;
      setActiveSystem(targetSys);
      const sysDef = STAR_SYSTEMS[targetSys];
      const customLbl = holoCommand.location_info?.name
        ? `${holoCommand.location_info.name.toUpperCase()} (${targetSys.toUpperCase()})`
        : null;

      const pMatch = sysDef.bodies.find(
        (p) => p.name.toLowerCase() === canonical.toLowerCase() || canonical.toLowerCase().includes(p.name.toLowerCase())
      );
      if (pMatch) {
        ctrl.focusMode = "planet";
        ctrl.focusKey = pMatch.name;
        ctrl.desiredDist = holoCommand.location_info?.kind === "space_station" ? 4.8 : 6.0;
        ctrl.desiredPitch = 0.52;
        setFocusLabel(customLbl || `${pMatch.isJumpGate ? "JUMP GATEWAY" : "ORBIT"} · ${pMatch.name.toUpperCase()} (${targetSys.toUpperCase()})`);
        return;
      }

      for (const p of sysDef.bodies) {
        const mMatch = p.moons.find(
          (m) => m.name.toLowerCase() === canonical.toLowerCase() || canonical.toLowerCase().includes(m.name.toLowerCase())
        );
        if (mMatch) {
          ctrl.focusMode = "moon";
          ctrl.focusKey = mMatch.name;
          ctrl.desiredDist = 3.2;
          ctrl.desiredPitch = 0.48;
          setFocusLabel(customLbl || `MOON ORBIT · ${mMatch.name.toUpperCase()} (${p.name.toUpperCase()})`);
          return;
        }
      }
    }
  }, [holoCommand]);

  const switchSystemManual = (sys: StarSystemKey) => {
    setViewMode("fleet");
    setActiveSystem(sys);
    const ctrl = camCtrlRef.current;
    ctrl.focusMode = "system";
    ctrl.focusKey = sys;
    ctrl.desiredDist = 25.0;
    ctrl.desiredPitch = 0.56;
    setFocusLabel(`${sys.toUpperCase()} SYSTEM OVERVIEW`);
  };

  const quickZoom = (factor: number) => {
    const ctrl = camCtrlRef.current;
    ctrl.desiredDist = Math.max(2.3, Math.min(38.0, ctrl.desiredDist * factor));
    if (ctrl.desiredDist >= 23.0 && ctrl.focusMode !== "system") {
      ctrl.focusMode = "system";
      ctrl.focusKey = activeSystem;
      setFocusLabel(`${activeSystem.toUpperCase()} SYSTEM OVERVIEW`);
    }
  };

  const quickFocusSelf = () => {
    const ownSys = inferSystemForPlanet(ship.planet) || "Stanton";
    setSelectedContact(null);
    setViewMode("fleet");
    setActiveSystem(ownSys);
    const ctrl = camCtrlRef.current;
    ctrl.focusMode = "self";
    ctrl.focusKey = "SELF";
    ctrl.desiredDist = 4.2;
    ctrl.desiredPitch = 0.62;
    setFocusLabel(`OWN SHIP GRID · ${ship.zone.toUpperCase()}`);
  };

  const quickFocusAlly = (ally: AllyShipState) => {
    const allySys = inferSystemForPlanet(ally.planet) || "Stanton";
    setSelectedContact(null);
    onSelectAlly(ally);
    setViewMode("fleet");
    setActiveSystem(allySys);
    const ctrl = camCtrlRef.current;
    ctrl.focusMode = "ally";
    ctrl.focusKey = ally.callsign;
    ctrl.desiredDist = 4.5;
    ctrl.desiredPitch = 0.58;
    setFocusLabel(`PARTY LOCK · ${ally.callsign.toUpperCase()} (${ally.planet.toUpperCase()})`);
  };

  const quickFocusContact = (rc: RadarContact) => {
    const iff = resolveContactIff(rc);
    const rcSys = inferSystemForPlanet(rc.zone || rc.planet || "") || inferSystemForPlanet(rc.planet || "") || activeSystem;
    setSelectedContact(rc);
    setRosterOpen(false);
    setViewMode("fleet");
    setActiveSystem(rcSys);
    const ctrl = camCtrlRef.current;
    ctrl.focusMode = "contact";
    ctrl.focusKey = rc.contact_id;
    ctrl.desiredDist = 4.6;
    ctrl.desiredPitch = 0.58;
    const tag = rc.callsign || rc.ship_name || rc.contact_id;
    setFocusLabel(`${iff.toUpperCase()} TRACK · ${tag.toUpperCase()}`);
  };

  const triggerIffDemo = async (enable: boolean) => {
    if (iffDemoBusy) return;
    setIffDemoBusy(true);
    try {
      await fetch("/api/simulator/scenario", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ scenario: enable ? "f16_iff_demo" : "clear_contacts" }),
      });
      if (!enable) setSelectedContact(null);
    } catch {
      // ignore sandbox offline errors
    } finally {
      setIffDemoBusy(false);
    }
  };

  const quickReset = () => {
    setSelectedContact(null);
    setViewMode("fleet");
    const ctrl = camCtrlRef.current;
    ctrl.focusMode = "system";
    ctrl.focusKey = activeSystem;
    ctrl.desiredDist = 25.0;
    ctrl.desiredPitch = 0.56;
    setFocusLabel(`${activeSystem.toUpperCase()} SYSTEM OVERVIEW`);
  };

  useEffect(() => {
    const container = mountRef.current;
    if (!container) return;

    const width = container.clientWidth || window.innerWidth;
    const height = container.clientHeight || window.innerHeight;

    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(44, width / height, 0.1, 260);

    const renderer = createSafeWebGLRenderer({ antialias: true, alpha: true });
    if (!renderer) {
      return;
    }
    renderer.setSize(width, height);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    container.innerHTML = "";
    container.appendChild(renderer.domElement);

    let contextLost = false;
    const detachContextGuards = attachWebGLContextGuards(
      renderer.domElement,
      () => {
        contextLost = true;
      },
      () => {
        contextLost = false;
      }
    );

    const fleetGroup = new THREE.Group();
    scene.add(fleetGroup);

    // === 1. POLAR TACTICAL HOLOGRAPHIC FLOOR GRID ===
    const floorY = -2.1;
    const gridGroup = new THREE.Group();
    gridGroup.position.y = floorY;
    fleetGroup.add(gridGroup);

    for (const r of [3.5, 7.5, 11.5, 15.8, 20.5, 25.5]) {
      gridGroup.add(createOrbitLine(r, 0x14b8a6, r === 20.5 ? 0.16 : 0.085, 128));
    }
    const spokePositions: number[] = [];
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * Math.PI * 2;
      spokePositions.push(Math.cos(a) * 2.2, 0, Math.sin(a) * 25.5);
    }
    const radialPts: number[] = [];
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * Math.PI * 2;
      radialPts.push(Math.cos(a) * 2.2, 0, Math.sin(a) * 2.2);
      radialPts.push(Math.cos(a) * 25.5, 0, Math.sin(a) * 25.5);
    }
    void spokePositions;
    const spokeGeo = new THREE.BufferGeometry();
    spokeGeo.setAttribute("position", new THREE.Float32BufferAttribute(radialPts, 3));
    gridGroup.add(
      new THREE.LineSegments(
        spokeGeo,
        new THREE.LineBasicMaterial({
          color: 0x0d9488,
          transparent: true,
          opacity: 0.085,
          depthWrite: false,
          blending: THREE.AdditiveBlending,
        })
      )
    );

    // Subtle deep-space ambient dust field
    const dustCount = 360;
    const dustPos = new Float32Array(dustCount * 3);
    for (let i = 0; i < dustCount; i++) {
      const r = 4 + Math.random() * 34;
      const th = Math.random() * Math.PI * 2;
      dustPos[i * 3] = Math.cos(th) * r;
      dustPos[i * 3 + 1] = (Math.random() - 0.5) * 14;
      dustPos[i * 3 + 2] = Math.sin(th) * r;
    }
    const dustGeo = new THREE.BufferGeometry();
    dustGeo.setAttribute("position", new THREE.Float32BufferAttribute(dustPos, 3));
    fleetGroup.add(
      new THREE.Points(
        dustGeo,
        new THREE.PointsMaterial({
          color: 0x5eead4,
          size: 0.06,
          transparent: true,
          opacity: 0.28,
          depthWrite: false,
          blending: THREE.AdditiveBlending,
        })
      )
    );

    // === 2. PRE-BUILT MULTI-SYSTEM ASTROGRAPHS (STANTON, PYRO, NYX — 0ms SWITCHING!) ===
    const planetShaders: Array<{ uTime: { value: number } }> = [];
    const planetSpinners: THREE.Object3D[] = [];
    const gateSpinners: THREE.Object3D[] = [];

    type SystemSceneBundle = {
      group: THREE.Group;
      planetPositions: Record<string, THREE.Vector3>;
      moonPositions: Record<string, THREE.Vector3>;
      moonUpdaters: Array<{
        name: string;
        parentPos: THREE.Vector3;
        orbit: number;
        baseAngle: number;
        speed: number;
        group: THREE.Group;
      }>;
    };

    const systemBundles = {} as Record<StarSystemKey, SystemSceneBundle>;

    (["Stanton", "Pyro", "Nyx"] as StarSystemKey[]).forEach((sysKey) => {
      const sysDef = STAR_SYSTEMS[sysKey];
      const sysGroup = new THREE.Group();
      fleetGroup.add(sysGroup);

      const pPositions: Record<string, THREE.Vector3> = { [sysKey]: new THREE.Vector3(0, 0, 0) };
      const mPositions: Record<string, THREE.Vector3> = {};
      const mUpdaters: SystemSceneBundle["moonUpdaters"] = [];

      // Central Star
      const starUniforms = {
        uTime: { value: 0 },
        uPrimary: { value: new THREE.Color(sysDef.starPrimary) },
        uRim: { value: new THREE.Color(sysDef.starRim) },
        uBands: { value: 1.0 },
        uOpacity: { value: 0.96 },
      };
      planetShaders.push(starUniforms);

      const starMesh = new THREE.Mesh(
        new THREE.SphereGeometry(sysDef.starSize, 44, 44),
        new THREE.ShaderMaterial({
          uniforms: starUniforms,
          vertexShader: HOLO_PLANET_VERT,
          fragmentShader: HOLO_PLANET_FRAG,
          transparent: true,
          depthWrite: false,
          blending: THREE.AdditiveBlending,
          side: THREE.DoubleSide,
        })
      );
      sysGroup.add(starMesh);

      const starDots = createDottedGlobe(sysDef.starSize * 0.78, sysDef.starRim, 14, 0.055, 0.85);
      sysGroup.add(starDots);
      planetSpinners.push(starDots);

      const sRing1 = createOrbitLine(sysDef.starSize * 1.48, sysDef.starRim, 0.34, 96);
      sRing1.rotation.x = 0.28;
      const sRing2 = createOrbitLine(sysDef.starSize * 1.78, sysKey === "Pyro" ? 0xf97316 : 0x5eead4, 0.2, 96);
      sRing2.rotation.z = -0.35;
      sysGroup.add(sRing1, sRing2);
      gateSpinners.push(sRing1);

      // Planets, Asteroid Belts & Jump Point Wormhole Gateways
      sysDef.bodies.forEach((p) => {
        const orbitColor = p.isJumpGate ? 0xa855f7 : sysKey === "Pyro" ? 0xf97316 : 0x2dd4bf;
        sysGroup.add(createOrbitLine(p.orbit, orbitColor, p.asteroidBelt ? 0.38 : 0.16, 160));
        if (p.asteroidBelt) {
          sysGroup.add(createOrbitLine(p.orbit - 0.35, 0x67e8f9, 0.2, 140));
          sysGroup.add(createOrbitLine(p.orbit + 0.35, 0x67e8f9, 0.2, 140));
        }

        const px = Math.cos(p.angle) * p.orbit;
        const pz = Math.sin(p.angle) * p.orbit;
        const pVec = new THREE.Vector3(px, 0, pz);
        pPositions[p.name] = pVec;

        const pGroup = new THREE.Group();
        pGroup.position.copy(pVec);
        sysGroup.add(pGroup);

        if (p.isJumpGate) {
          // Futuristic Jump Point Wormhole Portal Ring
          const torusOuter = new THREE.Mesh(
            new THREE.TorusGeometry(p.size * 1.05, 0.045, 16, 64),
            new THREE.MeshBasicMaterial({
              color: 0xc084fc,
              transparent: true,
              opacity: 0.88,
              blending: THREE.AdditiveBlending,
            })
          );
          torusOuter.rotation.y = -p.angle + Math.PI / 2;
          const torusInner = new THREE.Mesh(
            new THREE.TorusGeometry(p.size * 0.68, 0.03, 14, 48),
            new THREE.MeshBasicMaterial({
              color: 0x5eead4,
              transparent: true,
              opacity: 0.85,
              blending: THREE.AdditiveBlending,
            })
          );
          pGroup.add(torusOuter, torusInner);
          gateSpinners.push(torusInner);
        } else {
          const u = {
            uTime: { value: 0 },
            uPrimary: { value: new THREE.Color(p.primary) },
            uRim: { value: new THREE.Color(p.rim) },
            uBands: { value: p.gasBands ? 1.0 : 0.0 },
            uOpacity: { value: 0.92 },
          };
          planetShaders.push(u);

          pGroup.add(
            new THREE.Mesh(
              new THREE.SphereGeometry(p.size, 40, 40),
              new THREE.ShaderMaterial({
                uniforms: u,
                vertexShader: HOLO_PLANET_VERT,
                fragmentShader: HOLO_PLANET_FRAG,
                transparent: true,
                depthWrite: false,
                blending: THREE.AdditiveBlending,
                side: THREE.DoubleSide,
              })
            )
          );

          const dottedCore = createDottedGlobe(p.size * 0.78, p.rim, 12, 0.042, 0.78);
          pGroup.add(dottedCore);
          planetSpinners.push(dottedCore);

          const eqRing = createOrbitLine(p.size * 1.38, p.rim, 0.42, 72);
          eqRing.rotation.x = p.gasBands ? 0.18 : 0.08;
          pGroup.add(eqRing);

          if (p.gasBands) {
            const gasRing = createOrbitLine(p.size * 1.68, 0x5eead4, 0.22, 84);
            gasRing.rotation.x = -0.14;
            pGroup.add(gasRing);
          }
        }

        // Drop-stem down to floor grid
        const stemGeo = new THREE.BufferGeometry().setFromPoints([
          new THREE.Vector3(0, -p.size * 1.05, 0),
          new THREE.Vector3(0, floorY, 0),
        ]);
        pGroup.add(
          new THREE.Line(
            stemGeo,
            new THREE.LineBasicMaterial({
              color: p.rim,
              transparent: true,
              opacity: 0.22,
              depthWrite: false,
              blending: THREE.AdditiveBlending,
            })
          )
        );
        const baseRing = createOrbitLine(p.size * 0.72, p.rim, 0.24, 48);
        baseRing.position.y = floorY;
        pGroup.add(baseRing);

        // Moons
        p.moons.forEach((m) => {
          pGroup.add(createOrbitLine(m.orbit, 0x5eead4, 0.11, 72));
          const mGroup = new THREE.Group();
          sysGroup.add(mGroup);

          const mu = {
            uTime: { value: 0 },
            uPrimary: { value: new THREE.Color(m.color) },
            uRim: { value: new THREE.Color(0xe0f2fe) },
            uBands: { value: 0.0 },
            uOpacity: { value: 0.85 },
          };
          planetShaders.push(mu);

          mGroup.add(
            new THREE.Mesh(
              new THREE.SphereGeometry(m.size, 24, 24),
              new THREE.ShaderMaterial({
                uniforms: mu,
                vertexShader: HOLO_PLANET_VERT,
                fragmentShader: HOLO_PLANET_FRAG,
                transparent: true,
                depthWrite: false,
                blending: THREE.AdditiveBlending,
                side: THREE.DoubleSide,
              })
            )
          );
          mGroup.add(createDottedGlobe(m.size * 0.82, m.color, 7, 0.025, 0.75));
          if (m.ring) {
            const yelaBelt = createOrbitLine(m.size * 2.15, 0x67e8f9, 0.45, 56);
            yelaBelt.rotation.x = 0.25;
            mGroup.add(yelaBelt);
          }

          const mx = pVec.x + Math.cos(m.angle) * m.orbit;
          const mz = pVec.z + Math.sin(m.angle) * m.orbit;
          mGroup.position.set(mx, 0, mz);
          mPositions[m.name] = new THREE.Vector3(mx, 0, mz);
          mUpdaters.push({
            name: m.name,
            parentPos: pVec,
            orbit: m.orbit,
            baseAngle: m.angle,
            speed: m.speed,
            group: mGroup,
          });
        });
      });

      systemBundles[sysKey] = {
        group: sysGroup,
        planetPositions: pPositions,
        moonPositions: mPositions,
        moonUpdaters: mUpdaters,
      };
    });

    // === 3. ANIMATED 3D QUANTUM ROUTE VECTOR ARC + TRAVELLING PULSES ===
    const routeGroup = new THREE.Group();
    routeGroup.visible = false;
    fleetGroup.add(routeGroup);

    const routeLineGeo = new THREE.BufferGeometry();
    const routeLineMat = new THREE.LineBasicMaterial({
      color: 0x2dd4bf,
      transparent: true,
      opacity: 0.92,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    const routeLine = new THREE.Line(routeLineGeo, routeLineMat);
    routeGroup.add(routeLine);

    const routePulses = [0, 1, 2].map(() => {
      const pulse = new THREE.Mesh(
        new THREE.SphereGeometry(0.16, 16, 16),
        new THREE.MeshBasicMaterial({
          color: 0x99f6e4,
          transparent: true,
          opacity: 0.95,
          blending: THREE.AdditiveBlending,
        })
      );
      routeGroup.add(pulse);
      return pulse;
    });
    let cachedRouteKey = "";
    let cachedCurve: THREE.QuadraticBezierCurve3 | null = null;

    // === 4. BLACK-BOX CORPSE RECOVERY BEACON ===
    const corpseGroup = new THREE.Group();
    corpseGroup.visible = false;
    const corpseCore = new THREE.Mesh(
      new THREE.OctahedronGeometry(0.26, 0),
      new THREE.MeshBasicMaterial({
        color: 0xef4444,
        transparent: true,
        opacity: 0.95,
        blending: THREE.AdditiveBlending,
      })
    );
    const corpseRing = createOrbitLine(0.55, 0xf87171, 0.8, 48);
    corpseGroup.add(corpseCore, corpseRing);
    fleetGroup.add(corpseGroup);

    // === 5. OWN-SHIP LIVE HOLOGRAPHIC BEACON (COMPACT F-16 HSD OWNSHIP) ===
    const ownGroup = new THREE.Group();
    fleetGroup.add(ownGroup);

    const ownBeacon = new THREE.Mesh(
      new THREE.ConeGeometry(0.08, 0.24, 4),
      new THREE.MeshBasicMaterial({
        color: 0xe2e8f0,
        transparent: true,
        opacity: 0.9,
        blending: THREE.AdditiveBlending,
      })
    );
    ownBeacon.rotation.x = Math.PI / 2;
    ownGroup.add(ownBeacon);

    const ownGridRing1 = createOrbitLine(0.24, 0x94a3b8, 0.45, 48);
    const ownGridRing2 = createOrbitLine(0.45, 0x2dd4bf, 0.2, 48);
    const ownCrossGeo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(-0.55, 0, 0),
      new THREE.Vector3(0.55, 0, 0),
      new THREE.Vector3(0, 0, -0.55),
      new THREE.Vector3(0, 0, 0.55),
    ]);
    ownGroup.add(
      ownGridRing1,
      ownGridRing2,
      new THREE.LineSegments(
        ownCrossGeo,
        new THREE.LineBasicMaterial({
          color: 0x2dd4bf,
          transparent: true,
          opacity: 0.22,
          depthWrite: false,
          blending: THREE.AdditiveBlending,
        })
      ),
      new THREE.Line(
        new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0), new THREE.Vector3(0, floorY, 0)]),
        new THREE.LineBasicMaterial({
          color: 0x94a3b8,
          transparent: true,
          opacity: 0.28,
          depthWrite: false,
          blending: THREE.AdditiveBlending,
        })
      )
    );

    // === 6. F-16 3D TARGET ACQUISITION BRACKETS, PARTY PIPS & RADAR CONTACTS ===
    const lockReticle = new THREE.Group();
    const lbR = 0.24;
    const lbA = 0.1;
    const lockBracketGeo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(-lbR, 0, -lbR), new THREE.Vector3(-lbR + lbA, 0, -lbR),
      new THREE.Vector3(-lbR, 0, -lbR), new THREE.Vector3(-lbR, 0, -lbR + lbA),
      new THREE.Vector3(lbR, 0, -lbR), new THREE.Vector3(lbR - lbA, 0, -lbR),
      new THREE.Vector3(lbR, 0, -lbR), new THREE.Vector3(lbR, 0, -lbR + lbA),
      new THREE.Vector3(-lbR, 0, lbR), new THREE.Vector3(-lbR + lbA, 0, lbR),
      new THREE.Vector3(-lbR, 0, lbR), new THREE.Vector3(-lbR, 0, lbR - lbA),
      new THREE.Vector3(lbR, 0, lbR), new THREE.Vector3(lbR - lbA, 0, lbR),
      new THREE.Vector3(lbR, 0, lbR), new THREE.Vector3(lbR, 0, lbR - lbA),
    ]);
    const lockBracketMat = new THREE.LineBasicMaterial({
      color: 0x22c55e,
      transparent: true,
      opacity: 0.9,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    const lockBrackets = new THREE.LineSegments(lockBracketGeo, lockBracketMat);
    lockReticle.add(lockBrackets);
    lockReticle.visible = false;
    fleetGroup.add(lockReticle);

    const allyNodes = new Map<
      string,
      { group: THREE.Group; core: THREE.Mesh; ring: THREE.LineLoop }
    >();
    const contactNodes = new Map<
      string,
      { group: THREE.Group; core: THREE.Mesh; ring: THREE.LineLoop; stem: THREE.Line }
    >();

    // === 7. OWN-SHIP 3D TACTICAL WIREFRAME VIEW ===
    const shipGroup = new THREE.Group();
    shipGroup.visible = false;
    scene.add(shipGroup);

    const hullGroup = new THREE.Group();
    shipGroup.add(hullGroup);

    const hullMat = new THREE.MeshBasicMaterial({
      color: 0x5eead4,
      wireframe: true,
      transparent: true,
      opacity: 0.78,
      blending: THREE.AdditiveBlending,
    });
    const fuselage = new THREE.Mesh(new THREE.ConeGeometry(1.15, 5.4, 6), hullMat);
    fuselage.rotation.x = Math.PI / 2;
    const wings = new THREE.Mesh(new THREE.BoxGeometry(6.8, 0.16, 1.9), hullMat);
    wings.position.z = -0.5;
    const tail = new THREE.Mesh(new THREE.BoxGeometry(1.8, 1.05, 0.18), hullMat);
    tail.position.set(0, 0.55, -2.1);
    hullGroup.add(fuselage, wings, tail);
    shipGroup.add(createOrbitLine(4.65, 0x14b8a6, 0.22, 96));

    const makeShieldArc = (startAngle: number) => {
      const geo = new THREE.RingGeometry(4.0, 4.34, 36, 1, startAngle, Math.PI / 2 - 0.14);
      const mat = new THREE.MeshBasicMaterial({
        color: 0x2dd4bf,
        transparent: true,
        opacity: 0.65,
        side: THREE.DoubleSide,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
      });
      const mesh = new THREE.Mesh(geo, mat);
      mesh.rotation.x = -Math.PI / 2;
      return mesh;
    };
    const shieldFront = makeShieldArc(Math.PI / 4 + 0.07);
    const shieldLeft = makeShieldArc((3 * Math.PI) / 4 + 0.07);
    const shieldBack = makeShieldArc((5 * Math.PI) / 4 + 0.07);
    const shieldRight = makeShieldArc((7 * Math.PI) / 4 + 0.07);
    shipGroup.add(shieldFront, shieldLeft, shieldBack, shieldRight);

    // Interactive mouse orbit + wheel zoom
    const domEl = renderer.domElement;
    const onPointerDown = (e: PointerEvent) => {
      camCtrlRef.current.dragging = true;
      camCtrlRef.current.lastX = e.clientX;
      camCtrlRef.current.lastY = e.clientY;
    };
    const onPointerMove = (e: PointerEvent) => {
      if (!camCtrlRef.current.dragging) return;
      const dx = e.clientX - camCtrlRef.current.lastX;
      const dy = e.clientY - camCtrlRef.current.lastY;
      camCtrlRef.current.lastX = e.clientX;
      camCtrlRef.current.lastY = e.clientY;
      camCtrlRef.current.desiredYaw -= dx * 0.006;
      camCtrlRef.current.desiredPitch = Math.max(0.14, Math.min(1.38, camCtrlRef.current.desiredPitch + dy * 0.005));
    };
    const onPointerUp = () => {
      camCtrlRef.current.dragging = false;
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const ctrl = camCtrlRef.current;
      const factor = e.deltaY > 0 ? 1.14 : 0.88;
      ctrl.desiredDist = Math.max(2.3, Math.min(38.0, ctrl.desiredDist * factor));
    };

    domEl.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    domEl.addEventListener("wheel", onWheel, { passive: false });

    const clock = new THREE.Clock();
    let animId = 0;
    let frameCount = 0;
    const shieldColor = (pct: number) => (pct < 30 ? 0xef4444 : pct < 65 ? 0xf59e0b : 0x2dd4bf);
    const projVec = new THREE.Vector3();

    const animate = () => {
      animId = requestAnimationFrame(animate);
      frameCount++;
      const t = clock.getElapsedTime();
      const {
        ship: s,
        fleet: f,
        viewMode: mode,
        selectedAlly: curSelAlly,
        selectedContact: curSelContact,
        shipName: sName,
        activeSystem: curSys,
        activeRoute: rt,
        lastDeath: deathMk,
        rallyPin: activeRally,
      } = dataRef.current;
      const ctrl = camCtrlRef.current;

      fleetGroup.visible = mode === "fleet";
      shipGroup.visible = mode === "ship" || mode === "ally_ship";

      planetShaders.forEach((u) => {
        u.uTime.value = t;
      });

      if (mode === "fleet") {
        (["Stanton", "Pyro", "Nyx"] as StarSystemKey[]).forEach((sk) => {
          systemBundles[sk].group.visible = sk === curSys;
        });

        const bundle = systemBundles[curSys];
        const sysDef = STAR_SYSTEMS[curSys];
        const planetPositions = bundle.planetPositions;
        const moonPositions = bundle.moonPositions;

        planetSpinners.forEach((sp) => {
          sp.rotation.y += 0.0042;
        });
        gateSpinners.forEach((gs) => {
          gs.rotation.z += 0.012;
        });

        bundle.moonUpdaters.forEach((m) => {
          const a = m.baseAngle + t * m.speed * 0.25;
          const mx = m.parentPos.x + Math.cos(a) * m.orbit;
          const mz = m.parentPos.z + Math.sin(a) * m.orbit;
          m.group.position.set(mx, 0, mz);
          m.group.rotation.y += 0.008;
          moonPositions[m.name].set(mx, 0, mz);
        });

        // Update 3D Quantum Route Vector Beam
        const rtSys = rt ? (inferSystemForPlanet(rt.system) || "Stanton") : null;
        if (rt && rtSys === curSys) {
          const pFrom = planetPositions[rt.from_node] || Object.values(planetPositions)[1];
          const pTo = planetPositions[rt.to_node] || Object.values(planetPositions)[2];
          if (pFrom && pTo && pFrom !== pTo) {
            const rKey = `${curSys}:${rt.from_node}->${rt.to_node}:${rt.fuel_ok}`;
            if (rKey !== cachedRouteKey) {
              cachedRouteKey = rKey;
              const mid = pFrom.clone().add(pTo).multiplyScalar(0.5);
              mid.y = 1.65 + pFrom.distanceTo(pTo) * 0.06;
              cachedCurve = new THREE.QuadraticBezierCurve3(
                new THREE.Vector3(pFrom.x, 0.22, pFrom.z),
                mid,
                new THREE.Vector3(pTo.x, 0.22, pTo.z)
              );
              routeLineGeo.setFromPoints(cachedCurve.getPoints(72));
              routeLineMat.color.setHex(rt.fuel_ok ? 0x2dd4bf : 0xf59e0b);
            }
            routeGroup.visible = true;
            if (cachedCurve) {
              routePulses.forEach((pulse, idx) => {
                const uProg = (t * 0.34 + idx / routePulses.length) % 1.0;
                pulse.position.copy(cachedCurve!.getPoint(uProg));
                (pulse.material as THREE.MeshBasicMaterial).color.setHex(rt.fuel_ok ? 0x99f6e4 : 0xfde68a);
              });
            }
          } else {
            routeGroup.visible = false;
          }
        } else {
          routeGroup.visible = false;
        }

        // Update Black-Box Corpse Recovery Marker
        const deathSys = deathMk ? (inferSystemForPlanet(deathMk.planet) || "Stanton") : null;
        if (deathMk && deathSys === curSys) {
          const dCenter = planetPositions[deathMk.planet] || Object.values(planetPositions)[1];
          corpseGroup.visible = true;
          corpseGroup.position.set(dCenter.x - 1.25, 0.38 + Math.sin(t * 3.5) * 0.08, dCenter.z - 1.05);
          corpseCore.rotation.y += 0.035;
          corpseRing.scale.setScalar(1.0 + Math.abs(Math.sin(t * 5.0)) * 0.45);
        } else {
          corpseGroup.visible = false;
        }

        // Own ship position (only shown when vessel configured, telemetry live/active, party active, or explicitly focused!)
        const ownSys = inferSystemForPlanet(s.zone) || inferSystemForPlanet(s.planet) || "Stanton";
        const hasActiveOwnship = Boolean(
          (sName && sName.trim().length > 0) ||
            (s.source !== "simulator" && s.source !== "rust_simulator") ||
            s.speed_mps > 0 ||
            s.under_fire ||
            (s.radar_contacts?.length ?? 0) > 0 ||
            f.length > 0 ||
            ctrl.focusMode === "self"
        );
        ownGroup.visible = hasActiveOwnship && ownSys === curSys;
        let ownAngle = t * 0.18 + 0.9;
        if (ownGroup.visible) {
          const ownAnchor = resolveBodyAnchor(s.planet, s.zone, planetPositions, moonPositions);
          const ownOrbitR = ownAnchor.isMoon ? 0.46 : 1.48;
          ownGroup.position.set(
            ownAnchor.pos.x + Math.cos(ownAngle) * ownOrbitR,
            0.18 + Math.sin(t * 2.0) * 0.04,
            ownAnchor.pos.z + Math.sin(ownAngle) * ownOrbitR
          );
          ownBeacon.rotation.z = -ownAngle;
          ownGridRing1.rotation.y += 0.008;
        }

        // Connected party members in current system (strictly Green #22c55e per F-16 HSD IFF)
        const activeCallsigns = new Set(f.map((a) => a.callsign));
        for (const [cs, obj] of allyNodes.entries()) {
          if (!activeCallsigns.has(cs)) {
            fleetGroup.remove(obj.group);
            allyNodes.delete(cs);
          }
        }

        const allyWorldPos: Record<string, THREE.Vector3> = {};
        const allyHeadingAngle: Record<string, number> = {};
        const planetAllyCounter = new Map<string, number>();
        f.forEach((ally) => {
          let entry = allyNodes.get(ally.callsign);
          if (!entry) {
            const g = new THREE.Group();
            const core = new THREE.Mesh(
              new THREE.SphereGeometry(ally.ship_class === "Capital" ? 0.085 : 0.06, 10, 10),
              new THREE.MeshBasicMaterial({
                color: F16_IFF_HEX.party,
                transparent: true,
                opacity: 0.94,
                blending: THREE.AdditiveBlending,
              })
            );
            const ring = createOrbitLine(0.16, 0xf59e0b, 0.72, 24);
            const stem = new THREE.Line(
              new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0), new THREE.Vector3(0, floorY, 0)]),
              new THREE.LineBasicMaterial({
                color: F16_IFF_HEX.party,
                transparent: true,
                opacity: 0.2,
                depthWrite: false,
                blending: THREE.AdditiveBlending,
              })
            );
            g.add(core, ring, stem);
            fleetGroup.add(g);
            entry = { group: g, core, ring };
            allyNodes.set(ally.callsign, entry);
          }

          const allySys = inferSystemForPlanet(ally.zone) || inferSystemForPlanet(ally.planet) || "Stanton";
          entry.group.visible = allySys === curSys;
          if (!entry.group.visible) return;

          const anchor = resolveBodyAnchor(ally.planet, ally.zone, planetPositions, moonPositions);
          const localSlot = planetAllyCounter.get(ally.planet) ?? 0;
          planetAllyCounter.set(ally.planet, localSlot + 1);
          const formationScale = f.length > 3 ? (localSlot % 3) * 0.24 : 0;
          const formationAngleOffset = f.length > 3 ? Math.floor(localSlot / 3) * 0.42 : 0;
          const rDist =
            (anchor.isMoon ? 0.48 : Math.min(2.65, Math.max(1.3, ally.orbit_radius * 0.88))) + formationScale;
          const effAngle = ally.orbit_angle_rad + formationAngleOffset;
          const ax = anchor.pos.x + Math.cos(effAngle) * rDist;
          const az = anchor.pos.z + Math.sin(effAngle) * rDist;
          entry.group.position.set(ax, 0.22, az);
          allyWorldPos[ally.callsign] = new THREE.Vector3(ax, 0.22, az);
          allyHeadingAngle[ally.callsign] = effAngle;

          // Party tracks stay F-16 Green (#22c55e) even when under fire; amber ring indicates distress.
          (entry.core.material as THREE.MeshBasicMaterial).color.setHex(F16_IFF_HEX.party);
          const distressed = Boolean(ally.under_fire || ally.incapacitated || ally.status === "DISTRESS");
          entry.ring.visible = distressed;
          if (distressed) {
            entry.ring.scale.setScalar(1.0 + Math.abs(Math.sin(t * 7)) * 0.42);
          }
        });

        // Hostile (Red), Friendly (Blue), Unknown (Yellow) FCR / Link-16 radar contacts
        const rcs = s.radar_contacts || [];
        const activeContactIds = new Set(rcs.map((c) => c.contact_id));
        for (const [cid, obj] of contactNodes.entries()) {
          if (!activeContactIds.has(cid)) {
            fleetGroup.remove(obj.group);
            contactNodes.delete(cid);
          }
        }

        const contactWorldPos: Record<string, THREE.Vector3> = {};
        const contactHeadingAngle: Record<string, number> = {};
        rcs.forEach((rc, idx) => {
          const iff = resolveContactIff(rc);
          const hexCol = F16_IFF_HEX[iff];
          let entry = contactNodes.get(rc.contact_id);
          if (!entry) {
            const g = new THREE.Group();
            const core = new THREE.Mesh(
              new THREE.OctahedronGeometry(0.072, 0),
              new THREE.MeshBasicMaterial({
                color: hexCol,
                transparent: true,
                opacity: 0.95,
                blending: THREE.AdditiveBlending,
              })
            );
            const ring = createOrbitLine(0.16, hexCol, 0.85, 24);
            const stem = new THREE.Line(
              new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0), new THREE.Vector3(0, floorY, 0)]),
              new THREE.LineBasicMaterial({
                color: hexCol,
                transparent: true,
                opacity: 0.24,
                depthWrite: false,
                blending: THREE.AdditiveBlending,
              })
            );
            g.add(core, ring, stem);
            fleetGroup.add(g);
            entry = { group: g, core, ring, stem };
            contactNodes.set(rc.contact_id, entry);
          }

          const rcPlanet = rc.planet || s.planet || "Crusader";
          const rcZone = rc.zone || s.zone || rcPlanet;
          const rcSys = inferSystemForPlanet(rcZone) || inferSystemForPlanet(rcPlanet) || "Stanton";
          entry.group.visible = rcSys === curSys;
          if (!entry.group.visible) return;

          const anchor = resolveBodyAnchor(rcPlanet, rcZone, planetPositions, moonPositions);
          const baseAng = typeof rc.orbit_angle_rad === "number" ? rc.orbit_angle_rad : (idx * 1.15) % Math.PI;
          const rDist = anchor.isMoon ? 0.54 : Math.min(2.55, Math.max(1.25, rc.orbit_radius || 1.68));
          const cx = anchor.pos.x + Math.cos(baseAng) * rDist;
          const cz = anchor.pos.z + Math.sin(baseAng) * rDist;
          entry.group.position.set(cx, 0.24, cz);
          contactWorldPos[rc.contact_id] = new THREE.Vector3(cx, 0.24, cz);
          contactHeadingAngle[rc.contact_id] = baseAng;

          (entry.core.material as THREE.MeshBasicMaterial).color.setHex(hexCol);
          (entry.ring.material as THREE.LineBasicMaterial).color.setHex(hexCol);
          (entry.stem.material as THREE.LineBasicMaterial).color.setHex(hexCol);
          const isLocked = Boolean(rc.locked || curSelContact?.contact_id === rc.contact_id);
          entry.ring.visible = isLocked;
          if (isLocked) {
            entry.ring.scale.setScalar(1.0 + Math.abs(Math.sin(t * 5.2)) * 0.35);
          }
        });

        // Smooth camera fly-to target + IFF-matched F-16 3D bracket reticle
        const desiredTarget = new THREE.Vector3(0, 0, 0);
        if (ctrl.focusMode === "self" && ownGroup.visible) {
          desiredTarget.copy(ownGroup.position);
          lockBracketMat.color.setHex(F16_IFF_HEX.self);
          lockReticle.visible = true;
          lockReticle.position.copy(ownGroup.position);
          lockReticle.scale.setScalar(1.0 + Math.sin(t * 3.2) * 0.08);
        } else if (ctrl.focusMode === "corpse" && corpseGroup.visible) {
          desiredTarget.copy(corpseGroup.position);
          lockBracketMat.color.setHex(F16_IFF_HEX.hostile);
          lockReticle.visible = true;
          lockReticle.position.copy(corpseGroup.position);
          lockReticle.scale.setScalar(1.1 + Math.sin(t * 4.0) * 0.12);
        } else if (ctrl.focusMode === "ally" && allyWorldPos[ctrl.focusKey]) {
          desiredTarget.copy(allyWorldPos[ctrl.focusKey]);
          lockBracketMat.color.setHex(F16_IFF_HEX.party);
          lockReticle.visible = true;
          lockReticle.position.copy(desiredTarget);
          lockReticle.scale.setScalar(1.0 + Math.sin(t * 3.8) * 0.08);
        } else if (ctrl.focusMode === "contact" && contactWorldPos[ctrl.focusKey]) {
          desiredTarget.copy(contactWorldPos[ctrl.focusKey]);
          const foundRc = rcs.find((r) => r.contact_id === ctrl.focusKey);
          const rcIff = foundRc ? resolveContactIff(foundRc) : "unknown";
          lockBracketMat.color.setHex(F16_IFF_HEX[rcIff]);
          lockReticle.visible = true;
          lockReticle.position.copy(desiredTarget);
          lockReticle.scale.setScalar(1.05 + Math.sin(t * 4.4) * 0.09);
        } else if (ctrl.focusMode === "planet" && planetPositions[ctrl.focusKey]) {
          desiredTarget.copy(planetPositions[ctrl.focusKey]);
          lockBracketMat.color.setHex(0x2dd4bf);
          lockReticle.visible = true;
          lockReticle.position.copy(desiredTarget);
          lockReticle.scale.setScalar(2.2 + Math.sin(t * 2.4) * 0.06);
        } else if (ctrl.focusMode === "moon" && moonPositions[ctrl.focusKey]) {
          desiredTarget.copy(moonPositions[ctrl.focusKey]);
          lockBracketMat.color.setHex(0x38bdf8);
          lockReticle.visible = true;
          lockReticle.position.copy(desiredTarget);
          lockReticle.scale.setScalar(0.95 + Math.sin(t * 3.0) * 0.06);
        } else {
          lockReticle.visible = false;
        }
        lockReticle.rotation.y += 0.008;

        if (!ctrl.dragging && ctrl.focusMode === "system") {
          ctrl.desiredYaw += 0.00055;
        }

        ctrl.currentTarget.lerp(desiredTarget, 0.065);
        ctrl.currentDist += (ctrl.desiredDist - ctrl.currentDist) * 0.075;
        ctrl.currentYaw += (ctrl.desiredYaw - ctrl.currentYaw) * 0.09;
        ctrl.currentPitch += (ctrl.desiredPitch - ctrl.currentPitch) * 0.09;

        const horiz = Math.cos(ctrl.currentPitch) * ctrl.currentDist;
        camera.position.set(
          ctrl.currentTarget.x + Math.sin(ctrl.currentYaw) * horiz,
          ctrl.currentTarget.y + Math.sin(ctrl.currentPitch) * ctrl.currentDist,
          ctrl.currentTarget.z + Math.cos(ctrl.currentYaw) * horiz
        );
        camera.lookAt(ctrl.currentTarget);

        // Project crisp naked labels + F-16 HSD / FCR SVG blips
        if (frameCount % 3 === 0) {
          const w = container.clientWidth || window.innerWidth;
          const h = container.clientHeight || window.innerHeight;
          const cRect = container.getBoundingClientRect();
          const hRect = hudRef.current ? hudRef.current.getBoundingClientRect() : null;
          const hudLeft = hRect ? hRect.left - cRect.left - 32 : w;
          const hudTop = hRect ? hRect.top - cRect.top - 16 : h;
          const nextLabels: ProjectedLabel[] = [];
          const nextBlips: ProjectedBlip[] = [];
          const projScreen = (pos: THREE.Vector3, yOff: number) => {
            projVec.set(pos.x, pos.y + yOff, pos.z).project(camera);
            const visible = projVec.z >= -1 && projVec.z <= 1;
            const sx = (projVec.x * 0.5 + 0.5) * w;
            const sy = (-projVec.y * 0.5 + 0.5) * h;
            const inHudZone = hRect !== null && sx > hudLeft && sy > hudTop;
            return { visible, sx, sy, inHudZone };
          };
          const vecDirForAngle = (pos: THREE.Vector3, ang: number) => {
            const p0 = projScreen(pos, 0);
            const ahead = new THREE.Vector3(pos.x - Math.sin(ang) * 0.45, pos.y, pos.z + Math.cos(ang) * 0.45);
            const p1 = projScreen(ahead, 0);
            const dx = p1.sx - p0.sx;
            const dy = p1.sy - p0.sy;
            const len = Math.hypot(dx, dy);
            return len > 0.01 ? { vx: dx / len, vy: dy / len } : { vx: 0, vy: -1 };
          };
          const pushLabel = (
            id: string,
            pos: THREE.Vector3,
            text: string,
            kind: ProjectedLabel["kind"],
            sub?: string,
            yOff = 0.55
          ) => {
            const { visible, sx, sy, inHudZone } = projScreen(pos, yOff);
            if (visible && !inHudZone && sx > 24 && sx < w - 24 && sy > 54 && sy < h - 78) {
              nextLabels.push({ id, text, sub, kind, x: sx, y: sy, visible: true });
            }
          };

          pushLabel(`star-${curSys}`, planetPositions[curSys], sysDef.starName, "star", sysDef.spectral, sysDef.starSize + 0.35);
          sysDef.bodies.forEach((p) => {
            const pPos = planetPositions[p.name];
            if (pPos) {
              pushLabel(
                `p-${p.name}`,
                pPos,
                p.name.toUpperCase(),
                p.isJumpGate ? "gate" : "planet",
                p.subtitle || (p.moons.length ? `${p.moons.length} MOONS` : undefined),
                p.size + 0.42
              );
            }
            if (ctrl.currentDist < 12.5) {
              p.moons.forEach((m) => {
                const mp = moonPositions[m.name];
                if (mp && mp.distanceTo(ctrl.currentTarget) < 7.5) {
                  pushLabel(`m-${m.name}`, mp, m.name.toUpperCase(), "moon", undefined, m.size + 0.24);
                }
              });
            }
          });

          if (corpseGroup.visible && deathMk) {
            pushLabel("corpse-mk", corpseGroup.position, "CORPSE BEACON", "corpse", deathMk.zone, 0.48);
          }

          if (activeRally && (activeRally.planet || activeRally.zone)) {
            const rSys = inferSystemForPlanet(activeRally.zone) || inferSystemForPlanet(activeRally.planet) || "Stanton";
            if (rSys === curSys) {
              const rAnchor = resolveBodyAnchor(activeRally.planet || "", activeRally.zone || "", planetPositions, moonPositions);
              const rPos = new THREE.Vector3(rAnchor.pos.x + 0.55, 0.44, rAnchor.pos.z - 0.52);
              const { visible, sx, sy, inHudZone } = projScreen(rPos, 0);
              if (visible && !inHudZone && sx > 24 && sx < w - 24 && sy > 54 && sy < h - 78) {
                nextBlips.push({
                  id: "squad-rally-pin",
                  iff: "rally",
                  callsign: `◈ RALLY: ${(activeRally.zone || activeRally.planet).toUpperCase()}`,
                  sub: activeRally.note || `Set by ${activeRally.set_by || "Squad Lead"}`,
                  x: sx,
                  y: sy,
                  vx: 0,
                  vy: -1,
                  locked: false,
                  distressed: false,
                });
              }
              pushLabel(
                "squad-rally-pin",
                rPos,
                `◈ RALLY · ${(activeRally.zone || activeRally.planet).toUpperCase()}`,
                "rally",
                activeRally.note || (activeRally.set_by ? `By ${activeRally.set_by}` : undefined),
                0.35
              );
            }
          }

          const totalTracks = f.length + rcs.length;

          if (ownGroup.visible) {
            const { visible, sx, sy, inHudZone } = projScreen(ownGroup.position, 0);
            if (visible && !inHudZone && sx > 24 && sx < w - 24 && sy > 54 && sy < h - 78) {
              const { vx, vy } = vecDirForAngle(ownGroup.position, ownAngle);
              nextBlips.push({
                id: "own-ship",
                iff: "self",
                callsign: "YOU",
                sub: (sName || s.zone || "Ownship").replace(/\s*\([^)]*\)/g, "").trim(),
                x: sx,
                y: sy,
                vx,
                vy,
                locked: ctrl.focusMode === "self",
                distressed: false,
              });
            }
            pushLabel("own-ship", ownGroup.position, "YOU", "self", undefined, 0.28);
          }

          const crowdedFleet = f.length > 4 && ctrl.currentDist >= 8.5;
          let projectedAllyTags = 0;
          f.forEach((ally) => {
            const ap = allyWorldPos[ally.callsign];
            if (!ap) return;
            const distressed = Boolean(ally.incapacitated || ally.under_fire || ally.status === "DISTRESS");
            const isFocused = curSelAlly?.callsign === ally.callsign && !curSelContact;
            const isClose = ap.distanceTo(ctrl.currentTarget) < 5.5;
            if (crowdedFleet && !distressed && !isFocused && !isClose) return;
            if (f.length > 6 && projectedAllyTags >= 10 && !distressed && !isFocused) return;
            projectedAllyTags += 1;

            const { visible, sx, sy, inHudZone } = projScreen(ap, 0);
            if (visible && !inHudZone && sx > 24 && sx < w - 24 && sy > 54 && sy < h - 78) {
              const { vx, vy } = vecDirForAngle(ap, allyHeadingAngle[ally.callsign] ?? ally.orbit_angle_rad);
              nextBlips.push({
                id: `ally-${ally.callsign}`,
                iff: "party",
                callsign: ally.callsign.toUpperCase(),
                sub: `${ally.ship_name} · ${ally.zone || ally.planet}`,
                x: sx,
                y: sy,
                vx,
                vy,
                locked: isFocused && ctrl.focusMode === "ally",
                distressed,
                ally,
              });
            }
            if (totalTracks <= 8 || isFocused || distressed) {
              pushLabel(`ally-${ally.callsign}`, ap, ally.callsign.toUpperCase(), "party", undefined, 0.28);
            }
          });

          rcs.forEach((rc, idx) => {
            const cp = contactWorldPos[rc.contact_id];
            if (!cp) return;
            const iff = resolveContactIff(rc);
            const isSelected = curSelContact?.contact_id === rc.contact_id;
            const isLocked = Boolean(rc.locked || isSelected);
            const { visible, sx, sy, inHudZone } = projScreen(cp, 0);
            if (visible && !inHudZone && sx > 24 && sx < w - 24 && sy > 54 && sy < h - 78) {
              const { vx, vy } = vecDirForAngle(cp, contactHeadingAngle[rc.contact_id] ?? idx * 1.15);
              nextBlips.push({
                id: `rc-${rc.contact_id}`,
                iff,
                callsign: (rc.callsign || rc.ship_name).toUpperCase(),
                sub: `${rc.ship_name} · ${rc.bearing_clock} · ${Math.round(rc.distance_m)}m`,
                x: sx,
                y: sy,
                vx,
                vy,
                locked: isLocked,
                distressed: iff === "hostile",
                contact: rc,
              });
            }
            if (totalTracks <= 8 || isLocked || iff === "hostile") {
              pushLabel(
                `rc-${rc.contact_id}`,
                cp,
                (rc.callsign || rc.ship_name).toUpperCase(),
                iff,
                undefined,
                0.28
              );
            }
          });

          const estLabelW = (lb: ProjectedLabel) =>
            Math.max(lb.text.length * 7.6, lb.sub ? lb.sub.length * 5.2 : 0, 56);
          for (let pass = 0; pass < 3; pass++) {
            for (let i = 0; i < nextLabels.length; i++) {
              for (let j = i + 1; j < nextLabels.length; j++) {
                const a = nextLabels[i];
                const b = nextLabels[j];
                const minDx = (estLabelW(a) + estLabelW(b)) * 0.5 + 10;
                const minDy = a.sub || b.sub ? 27 : 18;
                if (Math.abs(a.x - b.x) < minDx && Math.abs(a.y - b.y) < minDy) {
                  b.y = Math.min(b.y, a.y - minDy);
                }
              }
            }
          }
          nextLabels.forEach((lb) => {
            if (lb.y < 56) lb.visible = false;
          });
          const visibleLabels = nextLabels.filter((lb) => lb.visible);
          setLabels(visibleLabels);
          setBlips(nextBlips);
          const band =
            ctrl.currentDist < 5.8
              ? "LOCAL GRID"
              : ctrl.currentDist < 13.0
                ? "PLANETARY"
                : ctrl.currentDist < 26.5
                  ? `${curSys.toUpperCase()} SYSTEM`
                  : "DEEP SECTOR";
          setZoomBand(band);
        }
      } else {
        camera.position.lerp(new THREE.Vector3(0, 7.0, 10.6), 0.06);
        camera.lookAt(0, 0, 0);
        if (frameCount % 6 === 0) {
          setLabels([]);
          setBlips([]);
        }

        const updateArc = (arc: THREE.Mesh, pct: number) => {
          const mat = arc.material as THREE.MeshBasicMaterial;
          mat.color.setHex(shieldColor(pct));
          mat.opacity = Math.max(0.12, (pct / 100) * 0.85);
        };

        if (mode === "ally_ship" && curSelAlly) {
          hullGroup.rotation.x = Math.sin(t * 0.55) * 0.08;
          hullGroup.rotation.z = Math.cos(t * 0.42) * 0.1;
          hullGroup.rotation.y = t * 0.16;
          hullMat.color.setHex(
            curSelAlly.incapacitated || curSelAlly.under_fire ? 0xf87171 : 0x6ee7b7
          );
          updateArc(shieldFront, curSelAlly.shield_front_pct ?? curSelAlly.shields_pct);
          updateArc(shieldBack, curSelAlly.shield_back_pct ?? curSelAlly.shields_pct);
          updateArc(shieldLeft, curSelAlly.shield_left_pct ?? curSelAlly.shields_pct);
          updateArc(shieldRight, curSelAlly.shield_right_pct ?? curSelAlly.shields_pct);
        } else {
          hullGroup.rotation.x = THREE.MathUtils.degToRad(s.pitch_deg);
          hullGroup.rotation.z = THREE.MathUtils.degToRad(-s.roll_deg);
          hullGroup.rotation.y = THREE.MathUtils.degToRad(s.yaw_deg * 0.25);
          hullMat.color.setHex(0x5eead4);
          updateArc(shieldFront, s.shields.front);
          updateArc(shieldBack, s.shields.back);
          updateArc(shieldLeft, s.shields.left);
          updateArc(shieldRight, s.shields.right);
        }
      }

      if (!contextLost) {
        renderer.render(scene, camera);
      }
    };

    animate();

    const handleResize = () => {
      if (!container) return;
      const w = container.clientWidth || window.innerWidth;
      const h = container.clientHeight || window.innerHeight;
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h);
    };
    window.addEventListener("resize", handleResize);

    return () => {
      domEl.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      domEl.removeEventListener("wheel", onWheel);
      window.removeEventListener("resize", handleResize);
      cancelAnimationFrame(animId);
      detachContextGuards();
      disposeWebGLResources(scene, renderer);
    };
  }, []);

  const sameShard =
    Boolean(selectedAlly?.shard_id && localShard) && selectedAlly?.shard_id === localShard;
  const diffShard =
    Boolean(selectedAlly?.shard_id && localShard) && selectedAlly?.shard_id !== localShard;
  const alertAllyCount = fleet.filter((a) => a.under_fire || a.incapacitated || a.status === "DISTRESS").length;
  const sortedFleet = [...fleet].sort((a, b) => {
    const aAl = a.under_fire || a.incapacitated || a.status === "DISTRESS" ? 1 : 0;
    const bAl = b.under_fire || b.incapacitated || b.status === "DISTRESS" ? 1 : 0;
    return bAl - aAl;
  });
  const rosterMatches = rosterSearch.trim()
    ? sortedFleet.filter((a) =>
        `${a.callsign} ${a.pilot_name} ${a.ship_name} ${a.planet} ${a.zone} ${a.squad}`
          .toLowerCase()
          .includes(rosterSearch.trim().toLowerCase())
      )
    : sortedFleet;

  return (
    <div className="holo-fullscreen">
      <div ref={mountRef} style={{ width: "100%", height: "100%", cursor: "grab" }} />

      {/* Crisp Futuristic 3D-Projected Screen-Space Hologram Labels */}
      {viewMode === "fleet" && (
        <div className="holo-label-layer">
          {labels.map((lb) => (
            <div
              key={lb.id}
              className={`holo-tag holo-tag-${lb.kind}`}
              style={{ transform: `translate(${lb.x}px, ${lb.y}px) translate(-50%, -100%)` }}
            >
              <span className="holo-tag-title">{lb.text}</span>
              {lb.sub && <span className="holo-tag-sub">{lb.sub}</span>}
            </div>
          ))}
        </div>
      )}

      {/* Authentic F-16 HSD / FCR Color IFF Target Acquisition Blips */}
      {viewMode === "fleet" && (
        <div className="f16-blip-layer">
          {blips.map((bp) => (
            <button
              key={bp.id}
              type="button"
              className={`f16-blip f16-blip-${bp.iff}${bp.locked ? " locked" : ""}`}
              style={{ transform: `translate(${bp.x}px, ${bp.y}px) translate(-50%, -50%)` }}
              title={`${bp.callsign}${bp.sub ? ` — ${bp.sub}` : ""}`}
              onClick={() => {
                if (bp.ally) quickFocusAlly(bp.ally);
                else if (bp.contact) quickFocusContact(bp.contact);
                else if (bp.iff === "self") quickFocusSelf();
              }}
            >
              <svg width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="square" strokeLinejoin="miter" aria-hidden="true">
                {bp.iff !== "self" && (
                  <line x1="11" y1="11" x2={11 + bp.vx * 6.5} y2={11 + bp.vy * 6.5} strokeWidth="1.2" opacity="0.88" />
                )}
                {bp.iff === "self" && (
                  <path d="M11 5.5V16M7 11.5H15M8.8 15.5H13.2" strokeWidth="1.5" />
                )}
                {bp.iff === "party" && (
                  <>
                    <circle cx="11" cy="11" r="4.2" />
                    <circle cx="11" cy="11" r="1.3" fill="currentColor" stroke="none" />
                    {bp.distressed && (
                      <circle cx="11" cy="11" r="7.4" stroke="#f59e0b" strokeWidth="1.2" strokeDasharray="2.2 2" />
                    )}
                  </>
                )}
                {bp.iff === "friendly" && (
                  <>
                    <circle cx="11" cy="11" r="4.2" />
                    <path d="M6.8 11 A4.2 4.2 0 0 1 15.2 11" fill="currentColor" fillOpacity="0.22" stroke="none" />
                    <circle cx="11" cy="11" r="1.2" fill="currentColor" stroke="none" />
                  </>
                )}
                {bp.iff === "hostile" && (
                  <polygon points="11,5.2 16.8,11 11,16.8 5.2,11" fill="currentColor" fillOpacity="0.16" />
                )}
                {bp.iff === "unknown" && (
                  <>
                    <path d="M6.5 16V6.5H15.5V16" />
                    <rect x="9.6" y="9.6" width="2.8" height="2.8" fill="currentColor" stroke="none" />
                  </>
                )}
                {bp.iff === "rally" && (
                  <>
                    <polygon points="11,3.5 18.5,11 11,18.5 3.5,11" fill="currentColor" fillOpacity="0.2" strokeWidth="1.6" />
                    <circle cx="11" cy="11" r="2.1" fill="#fbbf24" stroke="none" />
                  </>
                )}
                {bp.locked && (
                  <path
                    className="f16-td-box"
                    d="M2.2 7V2.2H7M15 2.2H19.8V7M19.8 15V19.8H15M7 19.8H2.2V15"
                    strokeWidth="1.4"
                  />
                )}
              </svg>
            </button>
          ))}
        </div>
      )}

      {/* Multi-System Selector + Adaptive 2..3 vs 20..30 Wingman Scaling + Secondary Buddy Hull View */}
      <div className="holo-top-controls">
        {viewMode === "ally_ship" ? (
          <>
            <button
              className="btn active"
              onClick={() => {
                setViewMode("fleet");
                setFocusLabel(`${activeSystem.toUpperCase()} SYSTEM OVERVIEW`);
              }}
            >
              ← Back to StarMap
            </button>
            <button
              className="btn"
              onClick={() => {
                setViewMode("ship");
                setFocusLabel("OWN SHIP TACTICAL WIREFRAME");
              }}
            >
              Own Ship
            </button>
            {fleet.length <= 4 ? (
              fleet.map((ally) => {
                const isAlert = ally.under_fire || ally.incapacitated || ally.status === "DISTRESS";
                const isSelected = selectedAlly?.callsign === ally.callsign;
                return (
                  <button
                    key={ally.callsign}
                    className={`btn ${isSelected ? "active" : ""} ${isAlert ? "danger" : ""}`}
                    onClick={() => {
                      onSelectAlly(ally);
                      setFocusLabel(`WINGMAN HULL · ${ally.callsign.toUpperCase()} (${ally.ship_name.toUpperCase()})`);
                    }}
                  >
                    <span>{ally.callsign}</span>
                  </button>
                );
              })
            ) : (
              <button
                className={`btn ${rosterOpen ? "active" : ""} ${alertAllyCount > 0 ? "danger" : ""}`}
                onClick={() => setRosterOpen((o) => !o)}
              >
                <Users size={12} /> Switch Buddy ({fleet.length})
              </button>
            )}
            {onOpenParty && (
              <button className="btn" onClick={onOpenParty} title="Open Party & Friend Codes">
                Party ({fleet.length})
              </button>
            )}
          </>
        ) : (
          <>
            {(["Stanton", "Pyro", "Nyx"] as StarSystemKey[]).map((sysKey) => (
              <button
                key={sysKey}
                className={`btn ${viewMode === "fleet" && activeSystem === sysKey ? "active" : ""} ${
                  viewMode === "fleet" && sysKey === "Pyro" && activeSystem === "Pyro" ? "amber" : ""
                }`}
                onClick={() => switchSystemManual(sysKey)}
              >
                {sysKey}
              </button>
            ))}

            <button className="btn" onClick={quickFocusSelf} title="Zoom to Your Live Ship Grid">
              <Crosshair size={12} /> My Grid
            </button>
            <button className={`btn ${viewMode === "ship" ? "active" : ""}`} onClick={() => setViewMode("ship")}>
              Own Ship
            </button>
            {onOpenParty && (
              <button className="btn active" onClick={onOpenParty} title="Open Party & Friend Codes">
                <Users size={12} /> Party{fleet.length > 0 ? ` (${fleet.length})` : ""}
              </button>
            )}
            {lastDeath && (
              <button
                className="btn danger"
                onClick={() => {
                  const dSys = inferSystemForPlanet(lastDeath.planet) || "Stanton";
                  setViewMode("fleet");
                  setActiveSystem(dSys);
                  camCtrlRef.current.focusMode = "corpse";
                  camCtrlRef.current.focusKey = lastDeath.planet;
                  camCtrlRef.current.desiredDist = 5.2;
                  setFocusLabel(`CORPSE BEACON · ${lastDeath.zone.toUpperCase()}`);
                }}
                title={`Jump camera to corpse marker at ${lastDeath.zone}`}
              >
                <Skull size={12} /> Corpse
              </button>
            )}
            {viewMode === "fleet" &&
              fleet.length <= 3 &&
              fleet.map((ally) => {
                const isAlert = ally.under_fire || ally.incapacitated || ally.status === "DISTRESS";
                const isSelected = selectedAlly?.callsign === ally.callsign;
                return (
                  <button
                    key={ally.callsign}
                    className={`btn ${isSelected ? "active" : ""} ${isAlert ? "danger" : ""}`}
                    onClick={() => quickFocusAlly(ally)}
                    title={`Snap hologram to ${ally.callsign} (${ally.ship_name})`}
                  >
                    <span>{ally.callsign}</span>
                    <span style={{ opacity: 0.65, fontSize: 9.5 }}>{ally.planet}</span>
                  </button>
                );
              })}
            {viewMode === "fleet" && fleet.length > 3 && (
              <button
                className={`btn ${rosterOpen ? "active" : ""} ${alertAllyCount > 0 ? "danger" : ""}`}
                onClick={() => setRosterOpen((o) => !o)}
                title="Browse & filter large 20-30 pilot fleet roster"
              >
                <Users size={12} /> Wingmen ({fleet.length})
                {alertAllyCount > 0 ? ` · ${alertAllyCount} ALERT` : ""}
              </button>
            )}
          </>
        )}
      </div>

      {/* Collapsible Searchable Fleet Roster Popover for 4-36 Pilot Scaling */}
      {rosterOpen && fleet.length > 0 && (
        <div className="holo-roster-popover hud-glass-card">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, marginBottom: 8 }}>
            <span style={{ fontSize: 10, fontWeight: 700, letterSpacing: "0.14em", color: "var(--teal-bright)" }}>
              WING ROSTER · {fleet.length} SYNCED
            </span>
            <button className="btn icon-only" onClick={() => setRosterOpen(false)} title="Close Roster">
              <X size={11} />
            </button>
          </div>
          <input
            className="text-input"
            style={{ marginBottom: 8, padding: "5px 9px", fontSize: 11 }}
            value={rosterSearch}
            onChange={(e) => setRosterSearch(e.target.value)}
            placeholder="Filter callsign, ship, planet..."
          />
          <div className="holo-roster-scroll">
            {rosterMatches.map((ally) => {
              const isAlert = ally.under_fire || ally.incapacitated || ally.status === "DISTRESS";
              const isSelected = selectedAlly?.callsign === ally.callsign;
              return (
                <div
                  key={ally.callsign}
                  style={{
                    padding: "6px 8px",
                    borderRadius: 10,
                    background: isAlert
                      ? "rgba(54, 12, 16, 0.58)"
                      : isSelected
                        ? "rgba(13, 148, 136, 0.22)"
                        : "rgba(4, 18, 24, 0.45)",
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    gap: 6,
                  }}
                >
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div style={{ fontSize: 11, fontWeight: 700, color: isAlert ? "#fca5a5" : "#5eead4", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                      {ally.callsign} <span style={{ color: "#ecfeff", fontWeight: 500 }}>· {ally.ship_name}</span>
                    </div>
                    <div style={{ fontSize: 9.5, color: "var(--text-muted)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                      {ally.zone} ({ally.planet}) · SHD {Number(ally.shields_pct ?? 100).toFixed(0)}% · HULL {Number(ally.hull_pct ?? 100).toFixed(0)}%
                    </div>
                  </div>
                  <div style={{ display: "flex", gap: 4, flexShrink: 0 }}>
                    <button
                      className="btn"
                      style={{ fontSize: 9.5, padding: "3px 7px" }}
                      onClick={() => {
                        quickFocusAlly(ally);
                        setRosterOpen(false);
                      }}
                    >
                      Focus
                    </button>
                    <button
                      className="btn active"
                      style={{ fontSize: 9.5, padding: "3px 7px" }}
                      onClick={() => {
                        onSelectAlly(ally);
                        setViewMode("ally_ship");
                        setFocusLabel(`WINGMAN HULL · ${ally.callsign.toUpperCase()} (${ally.ship_name.toUpperCase()})`);
                        setRosterOpen(false);
                      }}
                    >
                      Ship
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Minimalist plasma tactical telemetry + focus, Quantum Route & zoom controls */}
      <div className="holo-bottom-hud" ref={hudRef}>
        <div className="hud-glass-card">
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
            <div>
              <div style={{ fontSize: 9, color: "var(--teal-dim)", letterSpacing: "0.14em", textTransform: "uppercase" }}>
                {viewMode === "ship"
                  ? "OWN VESSEL · HULL TELEMETRY"
                  : viewMode === "ally_ship"
                    ? "WINGMAN HULL · TACTICAL VIEW"
                    : `SCALE · ${zoomBand}`}
              </div>
              <div style={{ fontSize: 11, fontWeight: 600, color: "var(--teal-bright)", marginTop: 2 }}>
                {viewMode === "ship"
                  ? `${(shipName || "No Active Vessel").toUpperCase()} · ${(ship.zone || ship.planet || "Space").toUpperCase()}`
                  : viewMode === "ally_ship"
                    ? `${(selectedAlly?.callsign || "WINGMAN").toUpperCase()} · ${(selectedAlly?.ship_name || "No Buddy Selected").toUpperCase()}`
                    : focusLabel}
              </div>
            </div>
            {viewMode === "fleet" ? (
              <div style={{ display: "flex", gap: 4 }}>
                <button className="btn icon-only" onClick={() => quickZoom(0.62)} title="Zoom In">
                  <Plus size={12} />
                </button>
                <button className="btn icon-only" onClick={() => quickZoom(1.58)} title="Zoom Out">
                  <Minus size={12} />
                </button>
                <button className="btn icon-only" onClick={quickReset} title="Reset System Overview">
                  <RotateCcw size={12} />
                </button>
              </div>
            ) : (
              <button
                className="btn"
                style={{ fontSize: 10, padding: "4px 8px" }}
                onClick={() => {
                  setViewMode("fleet");
                  setFocusLabel(`${activeSystem.toUpperCase()} SYSTEM OVERVIEW`);
                }}
              >
                StarMap
              </button>
            )}
          </div>
          {viewMode === "fleet" && (
            <div className="f16-iff-legend">
              <div style={{ display: "flex", alignItems: "center", gap: 7, flexWrap: "wrap" }}>
                <span style={{ color: "#22c55e" }}>○ PTY</span>
                <span style={{ color: "#38bdf8" }}>◠ FRD</span>
                <span style={{ color: "#ef4444" }}>◇ HST</span>
                <span style={{ color: "#facc15" }}>⊓ UNK</span>
              </div>
              <button
                className={`btn ${(ship.radar_contacts?.length ?? 0) > 0 ? "active" : ""}`}
                style={{ fontSize: 8.5, padding: "2px 6px" }}
                disabled={iffDemoBusy}
                onClick={() => triggerIffDemo((ship.radar_contacts?.length ?? 0) === 0)}
                title="Toggle simulated F-16 HSD / FCR contacts (Hostile, Friendly, Unknown)"
              >
                {(ship.radar_contacts?.length ?? 0) > 0 ? `IFF (${ship.radar_contacts?.length})` : "IFF Sim"}
              </button>
            </div>
          )}
        </div>

        {viewMode === "ally_ship" && selectedAlly && (
          <div className="hud-glass-card">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
              <span style={{ fontSize: 9.5, color: selectedAlly.under_fire || selectedAlly.incapacitated ? "#fca5a5" : "var(--teal-dim)", letterSpacing: "0.12em", textTransform: "uppercase", fontWeight: 700 }}>
                {selectedAlly.pilot_name || selectedAlly.callsign} · {selectedAlly.ship_class || "Ship"} · {selectedAlly.status}
              </span>
              {sameShard && <span style={{ fontSize: 8.5, fontWeight: 700, color: "#6ee7b7" }}>● SAME SHARD</span>}
              {diffShard && <span style={{ fontSize: 8.5, fontWeight: 700, color: "#fbbf24" }}>▲ SHARD DIFF</span>}
            </div>
            <div style={{ fontWeight: 700, color: "#ecfeff", marginTop: 3 }}>
              {selectedAlly.callsign} — {selectedAlly.ship_name}
            </div>
            <div style={{ fontSize: 10.5, color: "var(--text-muted)", marginTop: 2 }}>
              {selectedAlly.zone} ({selectedAlly.planet})
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6, marginTop: 8, fontSize: 10.5 }}>
              <div>
                <div style={{ fontSize: 9, color: "var(--teal-dim)", textTransform: "uppercase" }}>Shields (F/B/L/R)</div>
                <div style={{ fontWeight: 600, color: "#5eead4" }}>
                  {Number(selectedAlly.shields_pct ?? 100).toFixed(0)}% ({Number(selectedAlly.shield_front_pct ?? selectedAlly.shields_pct ?? 100).toFixed(0)}/{Number(selectedAlly.shield_back_pct ?? selectedAlly.shields_pct ?? 100).toFixed(0)}/{Number(selectedAlly.shield_left_pct ?? selectedAlly.shields_pct ?? 100).toFixed(0)}/{Number(selectedAlly.shield_right_pct ?? selectedAlly.shields_pct ?? 100).toFixed(0)})
                </div>
              </div>
              <div>
                <div style={{ fontSize: 9, color: "var(--teal-dim)", textTransform: "uppercase" }}>Hull / Pilot HP</div>
                <div style={{ fontWeight: 600, color: "#ecfeff" }}>
                  {Number(selectedAlly.hull_pct ?? 100).toFixed(0)}% Hull · {Number(selectedAlly.health_pct ?? 100).toFixed(0)}% HP
                </div>
              </div>
            </div>
            <div style={{ marginTop: 7, fontSize: 10.5, lineHeight: 1.38 }}>
              <div>
                <span style={{ color: "var(--teal-dim)" }}>Guns: </span>
                <span style={{ color: "#ecfeff" }}>{selectedAlly.weapons_summary || "No weapon fit synced"}</span>
              </div>
              <div style={{ marginTop: 3 }}>
                <span style={{ color: "var(--teal-dim)" }}>Missiles: </span>
                <span style={{ color: "#99f6e4" }}>
                  {(selectedAlly.missiles_max ?? 0) > 0
                    ? `${selectedAlly.missiles_remaining ?? 0}/${selectedAlly.missiles_max} · ${selectedAlly.missiles_summary || "Ready"}`
                    : selectedAlly.missiles_summary || "None"}
                </span>
              </div>
              <div style={{ marginTop: 3, fontSize: 9.5, color: "var(--text-muted)" }}>
                Shields: {selectedAlly.shields_summary || "Standard"} · Pwr: {selectedAlly.power_summary || "BALANCED"} · Src:{" "}
                <strong style={{ color: "#cbd5e1" }}>{(selectedAlly.telemetry_authority || "relay").toUpperCase()}</strong>
              </div>
            </div>
            <div style={{ display: "flex", gap: 6, marginTop: 8, flexWrap: "wrap" }}>
              {onInspectAllyInShipyard && selectedAlly.ship_name && !selectedAlly.ship_name.toLowerCase().includes("unknown") && (
                <button
                  className="btn active"
                  style={{ fontSize: 10, padding: "4px 8px" }}
                  onClick={() => onInspectAllyInShipyard(selectedAlly.ship_name)}
                >
                  Open Hull in 3D Shipyard
                </button>
              )}
              {onRequestRouteToAlly && (
                <button
                  className="btn"
                  style={{ fontSize: 10, padding: "4px 8px" }}
                  onClick={() => onRequestRouteToAlly(selectedAlly)}
                >
                  <Navigation size={11} /> Plot Route
                </button>
              )}
            </div>
          </div>
        )}

        {activeLocation && viewMode === "fleet" && (
          <div className="hud-glass-card">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: 8 }}>
              <div>
                <div
                  style={{
                    fontSize: 9,
                    color: "#67e8f9",
                    letterSpacing: "0.14em",
                    textTransform: "uppercase",
                    display: "flex",
                    alignItems: "center",
                    gap: 4,
                  }}
                >
                  <MapPin size={10} /> {activeLocation.kind.replace(/_/g, " ")} · {activeLocation.star_system}
                </div>
                <div style={{ fontSize: 12, fontWeight: 700, color: "#ecfeff", marginTop: 2 }}>
                  {activeLocation.name}
                </div>
              </div>
              <button className="btn icon-only" onClick={() => setActiveLocation(null)} title="Dismiss Location Card">
                <X size={11} />
              </button>
            </div>
            <div style={{ fontSize: 10, color: "var(--text-muted)", marginTop: 3 }}>
              {activeLocation.parent_body && activeLocation.parent_body !== activeLocation.name
                ? `${activeLocation.parent_body} · `
                : ""}
              Pads: {activeLocation.pad_sizes || "Standard"}
            </div>
            {activeLocation.services?.length > 0 && (
              <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 5 }}>
                {activeLocation.services.slice(0, 5).map((svc) => (
                  <span key={svc} className="holo-service-chip">
                    {svc}
                  </span>
                ))}
              </div>
            )}
            <div style={{ fontSize: 10.5, color: "#cbd5e1", marginTop: 5, lineHeight: 1.35 }}>
              {activeLocation.summary}
            </div>
            {onSetRallyPin && (
              <div style={{ marginTop: 7, display: "flex", gap: 6 }}>
                <button
                  className="btn active"
                  style={{ fontSize: 9.5, padding: "3px 9px" }}
                  onClick={() => void onSetRallyPin(activeLocation.parent_body || activeLocation.name, activeLocation.name)}
                >
                  ◈ Pin Squad Rally
                </button>
              </div>
            )}
          </div>
        )}

        {rallyPin && viewMode === "fleet" && (
          <div className="hud-glass-card" style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
            <div>
              <div style={{ fontSize: 9, color: "#fbbf24", letterSpacing: "0.14em", fontWeight: 700 }}>
                ◈ SQUAD RALLY PIN {rallyPin.set_by ? `· BY ${rallyPin.set_by.toUpperCase()}` : ""}
              </div>
              <div style={{ fontSize: 11, fontWeight: 600, color: "#ecfeff", marginTop: 2 }}>
                {rallyPin.zone || rallyPin.planet}
                {rallyPin.zone && rallyPin.planet && rallyPin.zone !== rallyPin.planet ? ` (${rallyPin.planet})` : ""}
                {rallyPin.note ? ` · ${rallyPin.note}` : ""}
              </div>
            </div>
            {onClearRallyPin && (
              <button className="btn icon-only" onClick={() => void onClearRallyPin()} title="Clear Squad Rally Pin">
                <X size={11} />
              </button>
            )}
          </div>
        )}

        {activeRoute && viewMode === "fleet" && (
          <div className="hud-glass-card" style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
            <div>
              <div
                style={{
                  fontSize: 9,
                  color: activeRoute.fuel_ok ? "#5eead4" : "#fbbf24",
                  letterSpacing: "0.14em",
                  textTransform: "uppercase",
                  display: "flex",
                  alignItems: "center",
                  gap: 5,
                }}
              >
                <Navigation size={10} /> QUANTUM ROUTE {activeRoute.via_jump_point ? "· VIA JUMP GATE" : ""}
              </div>
              <div style={{ fontSize: 11, fontWeight: 600, color: "#ecfeff", marginTop: 2 }}>
                {activeRoute.from_node} → {activeRoute.to_node} · {activeRoute.distance_gm} Gm ({activeRoute.eta_label})
              </div>
            </div>
            <button className="btn icon-only" onClick={() => setActiveRoute(null)} title="Clear Plotted Route">
              <X size={11} />
            </button>
          </div>
        )}

        {selectedContact && viewMode === "fleet" ? (
          (() => {
            const iff = resolveContactIff(selectedContact);
            const colHex = iff === "hostile" ? "#ef4444" : iff === "friendly" ? "#38bdf8" : "#facc15";
            return (
              <div className="hud-glass-card">
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                  <span style={{ fontSize: 9.5, color: colHex, letterSpacing: "0.14em", textTransform: "uppercase", fontWeight: 700 }}>
                    F-16 FCR · {iff.toUpperCase()}
                    {selectedContact.locked ? " · TD LOCKED" : ""}
                  </span>
                  <button className="btn icon-only" onClick={() => setSelectedContact(null)} title="Unlock FCR Track">
                    <X size={11} />
                  </button>
                </div>
                <div style={{ fontWeight: 700, color: colHex, marginTop: 3 }}>
                  {(selectedContact.callsign || selectedContact.contact_id).toUpperCase()} — {selectedContact.ship_name}
                </div>
                <div style={{ fontSize: 10.5, color: "var(--text-muted)", marginTop: 3 }}>
                  {selectedContact.zone || selectedContact.planet || "Deep Space"} · {selectedContact.bearing_clock} ·{" "}
                  {selectedContact.distance_m > 0 ? `${(selectedContact.distance_m / 1000).toFixed(1)} km` : "Last Known"} ·{" "}
                  {Number(selectedContact.speed_mps ?? 0).toFixed(0)} m/s
                </div>
                <div style={{ fontSize: 9.5, color: "#94a3b8", marginTop: 4 }}>
                  Authority: <strong style={{ color: "#cbd5e1" }}>{(selectedContact.telemetry_authority || "simulator").toUpperCase()}</strong>
                </div>
              </div>
            );
          })()
        ) : (
          selectedAlly &&
          viewMode === "fleet" && (
            <div className="hud-glass-card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                <span style={{ fontSize: 9.5, color: selectedAlly.under_fire || selectedAlly.incapacitated ? "#fbbf24" : "#22c55e", letterSpacing: "0.14em", textTransform: "uppercase" }}>
                  PARTY · {selectedAlly.squad} · {selectedAlly.status}
                </span>
                {sameShard && (
                  <span style={{ fontSize: 8.5, fontWeight: 700, color: "#6ee7b7", letterSpacing: "0.08em" }}>
                    ● SAME SHARD
                  </span>
                )}
                {diffShard && (
                  <span style={{ fontSize: 8.5, fontWeight: 700, color: "#fbbf24", letterSpacing: "0.08em" }}>
                    ▲ SHARD MISMATCH
                  </span>
                )}
              </div>
              <div style={{ fontWeight: 600, color: "#4ade80", marginTop: 3 }}>
                {selectedAlly.callsign} — {selectedAlly.ship_name}
              </div>
              <div style={{ fontSize: 10.5, color: "var(--text-muted)", marginTop: 3 }}>
                {selectedAlly.zone} · SHD {Number(selectedAlly.shields_pct ?? 0).toFixed(0)}% · HULL {Number(selectedAlly.hull_pct ?? 0).toFixed(0)}% · HP {Number(selectedAlly.health_pct ?? 100).toFixed(0)}%
              </div>
              {fleet.length <= 4 && (selectedAlly.weapons_summary || (selectedAlly.missiles_max ?? 0) > 0) && (
                <div style={{ fontSize: 10, color: "#ccfbf1", marginTop: 3, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                  {selectedAlly.weapons_summary || ""}
                  {(selectedAlly.missiles_max ?? 0) > 0 ? ` · Msl ${selectedAlly.missiles_remaining ?? 0}/${selectedAlly.missiles_max}` : ""}
                </div>
              )}
              <div style={{ marginTop: 6, display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button
                  className="btn active"
                  style={{ fontSize: 10, padding: "4px 8px" }}
                  onClick={() => {
                    setSelectedContact(null);
                    setViewMode("ally_ship");
                    setRosterOpen(false);
                    setFocusLabel(`WINGMAN HULL · ${selectedAlly.callsign.toUpperCase()} (${selectedAlly.ship_name.toUpperCase()})`);
                  }}
                >
                  Inspect Ship
                </button>
                {onRequestRouteToAlly && (
                  <button
                    className="btn"
                    style={{ fontSize: 10, padding: "4px 8px" }}
                    onClick={() => onRequestRouteToAlly(selectedAlly)}
                  >
                    <Navigation size={11} /> Route to {selectedAlly.callsign}
                  </button>
                )}
              </div>
            </div>
          )
        )}

        <div
          className={`hud-glass-card${onOpenPower ? " interactive" : ""}`}
          onClick={() => onOpenPower?.()}
          style={{ cursor: onOpenPower ? "pointer" : "default" }}
          title={onOpenPower ? "Click to open Ship Power & Engineering MFD" : undefined}
        >
          <div className="metric-row">
            <div className="metric">
              <span className="metric-label">Mode / Pwr</span>
              <span className="metric-val">
                {ship.master_mode} ·{" "}
                {ship.power_state
                  ? ship.power_state.master_on
                    ? `W${ship.power_state.weapons_pct}/T${ship.power_state.thrusters_pct}/S${ship.power_state.shields_pct}`
                    : "OFFLINE"
                  : (ship.power_allocation || "BAL").slice(0, 3)}
              </span>
            </div>
            <div className="metric">
              <span className="metric-label">Speed</span>
              <span className="metric-val">{Number(ship.speed_mps ?? 0).toFixed(0)} m/s</span>
            </div>
            <div className="metric">
              <span className="metric-label">H2 / QT</span>
              <span className="metric-val">
                {Number(ship.hydrogen_fuel_pct ?? 0).toFixed(0)}% / {Number(ship.quantum_fuel_pct ?? 0).toFixed(0)}%
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
