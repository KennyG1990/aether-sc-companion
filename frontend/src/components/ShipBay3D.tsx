import React, { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import {
  AlertTriangle,
  Bell,
  BookmarkCheck,
  Check,
  ChevronDown,
  Clock,
  MapPin,
  Navigation,
  RefreshCw,
  RotateCcw,
  ShoppingBag,
  Sparkles,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import {
  attachWebGLContextGuards,
  createSafeWebGLRenderer,
  disposeObject3D,
  disposeWebGLResources,
  safeFetchJson,
} from "../utils/webglSafe";
import {
  HangarShipEntry,
  HoloRouteDescriptor,
  ShipComponentItem,
  ShipHardpointSlot,
  ShipSpecData,
  ShipTelemetry,
  ShipyardCommand,
  ShoppingListItem,
  VehicleCatalogEntry,
} from "../types";

interface ShipBay3DProps {
  shipTelemetry: ShipTelemetry;
  configuredShipName?: string;
  shipyardCommand: ShipyardCommand | null;
  onPlotRouteOnHolo: (route: HoloRouteDescriptor) => void;
  onAnnounce?: (meta: string) => void;
}

interface ProjectedCallout {
  groupId: string;
  slot: ShipHardpointSlot;
  sx: number;
  sy: number;
  boxX: number;
  boxY: number;
  side: "left" | "right";
  visible: boolean;
  dropdownMaxH?: number;
}

interface PlanetUpgradeRank {
  planet: string;
  is_current_planet: boolean;
  upgrade_count: number;
  shops: string[];
}

function fmtAuec(n: number): string {
  if (!n || n <= 0) return "Loot / Unlisted";
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M aUEC`;
  if (n >= 1000) return `${(n / 1000).toFixed(1)}k aUEC`;
  return `${n} aUEC`;
}

function primaryMetricText(comp: ShipComponentItem | null | undefined): string {
  if (!comp) return "Empty";
  const s = (comp.stats || {}) as Partial<ShipComponentItem["stats"]>;
  const grade = comp.grade || "C";
  const size = Number(comp.size ?? 1);
  switch (comp.category) {
    case "WeaponGun": {
      const spd = Math.round(Number(s.projectile_speed ?? 0));
      return `${Math.round(Number(s.burst_dps ?? 0))} DPS · α ${Math.round(Number(s.alpha_damage ?? 0))}${spd > 0 ? ` · ${spd}m/s` : ""}`;
    }
    case "Shield":
      return `${Math.round(Number(s.shield_hp ?? 0)).toLocaleString()} HP · ${Math.round(Number(s.shield_regen ?? 0))}/s`;
    case "QuantumDrive":
      return `${Math.round(Number(s.qt_speed_mms ?? 0))} Mm/s · ${Number(s.qt_spool_s ?? 0).toFixed(1)}s spool`;
    case "PowerPlant":
      return `Gen ${Number(s.power_gen ?? 0)} · Gr ${grade}`;
    case "Cooler":
      return `Cool ${Number(s.cooling_gen ?? 0)} · Gr ${grade}`;
    case "Missile":
      return `${Math.round(Number(s.missile_damage ?? 0))} dmg · ${s.missile_signal || "IR"}`;
    case "WeaponMining":
    case "SalvageModifier":
      return `${Math.round(Number(s.mining_power ?? 0))} pwr · ${Math.round(Number(s.mining_range_m ?? 0))}m`;
    case "Radar":
      return `${Math.round(Number(s.range_m ?? 0))}m · Gr ${grade}`;
    case "JumpDrive":
      return `Gr ${grade} Jump · S${size}`;
    default:
      return `S${size} · Gr ${grade}`;
  }
}

function deltaBadgeText(cand: ShipComponentItem, eq: ShipComponentItem | null | undefined): { text: string; pos: boolean } | null {
  if (!cand || !eq) return null;
  if (cand.name === eq.name) return { text: "EQUIPPED", pos: true };
  if (cand.category !== eq.category) return null;
  const cs = (cand.stats || {}) as Partial<ShipComponentItem["stats"]>;
  const es = (eq.stats || {}) as Partial<ShipComponentItem["stats"]>;
  let diff = 0;
  let suffix = "";
  if (cand.category === "WeaponGun") {
    diff = Math.round(Number(cs.burst_dps ?? 0) - Number(es.burst_dps ?? 0));
    suffix = " DPS";
  } else if (cand.category === "Shield") {
    diff = Math.round(Number(cs.shield_hp ?? 0) - Number(es.shield_hp ?? 0));
    suffix = " HP";
  } else if (cand.category === "QuantumDrive") {
    diff = Math.round(Number(cs.qt_speed_mms ?? 0) - Number(es.qt_speed_mms ?? 0));
    suffix = " Mm/s";
  } else if (cand.category === "PowerPlant") {
    diff = Math.round(Number(cs.power_gen ?? 0) - Number(es.power_gen ?? 0));
    suffix = " PW";
  } else if (cand.category === "Cooler") {
    diff = Math.round(Number(cs.cooling_gen ?? 0) - Number(es.cooling_gen ?? 0));
    suffix = " CL";
  } else if (cand.category === "Missile") {
    diff = Math.round(Number(cs.missile_damage ?? 0) - Number(es.missile_damage ?? 0));
    suffix = " DMG";
  }
  if (!Number.isFinite(diff) || diff === 0) return null;
  return { text: `${diff > 0 ? "+" : ""}${diff.toLocaleString()}${suffix}`, pos: diff > 0 };
}

function buildProceduralShipGroup(archetype: string): THREE.Group {
  const g = new THREE.Group();
  const wireMat = new THREE.MeshBasicMaterial({
    color: 0x5eead4,
    wireframe: true,
    transparent: true,
    opacity: 0.72,
    blending: THREE.AdditiveBlending,
  });
  const coreMat = new THREE.MeshBasicMaterial({
    color: 0x0d9488,
    transparent: true,
    opacity: 0.16,
    side: THREE.DoubleSide,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });
  const rimMat = new THREE.LineBasicMaterial({
    color: 0x99f6e4,
    transparent: true,
    opacity: 0.52,
    blending: THREE.AdditiveBlending,
  });

  const addPart = (geo: THREE.BufferGeometry, pos: [number, number, number], rot?: [number, number, number]) => {
    const w = new THREE.Mesh(geo, wireMat);
    const c = new THREE.Mesh(geo, coreMat);
    w.position.set(...pos);
    c.position.set(...pos);
    if (rot) {
      w.rotation.set(...rot);
      c.rotation.set(...rot);
    }
    g.add(w, c);
  };

  if (archetype === "delta_wedge") {
    // RSI Zeus Mk II / Polaris / Spirit flat horizontal arrow-delta silhouette
    const shape = new THREE.Shape();
    shape.moveTo(0, 2.75);
    shape.lineTo(2.35, -1.65);
    shape.lineTo(0.85, -1.85);
    shape.lineTo(0.45, -1.55);
    shape.lineTo(-0.45, -1.55);
    shape.lineTo(-0.85, -1.85);
    shape.lineTo(-2.35, -1.65);
    shape.closePath();
    const wedgeGeo = new THREE.ExtrudeGeometry(shape, {
      depth: 0.32,
      bevelEnabled: true,
      bevelThickness: 0.08,
      bevelSize: 0.08,
      bevelSegments: 1,
    });
    wedgeGeo.rotateX(Math.PI / 2);
    wedgeGeo.translate(0, 0.16, 0);
    addPart(wedgeGeo, [0, 0, 0]);
    addPart(new THREE.BoxGeometry(0.92, 0.28, 2.2), [0, 0.26, -0.35]);
    addPart(new THREE.BoxGeometry(0.46, 0.26, 1.45), [-1.08, 0.08, -1.22]);
    addPart(new THREE.BoxGeometry(0.46, 0.26, 1.45), [1.08, 0.08, -1.22]);
  } else if (archetype === "twin_boom") {
    // Drake Cutlass / Vanguard twin-boom + stubby rear fuselage
    addPart(new THREE.BoxGeometry(1.2, 0.72, 3.6), [0, 0.08, -0.2]);
    addPart(new THREE.BoxGeometry(0.46, 0.44, 2.4), [-1.55, 0, 1.05]);
    addPart(new THREE.BoxGeometry(0.46, 0.44, 2.4), [1.55, 0, 1.05]);
    addPart(new THREE.BoxGeometry(3.8, 0.14, 1.15), [0, -0.02, -0.35]);
    addPart(new THREE.BoxGeometry(0.65, 0.65, 1.5), [-1.4, 0.25, -1.55]);
    addPart(new THREE.BoxGeometry(0.65, 0.65, 1.5), [1.4, 0.25, -1.55]);
  } else if (archetype === "asym_corsair") {
    // Drake Corsair folding asymmetrical wings + long spine
    addPart(new THREE.BoxGeometry(0.95, 0.75, 4.8), [0, 0.06, 0.1]);
    addPart(new THREE.BoxGeometry(2.8, 0.14, 1.45), [-1.75, 0.32, -0.3], [0, 0, 0.28]);
    addPart(new THREE.BoxGeometry(2.1, 0.14, 1.35), [1.4, -0.2, -0.45], [0, 0, -0.34]);
    addPart(new THREE.BoxGeometry(0.55, 0.55, 1.8), [0, 0.2, 2.0]);
  } else if (archetype === "heavy_corvette") {
    // Constellation / Carrack / heavy nacelle corvette
    addPart(new THREE.BoxGeometry(1.15, 0.78, 5.2), [0, 0.05, 0.1]);
    addPart(new THREE.CylinderGeometry(0.32, 0.38, 2.4, 12), [-1.45, 0.45, -1.1], [Math.PI / 2, 0, 0]);
    addPart(new THREE.CylinderGeometry(0.32, 0.38, 2.4, 12), [1.45, 0.45, -1.1], [Math.PI / 2, 0, 0]);
    addPart(new THREE.CylinderGeometry(0.32, 0.38, 2.4, 12), [-1.45, -0.45, -1.1], [Math.PI / 2, 0, 0]);
    addPart(new THREE.CylinderGeometry(0.32, 0.38, 2.4, 12), [1.45, -0.45, -1.1], [Math.PI / 2, 0, 0]);
    addPart(new THREE.ConeGeometry(0.7, 1.4, 6), [0, 0.05, 3.0], [Math.PI / 2, 0, 0]);
  } else if (archetype === "industrial_hauler") {
    // Prospector / C2 / Hull industrial hull + twin pods
    addPart(new THREE.CylinderGeometry(0.75, 0.85, 3.8, 12), [0, 0.15, 0.1], [Math.PI / 2, 0, 0]);
    addPart(new THREE.BoxGeometry(0.75, 0.7, 2.5), [-1.2, -0.15, -0.4]);
    addPart(new THREE.BoxGeometry(0.75, 0.7, 2.5), [1.2, -0.15, -0.4]);
  } else {
    // Sleek Delta Fighter (Gladius, Arrow, Titan)
    addPart(new THREE.ConeGeometry(0.72, 4.4, 6), [0, 0.04, 0.35], [Math.PI / 2, 0, 0]);
    addPart(new THREE.BoxGeometry(4.4, 0.12, 1.35), [0, -0.02, -0.5]);
    addPart(new THREE.BoxGeometry(1.1, 0.85, 0.16), [0, 0.48, -1.75]);
  }

  // Subtle keel spline outline
  const axisGeo = new THREE.BufferGeometry().setFromPoints([
    new THREE.Vector3(0, 0, 3.1),
    new THREE.Vector3(0, 0, -2.9),
  ]);
  g.add(new THREE.Line(axisGeo, rimMat));
  return g;
}

interface CalloutGlassDropdownProps {
  slot: ShipHardpointSlot;
  side: "left" | "right";
  items: ShipComponentItem[];
  loading: boolean;
  planetFilter: string;
  showAllPlanets: boolean;
  selectedCompName: string;
  onShowAllPlanets: () => void;
  onSwap: (comp: ShipComponentItem) => void;
  onOwned: (comp: ShipComponentItem) => void;
  onAddToCart: (comp: ShipComponentItem) => void;
  onHoverChange: (hovering: boolean) => void;
  maxScrollHeight?: number;
}

const CalloutGlassDropdown: React.FC<CalloutGlassDropdownProps> = ({
  slot,
  side,
  items,
  loading,
  planetFilter,
  showAllPlanets,
  selectedCompName,
  onShowAllPlanets,
  onSwap,
  onOwned,
  onAddToCart,
  onHoverChange,
  maxScrollHeight,
}) => {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const thumbRef = useRef<HTMLDivElement | null>(null);
  const physicsRef = useRef({ current: 0, target: 0, raf: 0 });

  const updateThumb = (el: HTMLDivElement | null) => {
    const thumb = thumbRef.current;
    if (!el || !thumb) return;
    const maxScroll = Math.max(0, el.scrollHeight - el.clientHeight);
    if (maxScroll <= 3) {
      thumb.style.opacity = "0";
      return;
    }
    const trackH = Math.max(36, el.clientHeight - 36);
    const thumbH = Math.max(20, Math.min(54, (el.clientHeight / Math.max(1, el.scrollHeight)) * trackH));
    const ratio = Math.min(1, Math.max(0, el.scrollTop / maxScroll));
    const offsetY = ratio * (trackH - thumbH);
    thumb.style.height = `${thumbH}px`;
    thumb.style.transform = `translateY(${offsetY}px)`;
    thumb.style.opacity = "0.82";
  };

  useEffect(() => {
    const el = scrollRef.current;
    const p = physicsRef.current;
    if (p.raf) {
      cancelAnimationFrame(p.raf);
      p.raf = 0;
    }
    p.current = 0;
    p.target = 0;
    if (el) el.scrollTop = 0;
    const id = requestAnimationFrame(() => updateThumb(scrollRef.current));
    return () => cancelAnimationFrame(id);
  }, [slot.group_id, items.length, loading]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;

    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const maxScroll = Math.max(0, el.scrollHeight - el.clientHeight);
      if (maxScroll <= 0) return;

      const rawDelta =
        e.deltaMode === 1
          ? e.deltaY * 26
          : e.deltaMode === 2
          ? e.deltaY * 140
          : e.deltaY * 0.78;
      const p = physicsRef.current;
      if (p.raf === 0) {
        p.current = el.scrollTop;
        p.target = el.scrollTop;
      }
      p.target = Math.max(0, Math.min(maxScroll, p.target + rawDelta));

      if (!p.raf) {
        const step = () => {
          const diff = p.target - p.current;
          p.current += diff * 0.14;
          el.scrollTop = p.current;
          updateThumb(el);
          if (Math.abs(diff) > 0.35) {
            p.raf = requestAnimationFrame(step);
          } else {
            p.current = p.target;
            el.scrollTop = p.target;
            updateThumb(el);
            p.raf = 0;
          }
        };
        p.raf = requestAnimationFrame(step);
      }
    };

    el.addEventListener("wheel", onWheel, { passive: false });
    return () => {
      el.removeEventListener("wheel", onWheel);
      if (physicsRef.current.raf) {
        cancelAnimationFrame(physicsRef.current.raf);
        physicsRef.current.raf = 0;
      }
    };
  }, [loading, items.length]);

  useEffect(() => {
    return () => onHoverChange(false);
  }, []);

  return (
    <div
      className={`callout-dropdown ${side}`}
      role="region"
      aria-label={`${slot.label} compatible components`}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      onWheel={(e) => e.stopPropagation()}
      onMouseEnter={() => onHoverChange(true)}
      onMouseLeave={() => onHoverChange(false)}
    >
      {planetFilter && !showAllPlanets && (
        <div className="callout-dd-filter">
          <span>Sold @ {planetFilter}</span>
          <button type="button" className="callout-dd-btn" onClick={onShowAllPlanets}>
            Show all
          </button>
        </div>
      )}

      <div className="callout-dd-viewport">
        <div
          className="callout-dd-scroll"
          ref={scrollRef}
          style={maxScrollHeight ? { maxHeight: `${maxScrollHeight}px` } : undefined}
          onScroll={(e) => {
            const p = physicsRef.current;
            if (p.raf === 0) {
              p.current = e.currentTarget.scrollTop;
              p.target = e.currentTarget.scrollTop;
              updateThumb(e.currentTarget);
            }
          }}
        >
          {loading ? (
            <div className="callout-dd-empty">Loading {slot.label.toLowerCase()}…</div>
          ) : items.length === 0 ? (
            <div className="callout-dd-empty">
              <span>
                No S{slot.max_size} options{planetFilter && !showAllPlanets ? ` at ${planetFilter}` : ""}.
              </span>
              {planetFilter && !showAllPlanets && (
                <button type="button" className="callout-dd-btn active" onClick={onShowAllPlanets}>
                  All planets
                </button>
              )}
            </div>
          ) : (
            items.map((comp) => {
              const shops = Array.isArray(comp.shops) ? comp.shops : [];
              const delta = deltaBadgeText(comp, slot.equipped_item || null);
              const bestShop =
                (planetFilter &&
                  !showAllPlanets &&
                  shops.find((s) => (s.planet || "").toLowerCase() === planetFilter.toLowerCase())) ||
                shops[0];
              const isEq = comp.name === selectedCompName || delta?.text === "EQUIPPED";

              return (
                <div key={comp.uuid || comp.name} className={`callout-dd-item ${isEq ? "active" : ""}`}>
                  <div className="callout-dd-r1">
                    <span className="callout-dd-name" title={comp.name}>
                      {comp.name}
                    </span>
                    <div className="callout-dd-badges">
                      <span className="comp-sz">S{comp.size}</span>
                      {delta && (
                        <span className={`comp-delta ${delta.pos ? "pos" : "neg"}`}>{delta.text}</span>
                      )}
                    </div>
                  </div>
                  <div className="callout-dd-r2">{primaryMetricText(comp)}</div>
                  <div className="callout-dd-r3">
                    <span className="callout-dd-price" title={bestShop?.terminal_name}>
                      {fmtAuec(bestShop?.price_auec || comp.lowest_price_auec || 0)}
                      {bestShop?.planet ? ` · ${bestShop.planet}` : ""}
                    </span>
                    <div className="callout-dd-actions">
                      <button
                        type="button"
                        className="callout-dd-btn"
                        onClick={() => onSwap(comp)}
                        title="Preview this component on your ship"
                      >
                        Swap
                      </button>
                      <button
                        type="button"
                        className="callout-dd-btn owned"
                        onClick={() => onOwned(comp)}
                        title="Save as currently installed"
                      >
                        Owned
                      </button>
                      <button
                        type="button"
                        className="callout-dd-btn active"
                        onClick={() => onAddToCart(comp)}
                        title="Add to Shopping List"
                      >
                        +
                      </button>
                    </div>
                  </div>
                </div>
              );
            })
          )}
        </div>
        <div className="callout-dd-rail" aria-hidden="true">
          <div className="callout-dd-thumb" ref={thumbRef} />
        </div>
      </div>
    </div>
  );
};

export const ShipBay3D: React.FC<ShipBay3DProps> = ({
  shipTelemetry,
  configuredShipName,
  shipyardCommand,
  onPlotRouteOnHolo,
  onAnnounce,
}) => {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const [shipSpec, setShipSpec] = useState<ShipSpecData | null>(null);
  const [availableShips, setAvailableShips] = useState<string[]>([]);
  const [allShipsCatalog, setAllShipsCatalog] = useState<VehicleCatalogEntry[]>([]);
  const [ownedHangarShips, setOwnedHangarShips] = useState<HangarShipEntry[]>([]);
  const [components, setComponents] = useState<ShipComponentItem[]>([]);
  const [cart, setCart] = useState<ShoppingListItem[]>([]);
  const [planetRanks, setPlanetRanks] = useState<PlanetUpgradeRank[]>([]);
  const [drawerTab, setDrawerTab] = useState<"upgrades" | "catalog">("upgrades");
  const [category, setCategory] = useState<string>("All");
  const [subType, setSubType] = useState<string>("");
  const [planetFilter, setPlanetFilter] = useState<string>("");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [selectedSlotId, setSelectedSlotId] = useState<string>("");
  const [slotComponents, setSlotComponents] = useState<ShipComponentItem[]>([]);
  const [slotLoading, setSlotLoading] = useState<boolean>(false);
  const [slotShowAllPlanets, setSlotShowAllPlanets] = useState<boolean>(false);
  const [selectedCompName, setSelectedCompName] = useState<string>("");
  const [cartOpen, setCartOpen] = useState<boolean>(false);
  const [shipPickerOpen, setShipPickerOpen] = useState<boolean>(false);
  const [shipSearch, setShipSearch] = useState<string>("");
  const [importOpen, setImportOpen] = useState<boolean>(false);
  const [importText, setImportText] = useState<string>("");
  const [importBusy, setImportBusy] = useState<boolean>(false);
  const [importResult, setImportResult] = useState<{
    ok: boolean;
    imported_count?: number;
    unmatched?: string[];
    error?: string;
  } | null>(null);
  const [syncing, setSyncing] = useState<boolean>(false);
  const [statusError, setStatusError] = useState<string>("");
  const [webglFallback, setWebglFallback] = useState<boolean>(false);
  const [callouts, setCallouts] = useState<ProjectedCallout[]>([]);

  const mountedRef = useRef<boolean>(true);
  const selectedSlotIdRef = useRef<string>("");
  const pickerWrapRef = useRef<HTMLDivElement | null>(null);
  const specRef = useRef<ShipSpecData | null>(null);
  const slotFetchSeqRef = useRef<number>(0);
  const stateFetchSeqRef = useRef<number>(0);
  const compFetchSeqRef = useRef<number>(0);
  const calloutAnimYRef = useRef<Map<string, number>>(new Map());
  const prevCalloutsRef = useRef<ProjectedCallout[]>([]);
  const cartOpenRef = useRef<boolean>(false);
  const hasCartRef = useRef<boolean>(false);
  const dropdownHoverRef = useRef<boolean>(false);
  const orbitRef = useRef({
    yaw: 0.48,
    pitch: 0.34,
    dist: 7.4,
    dragging: false,
    lx: 0,
    ly: 0,
    downX: 0,
    downY: 0,
    downOnCanvas: false,
  });

  useEffect(() => {
    if (!shipPickerOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (pickerWrapRef.current && !pickerWrapRef.current.contains(e.target as Node)) {
        setShipPickerOpen(false);
        setShipSearch("");
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setShipPickerOpen(false);
        setShipSearch("");
      }
    };
    window.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [shipPickerOpen]);

  useEffect(() => {
    selectedSlotIdRef.current = selectedSlotId;
  }, [selectedSlotId]);

  useEffect(() => {
    specRef.current = shipSpec;
  }, [shipSpec]);

  useEffect(() => {
    cartOpenRef.current = cartOpen;
  }, [cartOpen]);

  useEffect(() => {
    hasCartRef.current = cart.length > 0;
  }, [cart.length]);

  useEffect(() => {
    setSlotShowAllPlanets(false);
  }, [selectedSlotId, planetFilter]);

  useEffect(() => {
    if (!selectedSlotId) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSelectedSlotId("");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [selectedSlotId]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const fetchState = async (shipOverride?: string) => {
    const seq = ++stateFetchSeqRef.current;
    try {
      const params = new URLSearchParams();
      if (shipOverride !== undefined) {
        if (shipOverride) params.set("ship", shipOverride);
      } else if (shipSpec?.name) {
        params.set("ship", shipSpec.name);
      } else if (configuredShipName) {
        params.set("ship", configuredShipName);
      }
      if (shipTelemetry?.planet) params.set("planet", shipTelemetry.planet);
      const res = await fetch(`/api/shipyard/state?${params.toString()}`);
      if (!res.ok) return;
      const d = await safeFetchJson(res);
      if (!d || !mountedRef.current || seq !== stateFetchSeqRef.current) return;
      if (Array.isArray(d.available_ships)) setAvailableShips(d.available_ships);
      else if (Array.isArray(d.ship?.available_ships)) setAvailableShips(d.ship.available_ships);
      if (Array.isArray(d.all_ships_catalog)) setAllShipsCatalog(d.all_ships_catalog);
      else if (Array.isArray(d.ship?.all_ships_catalog)) setAllShipsCatalog(d.ship.all_ships_catalog);
      if (Array.isArray(d.owned_hangar_ships)) setOwnedHangarShips(d.owned_hangar_ships);
      else if (Array.isArray(d.ship?.owned_hangar_ships)) setOwnedHangarShips(d.ship.owned_hangar_ships);
      if (d.ship) {
        setShipSpec(d.ship);
      } else {
        setShipSpec(null);
        prevCalloutsRef.current = [];
        setCallouts([]);
      }
      if (Array.isArray(d.shopping_list)) setCart(d.shopping_list);
      setPlanetRanks(Array.isArray(d.recommendations?.recommended_planets) ? d.recommendations.recommended_planets : []);
    } catch {
      // ignore transient link errors
    }
  };

  const fetchComponents = async (
    catVal = category,
    subVal = subType,
    plVal = planetFilter,
    qVal = searchQuery,
    shipVal = shipSpec?.name || configuredShipName || ""
  ) => {
    const seq = ++compFetchSeqRef.current;
    try {
      const p = new URLSearchParams();
      if (catVal && catVal !== "All") p.set("category", catVal);
      if (subVal) p.set("sub_type", subVal);
      if (plVal) p.set("planet", plVal);
      if (qVal.trim()) p.set("q", qVal.trim());
      if (shipVal) p.set("ship", shipVal);
      p.set("limit", "48");
      const res = await fetch(`/api/shipyard/components?${p.toString()}`);
      if (!res.ok) return;
      const d = await safeFetchJson(res);
      if (!d || !mountedRef.current || seq !== compFetchSeqRef.current) return;
      setComponents(Array.isArray(d.items) ? d.items : []);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    void fetchState(configuredShipName);
    void fetchComponents();
  }, [configuredShipName, shipTelemetry.planet]);

  useEffect(() => {
    void fetchComponents(category, subType, planetFilter, searchQuery, shipSpec?.name);
  }, [category, subType, planetFilter, searchQuery, shipSpec?.slug]);

  useEffect(() => {
    const seq = ++slotFetchSeqRef.current;
    if (!selectedSlotId || !shipSpec?.name) {
      setSlotComponents([]);
      setSlotLoading(false);
      return;
    }
    setSlotLoading(true);
    const p = new URLSearchParams();
    p.set("ship", shipSpec.name);
    p.set("slot", selectedSlotId);
    if (planetFilter && !slotShowAllPlanets) p.set("planet", planetFilter);
    p.set("limit", "36");
    fetch(`/api/shipyard/components?${p.toString()}`)
      .then((res) => (res.ok ? res.json() : Promise.reject(new Error("fetch failed"))))
      .then((d) => {
        if (seq !== slotFetchSeqRef.current) return;
        setSlotComponents(d.items || []);
      })
      .catch(() => {
        if (seq !== slotFetchSeqRef.current) return;
        setSlotComponents([]);
      })
      .finally(() => {
        if (seq === slotFetchSeqRef.current) setSlotLoading(false);
      });
  }, [selectedSlotId, shipSpec?.slug, shipSpec?.name, planetFilter, slotShowAllPlanets]);

  // Apply voice/LLM shipyard commands seamlessly
  useEffect(() => {
    if (!shipyardCommand) return;
    if (shipyardCommand.tab) setDrawerTab(shipyardCommand.tab);
    if (typeof shipyardCommand.open_cart === "boolean") setCartOpen(shipyardCommand.open_cart);
    if (shipyardCommand.focus_slot !== undefined) setSelectedSlotId(shipyardCommand.focus_slot || "");
    if (shipyardCommand.filter) {
      if (shipyardCommand.filter.category !== undefined) setCategory(shipyardCommand.filter.category || "All");
      if (shipyardCommand.filter.sub_type !== undefined) setSubType(shipyardCommand.filter.sub_type || "");
      if (shipyardCommand.filter.planet !== undefined) setPlanetFilter(shipyardCommand.filter.planet || "");
      if (shipyardCommand.filter.query !== undefined) setSearchQuery(shipyardCommand.filter.query || "");
    }
    void fetchState(shipyardCommand.ship_name);
  }, [shipyardCommand]);

  // === THREE.JS SPINNING 3D SHIP VIEWER + LEADER LINE PROJECTOR ===
  useEffect(() => {
    const container = stageRef.current;
    if (!container) return;

    const width = Math.max(320, container.clientWidth);
    const height = Math.max(320, container.clientHeight);
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(40, width / height, 0.1, 100);
    const renderer = createSafeWebGLRenderer({ antialias: true, alpha: true });
    if (!renderer) {
      setWebglFallback(true);
      return;
    }
    setWebglFallback(false);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(width, height);
    renderer.setClearColor(0x000000, 0);
    if (container.firstChild) {
      container.insertBefore(renderer.domElement, container.firstChild);
    } else {
      container.appendChild(renderer.domElement);
    }

    let contextLost = false;
    const detachContextGuards = attachWebGLContextGuards(
      renderer.domElement,
      () => {
        contextLost = true;
        setWebglFallback(true);
      },
      () => {
        contextLost = false;
        setWebglFallback(false);
      }
    );

    // Subtle concentric blueprint ring below hull
    const gridHelper = new THREE.Group();
    gridHelper.position.y = -1.45;
    scene.add(gridHelper);
    [2.6, 3.8].forEach((r, idx) => {
      const pts: THREE.Vector3[] = [];
      for (let i = 0; i <= 72; i++) {
        const a = (i / 72) * Math.PI * 2;
        pts.push(new THREE.Vector3(Math.cos(a) * r, 0, Math.sin(a) * r));
      }
      gridHelper.add(
        new THREE.LineLoop(
          new THREE.BufferGeometry().setFromPoints(pts),
          new THREE.LineBasicMaterial({
            color: idx === 0 ? 0x2dd4bf : 0x0f766e,
            transparent: true,
            opacity: idx === 0 ? 0.34 : 0.18,
            blending: THREE.AdditiveBlending,
          })
        )
      );
    });

    const spinRoot = new THREE.Group();
    scene.add(spinRoot);
    let currentArch = "";
    let hullMesh: THREE.Group | null = null;
    const anchorMeshes = new Map<string, THREE.Mesh>();

    const el = renderer.domElement;
    const onDown = (e: PointerEvent) => {
      orbitRef.current.dragging = true;
      orbitRef.current.lx = e.clientX;
      orbitRef.current.ly = e.clientY;
      orbitRef.current.downX = e.clientX;
      orbitRef.current.downY = e.clientY;
      orbitRef.current.downOnCanvas = true;
    };
    const onMove = (e: PointerEvent) => {
      if (!orbitRef.current.dragging) return;
      const dx = e.clientX - orbitRef.current.lx;
      const dy = e.clientY - orbitRef.current.ly;
      orbitRef.current.lx = e.clientX;
      orbitRef.current.ly = e.clientY;
      orbitRef.current.yaw -= dx * 0.007;
      orbitRef.current.pitch = Math.max(0.08, Math.min(1.25, orbitRef.current.pitch + dy * 0.005));
    };
    const onUp = (e: PointerEvent) => {
      if (orbitRef.current.dragging && orbitRef.current.downOnCanvas) {
        const moved = Math.hypot(e.clientX - orbitRef.current.downX, e.clientY - orbitRef.current.downY);
        if (moved < 5 && selectedSlotIdRef.current) {
          setSelectedSlotId("");
        }
      }
      orbitRef.current.dragging = false;
      orbitRef.current.downOnCanvas = false;
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      orbitRef.current.dist = Math.max(4.4, Math.min(13.0, orbitRef.current.dist * (e.deltaY > 0 ? 1.1 : 0.91)));
    };
    el.addEventListener("pointerdown", onDown);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    el.addEventListener("wheel", onWheel, { passive: false });

    const clock = new THREE.Clock();
    let rafId = 0;
    let frame = 0;
    const tmpVec = new THREE.Vector3();

    const animate = () => {
      rafId = requestAnimationFrame(animate);
      frame++;
      const dt = Math.min(clock.getDelta(), 0.05);
      const spec = specRef.current;

      if (!spec) {
        if (hullMesh) {
          spinRoot.remove(hullMesh);
          disposeObject3D(hullMesh);
          hullMesh = null;
          currentArch = "";
        }
        if (anchorMeshes.size > 0) {
          anchorMeshes.forEach((m) => {
            spinRoot.remove(m);
            disposeObject3D(m);
          });
          anchorMeshes.clear();
        }
      } else if (spec.chassis_archetype !== currentArch) {
        currentArch = spec.chassis_archetype || "delta_fighter";
        if (hullMesh) {
          spinRoot.remove(hullMesh);
          disposeObject3D(hullMesh);
        }
        hullMesh = buildProceduralShipGroup(currentArch);
        spinRoot.add(hullMesh);
      }

      if (!orbitRef.current.dragging) {
        spinRoot.rotation.y += dt * (dropdownHoverRef.current ? 0.06 : 0.22);
      }

      const o = orbitRef.current;
      const cx = Math.sin(o.yaw) * Math.cos(o.pitch) * o.dist;
      const cy = Math.sin(o.pitch) * o.dist;
      const cz = Math.cos(o.yaw) * Math.cos(o.pitch) * o.dist;
      camera.position.set(cx, cy, cz);
      camera.lookAt(0, 0.05, 0);

      // Update anchor points & project 2D leader boxes every 3 frames (and skip React re-renders if unchanged!)
      if (spec && frame % 3 === 0) {
        const w = Math.max(320, container.clientWidth);
        const h = Math.max(320, container.clientHeight);
        if (Math.abs(camera.aspect - w / Math.max(1, h)) > 0.01) {
          camera.aspect = w / Math.max(1, h);
          camera.updateProjectionMatrix();
          renderer.setSize(w, h);
        }

        const slotGroups = Array.isArray(spec.slot_groups) ? spec.slot_groups : [];
        const selId = selectedSlotIdRef.current;
        const activeIds = new Set(slotGroups.map((s) => s.group_id));
        anchorMeshes.forEach((m, key) => {
          if (!activeIds.has(key)) {
            spinRoot.remove(m);
            disposeObject3D(m);
            anchorMeshes.delete(key);
          }
        });
        calloutAnimYRef.current.forEach((_, key) => {
          if (!activeIds.has(key)) calloutAnimYRef.current.delete(key);
        });

        const rawLeft: Array<{ slot: ShipHardpointSlot; sx: number; sy: number }> = [];
        const rawRight: Array<{ slot: ShipHardpointSlot; sx: number; sy: number }> = [];

        spinRoot.updateMatrixWorld();
        slotGroups.forEach((sl) => {
          const anchor = Array.isArray(sl.anchor_3d) && sl.anchor_3d.length >= 3 ? sl.anchor_3d : [0, 0, 0];
          let node = anchorMeshes.get(sl.group_id);
          if (!node) {
            node = new THREE.Mesh(
              new THREE.SphereGeometry(0.095, 14, 14),
              new THREE.MeshBasicMaterial({ color: 0x5eead4, transparent: true, opacity: 0.92 })
            );
            node.position.set(anchor[0], anchor[1], anchor[2]);
            spinRoot.add(node);
            anchorMeshes.set(sl.group_id, node);
          }
          const isSel = sl.group_id === selId;
          const color = isSel ? 0xfbbf24 : sl.modified ? 0x34d399 : 0x5eead4;
          (node.material as THREE.MeshBasicMaterial).color.setHex(color);
          const sc = isSel ? 1.45 : 1.0;
          node.scale.set(sc, sc, sc);

          node.getWorldPosition(tmpVec);
          tmpVec.project(camera);
          const sx = (tmpVec.x * 0.5 + 0.5) * w;
          const sy = (-tmpVec.y * 0.5 + 0.5) * h;
          if (sl.callout_side === "left") rawLeft.push({ slot: sl, sx, sy });
          else rawRight.push({ slot: sl, sx, sy });
        });

        // Keep deterministic canonical rail order and smoothly glide boxes apart to reserve dropdown space with 0px overlap
        const layoutSide = (items: Array<{ slot: ShipHardpointSlot; sx: number; sy: number }>, side: "left" | "right"): ProjectedCallout[] => {
          const CARD_H = 62;
          const DROPDOWN_RESERVE = 206;
          const minY = 76;
          const maxBottom =
            side === "left"
              ? cartOpenRef.current
                ? Math.max(minY + 260, h - 325)
                : hasCartRef.current
                ? Math.max(minY + 300, h - 158)
                : Math.max(minY + 300, h - 112)
              : Math.max(minY + 320, h - 94);
          const availH = Math.max(200, maxBottom - minY);
          const selIdx = items.findIndex((it) => it.slot.group_id === selId);
          const n = items.length;
          const extraH =
            selIdx >= 0
              ? Math.min(DROPDOWN_RESERVE, Math.max(148, availH - n * CARD_H - Math.max(0, n - 1) * 6))
              : 0;
          const ddMaxH = Math.max(96, Math.min(176, Math.floor(extraH - 22)));
          const baseGap =
            n > 1 ? Math.min(22, Math.max(6, (availH - n * CARD_H - extraH) / (n - 1))) : 0;
          const totalH = n * CARD_H + Math.max(0, n - 1) * baseGap + extraH;
          const prefStart = side === "left" ? (h - totalH) * 0.36 : (h - totalH) * 0.44;
          let y = Math.max(minY, Math.min(prefStart, maxBottom - totalH));
          const bx = side === "left" ? 24 : Math.max(220, w - 210);

          return items.map((it, idx) => {
            const targetY = y;
            y += CARD_H + baseGap + (idx === selIdx ? extraH : 0);
            const key = it.slot.group_id;
            const prev = calloutAnimYRef.current.get(key);
            const nextY =
              prev === undefined || Math.abs(targetY - prev) < 0.45
                ? targetY
                : prev + (targetY - prev) * 0.26;
            calloutAnimYRef.current.set(key, nextY);
            return {
              groupId: key,
              slot: it.slot,
              sx: it.sx,
              sy: it.sy,
              boxX: bx,
              boxY: nextY,
              side,
              visible: true,
              dropdownMaxH: idx === selIdx ? ddMaxH : undefined,
            };
          });
        };

        const nextCallouts = [...layoutSide(rawLeft, "left"), ...layoutSide(rawRight, "right")];
        const prev = prevCalloutsRef.current;
        const changed =
          prev.length !== nextCallouts.length ||
          nextCallouts.some((nc, idx) => {
            const pc = prev[idx];
            return (
              !pc ||
              pc.groupId !== nc.groupId ||
              pc.slot.modified !== nc.slot.modified ||
              pc.slot.has_planned_swap !== nc.slot.has_planned_swap ||
              pc.slot.has_custom_installed !== nc.slot.has_custom_installed ||
              pc.slot.equipped_item?.name !== nc.slot.equipped_item?.name ||
              pc.dropdownMaxH !== nc.dropdownMaxH ||
              Math.abs(pc.sx - nc.sx) > 0.75 ||
              Math.abs(pc.sy - nc.sy) > 0.75 ||
              Math.abs(pc.boxX - nc.boxX) > 0.75 ||
              Math.abs(pc.boxY - nc.boxY) > 0.75
            );
          });
        if (changed) {
          prevCalloutsRef.current = nextCallouts;
          setCallouts(nextCallouts);
        }
      }

      if (!contextLost) {
        renderer.render(scene, camera);
      }
    };
    animate();

    return () => {
      cancelAnimationFrame(rafId);
      el.removeEventListener("pointerdown", onDown);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      el.removeEventListener("wheel", onWheel);
      detachContextGuards();
      disposeWebGLResources(scene, renderer);
    };
  }, []);

  const slotGroups = Array.isArray(shipSpec?.slot_groups) ? shipSpec!.slot_groups : [];

  const activeSlot = useMemo(
    () => slotGroups.find((s) => s.group_id === selectedSlotId) || null,
    [slotGroups, selectedSlotId]
  );

  const displayedComponents = useMemo(() => {
    if (drawerTab !== "upgrades") return components;
    return [...components].sort((a, b) => {
      const rankComp = (c: ShipComponentItem) => {
        const tSlot =
          (activeSlot && activeSlot.category === c.category ? activeSlot : null) ||
          slotGroups.find((s) => s.category === c.category) ||
          null;
        const d = deltaBadgeText(c, tSlot?.equipped_item || null);
        const tier = d?.pos && d.text !== "EQUIPPED" ? 0 : d?.text === "EQUIPPED" || !d ? 1 : 2;
        const coreOrder = c.category === "Missile" || c.category === "MissileLauncher" ? 1 : 0;
        return tier * 10 + coreOrder;
      };
      return rankComp(a) - rankComp(b);
    });
  }, [components, drawerTab, activeSlot, slotGroups]);

  const handleEquip = async (
    comp: ShipComponentItem,
    addToCartToo = false,
    mode: "preview" | "install" = "preview",
    slotOverride?: string
  ) => {
    setStatusError("");
    const compatibleActive =
      activeSlot &&
      activeSlot.category === comp.category &&
      (comp.category === "WeaponGun" ? comp.size <= activeSlot.max_size : comp.size === activeSlot.max_size)
        ? activeSlot.group_id
        : "";
    const slotId =
      slotOverride ||
      compatibleActive ||
      slotGroups.find(
        (s) => s.category === comp.category && (comp.category === "WeaponGun" ? comp.size <= s.max_size : comp.size === s.max_size)
      )?.group_id ||
      "";
    if (!slotId) {
      setStatusError(`Select a compatible hardpoint on ${shipSpec?.name || "your ship"} first.`);
      return;
    }
    try {
      const res = await fetch("/api/shipyard/swap", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          ship: shipSpec?.name,
          slot_group: slotId,
          item_query: comp.name,
          item_uuid: comp.uuid,
          add_to_cart: addToCartToo,
          mode,
        }),
      });
      const d = await res.json();
      if (!res.ok || !d.ok) {
        setStatusError(d.error || "Incompatible component for selected slot.");
        return;
      }
      setShipSpec(d.ship);
      if (Array.isArray(d.shopping_list)) setCart(d.shopping_list);
      if (addToCartToo) setCartOpen(true);
      setSelectedCompName(comp.name);
      onAnnounce?.(
        mode === "install"
          ? `MY FIT // ${comp.name.toUpperCase()}`
          : `LOADOUT // ${comp.name.toUpperCase()}`
      );
    } catch {
      setStatusError("Shipyard link interrupted — please retry.");
    }
  };

  const handleResetLoadout = async () => {
    setStatusError("");
    try {
      const res = await fetch("/api/shipyard/swap", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ship: shipSpec?.name, reset: true }),
      });
      if (res.ok) {
        const d = await res.json();
        setShipSpec(d.ship);
        onAnnounce?.("LOADOUT // STOCK RESTORED");
      }
    } catch {
      setStatusError("Shipyard link interrupted — please retry.");
    }
  };

  const handleAddToCart = async (comp: ShipComponentItem, slotOverride?: string) => {
    setStatusError("");
    const slot =
      (slotOverride ? slotGroups.find((s) => s.group_id === slotOverride) : null) ||
      (activeSlot && activeSlot.category === comp.category ? activeSlot : null) ||
      slotGroups.find((s) => s.category === comp.category);
    try {
      const res = await fetch("/api/shipyard/cart", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          action: "add",
          ship: shipSpec?.name,
          slot_group: slot?.group_id || "",
          item_name: comp.name,
          item_uuid: comp.uuid,
          quantity: slot?.count || 1,
          planet: planetFilter || shipTelemetry.planet,
          remind_on_arrival: true,
        }),
      });
      if (res.ok) {
        const d = await res.json();
        setCart(d.items || []);
        setCartOpen(true);
        if (slot?.callout_side === "left") {
          setSelectedSlotId("");
        }
        onAnnounce?.(`SHOPPING LIST // +${slot?.count || 1}x ${comp.name.toUpperCase()}`);
      }
    } catch {
      setStatusError("Could not update shopping list — please retry.");
    }
  };

  const handleCartAction = async (payload: Record<string, unknown>) => {
    setStatusError("");
    try {
      const res = await fetch("/api/shipyard/cart", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      if (res.ok) {
        const d = await res.json();
        setCart(d.items || []);
        if (d.ship) {
          setShipSpec(d.ship);
        }
      }
    } catch {
      setStatusError("Could not update shopping list — please retry.");
    }
  };

  const handleCommitFit = async () => {
    setStatusError("");
    try {
      const res = await fetch("/api/shipyard/swap", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ship: shipSpec?.name, commit_all: true }),
      });
      if (res.ok) {
        const d = await res.json();
        if (d.ship) setShipSpec(d.ship);
        onAnnounce?.("HANGAR // SAVED TO MY FIT");
      }
    } catch {
      setStatusError("Could not save Hangar Profile — please retry.");
    }
  };

  const handleResetInstalled = async () => {
    setStatusError("");
    try {
      const res = await fetch("/api/shipyard/swap", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ship: shipSpec?.name, reset_installed: true }),
      });
      if (res.ok) {
        const d = await res.json();
        if (d.ship) setShipSpec(d.ship);
        onAnnounce?.("HANGAR // FACTORY STOCK RESTORED");
      }
    } catch {
      setStatusError("Could not restore stock profile — please retry.");
    }
  };

  const handleHangarAction = async (payload: Record<string, unknown>, announceText?: string) => {
    setStatusError("");
    try {
      const res = await fetch("/api/shipyard/hangar", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      const d = await res.json();
      if (!res.ok || !d.ok) {
        setStatusError(d.error || "Could not update hangar roster.");
        return;
      }
      if (Array.isArray(d.hangar_ships)) setOwnedHangarShips(d.hangar_ships);
      if (d.ship) {
        setShipSpec(d.ship);
      } else {
        setShipSpec(null);
        setCallouts([]);
        await fetchState("");
      }
      if (announceText) onAnnounce?.(announceText);
    } catch {
      setStatusError("Hangar roster link interrupted — please retry.");
    }
  };

  const handleImportFleet = async () => {
    const raw = importText.trim();
    if (!raw) return;
    setImportBusy(true);
    setImportResult(null);
    setStatusError("");
    try {
      const res = await fetch("/api/shipyard/hangar/import", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          raw_payload: raw,
          location: shipTelemetry.planet || "Crusader",
          set_first_active: !configuredShipName && !shipSpec,
        }),
      });
      const d = await res.json();
      setImportResult(d);
      if (res.ok && d.ok) {
        if (Array.isArray(d.hangar_ships)) setOwnedHangarShips(d.hangar_ships);
        const firstShip = d.imported?.[0]?.ship_name;
        await fetchState(firstShip || undefined);
        onAnnounce?.(`HANGAR // IMPORTED ${d.imported_count} VESSEL(S)`);
      }
    } catch {
      setImportResult({ ok: false, error: "Could not reach Hangar Fleet Importer." });
    } finally {
      setImportBusy(false);
    }
  };

  const handleSyncCatalog = async () => {
    setSyncing(true);
    try {
      await fetch("/api/shipyard/sync", { method: "POST" });
      await fetchState();
      await fetchComponents();
    } finally {
      setSyncing(false);
    }
  };

  const plotShopRoute = async (destPlanet: string) => {
    if (!destPlanet || !shipTelemetry.planet) return;
    try {
      const res = await fetch(
        `/api/tactical/route?origin=${encodeURIComponent(shipTelemetry.planet)}&destination=${encodeURIComponent(destPlanet)}`
      );
      if (res.ok) {
        const d = await res.json();
        if (d.holo_route) {
          onPlotRouteOnHolo(d.holo_route);
        }
      }
    } catch {
      // ignore
    }
  };

  const unpurchased = cart.filter((c) => !c.purchased);
  const totalCartAuec = unpurchased.reduce((acc, i) => acc + (i.total_price_auec || 0), 0);
  const groupedCart = useMemo(() => {
    const map = new Map<string, ShoppingListItem[]>();
    cart.forEach((item) => {
      const key = item.planet || "Stanton";
      map.set(key, [...(map.get(key) || []), item]);
    });
    return Array.from(map.entries());
  }, [cart]);

  const cur = shipSpec?.current_totals;
  const base = shipSpec?.base_totals;
  const dDps = cur && base ? Math.round(cur.total_burst_dps - base.total_burst_dps) : 0;
  const dShd = cur && base ? Math.round(cur.shield_hp - base.shield_hp) : 0;
  const dQt = cur && base ? Math.round(cur.qt_speed_mms - base.qt_speed_mms) : 0;

  return (
    <div className={`shipyard-root${importOpen ? " modal-open" : ""}`}>
      {/* === 1. TOP WHISPER STAT STRIP === */}
      {/* === 1. MINIMALIST TOP FLOATING HEADER RIBBON === */}
      <div className="shipyard-top-ribbon">
        <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
          <div className="shipyard-picker-wrap" ref={pickerWrapRef}>
            <button
              className="shipyard-picker-btn"
              onClick={() => {
                setShipPickerOpen((v) => {
                  if (v) setShipSearch("");
                  return !v;
                });
              }}
              aria-label="Select Ship"
              title="Switch Ship or Hangar Profile"
            >
              <span className="picker-ship-label">{shipSpec?.name || configuredShipName || "Select Ship"}</span>
              {shipSpec?.hangar_status ? (
                shipSpec.hangar_status.status === "DESTROYED" && !shipSpec.hangar_status.claimed ? (
                  <span className="picker-fit-tag status-unclaimed">UNCLAIMED</span>
                ) : shipSpec.hangar_status.status === "CLAIMING" ? (
                  <span className="picker-fit-tag status-claiming">CLAIMING</span>
                ) : (shipSpec.installed_slots || 0) > 0 ? (
                  <span className="picker-fit-tag">MY FIT</span>
                ) : (
                  <span className="picker-fit-tag">{shipSpec.hangar_status.status}</span>
                )
              ) : (
                (shipSpec?.installed_slots || 0) > 0 && <span className="picker-fit-tag">MY FIT</span>
              )}
              <ChevronDown size={11} />
            </button>
            {shipPickerOpen && (
              <div className="shipyard-picker-popover">
                <input
                  className="shipyard-search-input"
                  placeholder="Search 250+ Star Citizen ships..."
                  value={shipSearch}
                  onChange={(e) => setShipSearch(e.target.value)}
                  autoFocus
                />
                <div className="shipyard-picker-list">
                  {(() => {
                    const ownedList = shipSpec?.owned_hangar_ships || ownedHangarShips;
                    const ownedFiltered = ownedList.filter(
                      (h) => !shipSearch.trim() || h.ship_name.toLowerCase().includes(shipSearch.trim().toLowerCase())
                    );
                    if (ownedFiltered.length === 0) return null;
                    return (
                      <>
                        <div className="picker-section-lbl">MY HANGAR FLEET</div>
                        {ownedFiltered.map((h) => {
                          const badgeTxt =
                            h.status === "DESTROYED" && !h.claimed
                              ? "UNCLAIMED"
                              : h.status === "CLAIMING"
                              ? `CLAIM ${h.claim_formatted || ""}`.trim()
                              : h.status;
                          return (
                            <div key={h.ship_slug} className="picker-row-wrap">
                              <button
                                className={`picker-item ${h.ship_name === shipSpec?.name ? "active" : ""}`}
                                onClick={() => {
                                  setShipPickerOpen(false);
                                  setShipSearch("");
                                  setSelectedSlotId("");
                                  void fetchState(h.ship_name);
                                }}
                              >
                                <span>{h.ship_name}</span>
                                <span
                                  className={`picker-item-sub ${
                                    h.status === "DESTROYED" && !h.claimed
                                      ? "hangar-bad"
                                      : h.status === "CLAIMING"
                                      ? "hangar-warn"
                                      : ""
                                  }`}
                                >
                                  {badgeTxt}
                                </span>
                              </button>
                              {h.status === "DESTROYED" && !h.claimed && (
                                <button
                                  className="picker-mini-btn claim"
                                  title={`Start ASOP claim for ${h.ship_name}`}
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    void handleHangarAction(
                                      { action: "claim", ship: h.ship_name },
                                      `HANGAR // CLAIMING ${h.ship_name.toUpperCase()}`
                                    );
                                  }}
                                >
                                  Claim
                                </button>
                              )}
                              <button
                                className="picker-mini-btn"
                                title={`Remove ${h.ship_name} from My Hangar`}
                                aria-label={`Remove ${h.ship_name} from Hangar`}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  setShipPickerOpen(false);
                                  setShipSearch("");
                                  void handleHangarAction(
                                    { action: "remove", ship: h.ship_name },
                                    `HANGAR // REMOVED ${h.ship_name.toUpperCase()}`
                                  );
                                }}
                              >
                                <X size={10} />
                              </button>
                            </div>
                          );
                        })}
                      </>
                    );
                  })()}
                  <div className="picker-section-lbl">ALL SHIPS</div>
                  {(() => {
                    const qLow = shipSearch.trim().toLowerCase();
                    const ownedList = shipSpec?.owned_hangar_ships || ownedHangarShips;
                    const availList = shipSpec?.available_ships || availableShips;
                    const catalogList = shipSpec?.all_ships_catalog || allShipsCatalog;
                    const ownedSlugs = new Set(ownedList.map((h) => h.ship_name.toLowerCase()));
                    const seen = new Set<string>();
                    const rows: { name: string; sub?: string }[] = [];
                    for (const nm of availList) {
                      if (!seen.has(nm.toLowerCase())) {
                        seen.add(nm.toLowerCase());
                        const meta = catalogList.find((v) => v.name.toLowerCase() === nm.toLowerCase());
                        rows.push({ name: nm, sub: meta?.role || meta?.manufacturer });
                      }
                    }
                    for (const v of catalogList) {
                      if (!seen.has(v.name.toLowerCase())) {
                        seen.add(v.name.toLowerCase());
                        rows.push({ name: v.name, sub: v.role || v.manufacturer });
                      }
                    }
                    return rows
                      .filter((r) => !qLow || r.name.toLowerCase().includes(qLow) || (r.sub || "").toLowerCase().includes(qLow))
                      .slice(0, 60)
                      .map((r) => (
                        <div key={r.name} className="picker-row-wrap">
                          <button
                            className={`picker-item ${r.name === shipSpec?.name ? "active" : ""}`}
                            onClick={() => {
                              setShipPickerOpen(false);
                              setShipSearch("");
                              setSelectedSlotId("");
                              void fetchState(r.name);
                            }}
                          >
                            <span>{r.name}</span>
                            {r.sub && <span className="picker-item-sub">{r.sub}</span>}
                          </button>
                          {!ownedSlugs.has(r.name.toLowerCase()) && (
                            <button
                              className="picker-mini-btn add"
                              title={`Add ${r.name} to My Hangar`}
                              aria-label={`Add ${r.name} to Hangar`}
                              onClick={(e) => {
                                e.stopPropagation();
                                void handleHangarAction(
                                  { action: "add", ship: r.name },
                                  `HANGAR // ADDED ${r.name.toUpperCase()}`
                                );
                              }}
                            >
                              +
                            </button>
                          )}
                        </div>
                      ));
                  })()}
                </div>
              </div>
            )}
          </div>
          <button
            className={`shipyard-chip-btn ${importOpen ? "active" : ""}`}
            onClick={() => {
              setImportOpen((v) => !v);
              setShipPickerOpen(false);
            }}
            title="Import owned ships from HangarXPLOR JSON, Fleetyards JSON, or text list"
          >
            <Upload size={10} /> Import Fleet
          </button>
          {(shipSpec?.planned_slots || 0) > 0 && (
            <button
              className="shipyard-chip-btn active"
              onClick={() => void handleCommitFit()}
              title="Save planned swaps into your persistent Hangar Profile"
            >
              <BookmarkCheck size={10} /> Save Fit
            </button>
          )}
          {(shipSpec?.modified_slots || 0) > 0 && (
            <button
              className="shipyard-chip-btn"
              onClick={() => void handleResetLoadout()}
              title="Revert planned previews back to saved fit"
            >
              <RotateCcw size={10} /> Revert
            </button>
          )}
          {(shipSpec?.installed_slots || 0) > 0 && (
            <button
              className="shipyard-chip-btn"
              onClick={() => void handleResetInstalled()}
              title="Reset saved Hangar Profile to factory stock"
            >
              Factory
            </button>
          )}
        </div>

        {cur && (
          <div className="shipyard-metrics-strip">
            <div className="shipyard-stat-pill">
              <span className="lbl">
                BURST · {Math.round(cur.total_sustained_dps || cur.total_burst_dps * 0.72).toLocaleString()}S
              </span>
              <span className="val">
                {Math.round(cur.total_burst_dps).toLocaleString()}
                {dDps !== 0 && <em className={dDps > 0 ? "pos" : "neg"}>{dDps > 0 ? `+${dDps}` : dDps}</em>}
              </span>
            </div>
            <div className="shipyard-stat-pill">
              <span className="lbl">SHIELD</span>
              <span className="val">
                {Math.round(cur.shield_hp).toLocaleString()}
                {dShd !== 0 && <em className={dShd > 0 ? "pos" : "neg"}>{dShd > 0 ? `+${dShd}` : dShd}</em>}
              </span>
            </div>
            <div className="shipyard-stat-pill">
              <span className="lbl">
                QT{(cur.qt_max_range_gm || 0) > 0 ? ` · ${Math.round(cur.qt_max_range_gm || 0)}GM` : ""}
              </span>
              <span className="val">
                {Math.round(cur.qt_speed_mms)} Mm/s
                {dQt !== 0 && <em className={dQt > 0 ? "pos" : "neg"}>{dQt > 0 ? `+${dQt}` : dQt}</em>}
              </span>
            </div>
            <div className="shipyard-stat-pill">
              <span className="lbl">{(shipSpec?.pitch_deg_s || 0) > 0 ? "P / Y / R" : "SCM"}</span>
              <span className="val">
                {(shipSpec?.pitch_deg_s || 0) > 0
                  ? `${Math.round(shipSpec?.pitch_deg_s || 0)}/${Math.round(shipSpec?.yaw_deg_s || 0)}/${Math.round(shipSpec?.roll_deg_s || 0)}`
                  : `${Math.round(shipSpec?.scm_mps || 200)} m/s`}
              </span>
            </div>
            {cur.pip_mismatch_warning && (
              <span className="shipyard-pip-warn" title={cur.pip_mismatch_warning}>
                <AlertTriangle size={11} /> SPLIT PIPs
              </span>
            )}
          </div>
        )}
      </div>

      {/* === 2. LEFT-CENTER 3D HOLOGRAPHIC SHIP STAGE & SVG LEADER LINES === */}
      <div className="shipyard-stage" ref={stageRef}>
        {webglFallback && (
          <div className="shipyard-pip-warn" style={{ position: "absolute", bottom: 16, right: 16, zIndex: 12 }}>
            <AlertTriangle size={11} /> 2D Blueprint Mode (WebGL context unavailable)
          </div>
        )}
        {!shipSpec && (
          <div className="shipyard-empty-stage">
            <div className="shipyard-empty-title">NO ACTIVE VESSEL</div>
            <div className="shipyard-empty-sub">
              Tell Aether what you are flying (for example, “We’re in a Cutlass Black”), pick a ship above, or 1-click import your owned fleet.
            </div>
            <button
              className="shipyard-chip-btn active"
              style={{ marginTop: 10 }}
              onClick={() => setImportOpen(true)}
            >
              <Upload size={11} /> 1-Click Import Fleet
            </button>
          </div>
        )}
        <svg className="shipyard-leader-svg">
          {callouts.map((c) => {
            const isSel = c.groupId === selectedSlotId;
            const anchorX = c.side === "left" ? c.boxX + 186 : c.boxX;
            const anchorY = c.boxY + 26;
            const midX = (c.sx + anchorX) * 0.5;
            const stroke = isSel ? "#fbbf24" : c.slot.modified ? "#34d399" : "rgba(94, 234, 212, 0.52)";
            return (
              <g key={c.groupId}>
                <polyline
                  points={`${c.sx},${c.sy} ${midX},${anchorY} ${anchorX},${anchorY}`}
                  fill="none"
                  stroke={stroke}
                  strokeWidth={isSel ? 1.6 : 1}
                  strokeDasharray={isSel ? undefined : "3 3"}
                />
                <circle cx={c.sx} cy={c.sy} r={isSel ? 4 : 2.6} fill={stroke} />
              </g>
            );
          })}
        </svg>

        {callouts.map((c) => {
          const isSel = c.groupId === selectedSlotId;
          const upg = c.slot.local_upgrade || c.slot.best_upgrade;
          return (
            <div
              key={c.groupId}
              className={`shipyard-callout-wrap ${c.side} ${isSel ? "open" : ""}`}
              style={{ left: c.boxX, top: c.boxY }}
              onPointerDown={(e) => e.stopPropagation()}
            >
              <button
                className={`shipyard-callout ${isSel ? "active" : ""} ${c.slot.modified ? "modified" : ""}`}
                aria-expanded={isSel}
                onClick={() => {
                  const opening = !isSel;
                  if (opening && c.side === "left") {
                    setCartOpen(false);
                  }
                  setSelectedSlotId(opening ? c.groupId : "");
                }}
              >
                <div className="callout-head">
                  <span>{c.slot.label}</span>
                  <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                    <span
                      className="callout-size"
                      title={
                        c.slot.exact_size_only
                          ? `Requires EXACT Size ${c.slot.max_size} only`
                          : `Supports Size ${c.slot.min_size || 1}–${c.slot.max_size}`
                      }
                    >
                      {c.slot.exact_size_only ? `${c.slot.count}× =S${c.slot.max_size}` : `${c.slot.count}× S${c.slot.max_size}`}
                    </span>
                    <ChevronDown size={10} className={`callout-chevron ${isSel ? "open" : ""}`} />
                  </span>
                </div>
                <div className="callout-eq">{c.slot.equipped_item?.name || "Empty"}</div>
                {upg && !c.slot.has_planned_swap && (
                  <div className="callout-upg">↑ {upg.name}</div>
                )}
                {c.slot.has_planned_swap ? (
                  <div className="callout-mod">PLANNED SWAP</div>
                ) : c.slot.has_custom_installed ? (
                  <div className="callout-installed">MY FIT</div>
                ) : null}
              </button>

              {isSel && (
                <CalloutGlassDropdown
                  slot={c.slot}
                  side={c.side}
                  items={slotComponents}
                  loading={slotLoading}
                  planetFilter={planetFilter}
                  showAllPlanets={slotShowAllPlanets}
                  selectedCompName={selectedCompName}
                  onShowAllPlanets={() => setSlotShowAllPlanets(true)}
                  onSwap={(comp) => void handleEquip(comp, false, "preview", c.groupId)}
                  onOwned={(comp) => void handleEquip(comp, false, "install", c.groupId)}
                  onAddToCart={(comp) => void handleAddToCart(comp, c.groupId)}
                  maxScrollHeight={c.dropdownMaxH}
                  onHoverChange={(hov) => {
                    dropdownHoverRef.current = hov;
                  }}
                />
              )}
            </div>
          );
        })}
      </div>

      {/* === 3. RIGHT WHISPER GLASS DRAWER (CLEAN, PROGRESSIVE DISCLOSURE) === */}
      <div className="shipyard-drawer">
        <div className="drawer-top-bar">
          <div className="drawer-seg">
            <button
              className={drawerTab === "upgrades" ? "active" : ""}
              onClick={() => setDrawerTab("upgrades")}
            >
              Upgrades
            </button>
            <button
              className={drawerTab === "catalog" ? "active" : ""}
              onClick={() => setDrawerTab("catalog")}
            >
              Catalog
            </button>
          </div>
          <div style={{ display: "flex", gap: 4 }}>
            <button
              className={`shipyard-chip-btn ${planetFilter ? "active" : ""}`}
              onClick={() => setPlanetFilter((p) => (p ? "" : shipTelemetry.planet || "Crusader"))}
              title="Toggle filter for components sold at your current planet"
            >
              <MapPin size={10} /> {planetFilter ? planetFilter : `@ ${shipTelemetry.planet || "Crusader"}`}
            </button>
            <button
              className="shipyard-chip-btn"
              onClick={() => void handleSyncCatalog()}
              disabled={syncing}
              title="Refresh live scunpacked + UEX store catalog"
            >
              <RefreshCw size={10} className={syncing ? "spin" : ""} />
            </button>
          </div>
        </div>

        {/* Minimalist Single-Line Hangar Ownership & Operational Status Strip */}
        {shipSpec && (
          <div
            className={`drawer-hangar-bar ${
              shipSpec.hangar_status?.status === "DESTROYED" && !shipSpec.hangar_status?.claimed
                ? "unclaimed"
                : shipSpec.hangar_status?.status === "CLAIMING"
                ? "claiming"
                : ""
            }`}
          >
            {shipSpec.hangar_status ? (
              <>
                <div className="hangar-bar-info">
                  <span className="hangar-bar-status">
                    {shipSpec.hangar_status.status === "DESTROYED" && !shipSpec.hangar_status.claimed
                      ? "DESTROYED · UNCLAIMED"
                      : shipSpec.hangar_status.status === "CLAIMING"
                      ? `CLAIMING · ${shipSpec.hangar_status.claim_formatted || "ASOP"}`
                      : `IN HANGAR · ${shipSpec.hangar_status.status}`}
                  </span>
                  {(() => {
                    const locLabel =
                      shipSpec.hangar_status.status === "DESTROYED" && !shipSpec.hangar_status.claimed
                        ? shipSpec.hangar_status.destroyed_zone
                        : shipSpec.hangar_status.location
                        ? `@ ${shipSpec.hangar_status.location}`
                        : "";
                    return locLabel ? (
                      <span className="hangar-bar-loc" title={locLabel}>
                        {locLabel}
                      </span>
                    ) : null;
                  })()}
                </div>
                <div className="hangar-bar-actions">
                  {shipSpec.hangar_status.status === "DESTROYED" && !shipSpec.hangar_status.claimed ? (
                    <>
                      <button
                        className="shipyard-chip-btn active"
                        onClick={() =>
                          void handleHangarAction(
                            { action: "claim", ship: shipSpec.name },
                            `HANGAR // CLAIMING ${shipSpec.name.toUpperCase()}`
                          )
                        }
                      >
                        Claim
                      </button>
                      <button
                        className="shipyard-chip-btn"
                        onClick={() =>
                          void handleHangarAction(
                            { action: "set_status", ship: shipSpec.name, status: "STORED", claimed: true },
                            `HANGAR // ${shipSpec.name.toUpperCase()} STORED`
                          )
                        }
                      >
                        Stored
                      </button>
                    </>
                  ) : shipSpec.hangar_status.status === "CLAIMING" ? (
                    <button
                      className="shipyard-chip-btn active"
                      onClick={() =>
                        void handleHangarAction(
                          { action: "set_status", ship: shipSpec.name, status: "STORED", claimed: true },
                          `HANGAR // ${shipSpec.name.toUpperCase()} READY`
                        )
                      }
                    >
                      Ready
                    </button>
                  ) : (
                    <button
                      className="shipyard-chip-btn"
                      title="Mark ship destroyed (unclaimed)"
                      onClick={() =>
                        void handleHangarAction(
                          {
                            action: "set_status",
                            ship: shipSpec.name,
                            status: "DESTROYED",
                            claimed: false,
                            destroyed_zone: shipTelemetry.zone || shipTelemetry.planet,
                          },
                          `HANGAR // ${shipSpec.name.toUpperCase()} DESTROYED`
                        )
                      }
                    >
                      Destroyed
                    </button>
                  )}
                  {(!configuredShipName || shipSpec.name.toLowerCase() !== configuredShipName.toLowerCase()) && (
                    <button
                      className="shipyard-chip-btn active"
                      title={`Set ${shipSpec.name} as your active ship`}
                      onClick={() =>
                        void handleHangarAction(
                          { action: "set_active", ship: shipSpec.name },
                          `ACTIVE SHIP // ${shipSpec.name.toUpperCase()}`
                        )
                      }
                    >
                      Set Active
                    </button>
                  )}
                  <button
                    className="shipyard-chip-btn"
                    title="Remove ship from My Hangar"
                    aria-label="Remove ship from Hangar"
                    onClick={() =>
                      void handleHangarAction(
                        { action: "remove", ship: shipSpec.name },
                        `HANGAR // REMOVED ${shipSpec.name.toUpperCase()}`
                      )
                    }
                  >
                    <X size={10} />
                  </button>
                </div>
              </>
            ) : (
              <>
                <span className="hangar-bar-text" style={{ opacity: 0.72 }}>
                  Catalog preview (not in My Hangar)
                </span>
                <button
                  className="shipyard-chip-btn active"
                  title={`Set ${shipSpec.name} as your active ship`}
                  onClick={() =>
                    void handleHangarAction(
                      { action: "set_active", ship: shipSpec.name },
                      `ACTIVE SHIP // ${shipSpec.name.toUpperCase()}`
                    )
                  }
                >
                  Set Active
                </button>
                <button
                  className="shipyard-chip-btn"
                  onClick={() =>
                    void handleHangarAction(
                      { action: "add", ship: shipSpec.name, location: shipTelemetry.planet || "Crusader" },
                      `HANGAR // ADDED ${shipSpec.name.toUpperCase()}`
                    )
                  }
                >
                  + Add
                </button>
              </>
            )}
          </div>
        )}

        {/* Minimal Category & Active Subtype Filters */}
        <div className="drawer-filter-pills">
          {["All", "WeaponGun", "Shield", "QuantumDrive", "PowerPlant", "Cooler", "Missile", "Utility"].map((cat) => (
            <button
              key={cat}
              className={`shipyard-chip-btn ${category === cat ? "active" : ""}`}
              onClick={() => {
                setCategory(cat);
                if (cat !== "WeaponGun") setSubType("");
              }}
            >
              {cat === "WeaponGun"
                ? "Guns"
                : cat === "QuantumDrive"
                ? "QT"
                : cat === "PowerPlant"
                ? "Power"
                : cat === "Cooler"
                ? "Cool"
                : cat === "Missile"
                ? "Missiles"
                : cat}
            </button>
          ))}
        </div>

        {category === "WeaponGun" && (
          <div className="drawer-sub-pills">
            {[
              { label: "All", val: "" },
              { label: "Laser Can", val: "Laser Cannon" },
              { label: "Laser Rep", val: "Laser Repeater" },
              { label: "Ballistic Can", val: "Ballistic Cannon" },
              { label: "Gatling", val: "Ballistic Gatling" },
              { label: "Distortion", val: "Distortion" },
            ].map((st) => (
              <button
                key={st.label}
                className={`shipyard-chip-btn ${subType === st.val ? "active" : ""}`}
                onClick={() => setSubType(st.val)}
              >
                {st.label}
              </button>
            ))}
          </div>
        )}

        <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
          <input
            className="shipyard-search-input"
            placeholder="Search weapons, shields, drives..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
          />
          {subType && (
            <button className="shipyard-chip-btn active" onClick={() => setSubType("")} title="Clear weapon subtype filter">
              {subType} <X size={10} />
            </button>
          )}
        </div>

        {statusError && <div className="shipyard-err">{statusError}</div>}

        {/* Upgrades Advisor Planet Banner (stays independent as the single master list) */}
        {shipSpec && drawerTab === "upgrades" && planetRanks.length > 0 && (
          <div className="drawer-planet-hint">
            <div style={{ display: "flex", alignItems: "center", gap: 5, fontSize: 10, color: "#5eead4", letterSpacing: "0.08em" }}>
              <Sparkles size={11} /> BEST UPGRADE HUBS FOR {(shipSpec?.name || "SHIP").toUpperCase()}
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 5 }}>
              {planetRanks.slice(0, 4).map((pr) => (
                <button
                  key={pr.planet}
                  className={`shipyard-chip-btn ${planetFilter === pr.planet ? "active" : ""}`}
                  onClick={() => setPlanetFilter((curP) => (curP === pr.planet ? "" : pr.planet))}
                >
                  {pr.planet} ({pr.upgrade_count})
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Component Cards List */}
        <div className="drawer-list">
          {displayedComponents.length === 0 ? (
            <div style={{ opacity: 0.6, fontSize: 11.5, padding: "14px 4px", textAlign: "center" }}>
              No components match this filter{planetFilter ? ` at ${planetFilter}` : ""}.
            </div>
          ) : (
            displayedComponents.map((comp) => {
              const shops = Array.isArray(comp.shops) ? comp.shops : [];
              const targetSlot =
                (activeSlot && activeSlot.category === comp.category ? activeSlot : null) ||
                slotGroups.find((s) => s.category === comp.category) ||
                null;
              const delta = deltaBadgeText(comp, targetSlot?.equipped_item || null);
              const bestShop =
                (planetFilter && shops.find((s) => (s.planet || "").toLowerCase() === planetFilter.toLowerCase())) ||
                shops[0];
              const isSelected = comp.name === selectedCompName || delta?.text === "EQUIPPED";

              return (
                <div key={comp.uuid || comp.name} className={`comp-card ${isSelected ? "active" : ""}`}>
                  <div className="comp-row1">
                    <div className="comp-title">
                      <span>{comp.name}</span>
                      <span className="comp-sz">S{comp.size}</span>
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
                      {delta && (
                        <span className={`comp-delta ${delta.pos ? "pos" : "neg"}`}>{delta.text}</span>
                      )}
                    </div>
                  </div>
                  <div className="comp-row2">
                    <span>{comp.sub_type || comp.category} · {primaryMetricText(comp)}</span>
                  </div>
                  <div className="comp-row3">
                    <span className="comp-shop" title={bestShop?.terminal_name}>
                      {fmtAuec(bestShop?.price_auec || comp.lowest_price_auec || 0)}
                      {bestShop?.planet ? ` · ${bestShop.planet}` : ""}
                    </span>
                    <div style={{ display: "flex", gap: 4 }}>
                      <button
                        className="shipyard-chip-btn"
                        onClick={() => void handleEquip(comp, false, "preview")}
                        title="Preview this component on your 3D ship loadout"
                      >
                        Swap
                      </button>
                      <button
                        className="shipyard-chip-btn comp-btn-owned"
                        onClick={() => void handleEquip(comp, false, "install")}
                        title="Save this component as currently owned/fitted on your ship"
                      >
                        Owned
                      </button>
                      <button
                        className="shipyard-chip-btn active"
                        onClick={() => void handleAddToCart(comp)}
                        title="Add to Upgrade Shopping List"
                      >
                        + List
                      </button>
                    </div>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>

      {/* === 4. BOTTOM-LEFT SLEEK COLLAPSIBLE SHOPPING LIST PILL === */}
      {importOpen && (
        <div
          className="modal-backdrop"
          style={{ zIndex: 45 }}
          onClick={() => setImportOpen(false)}
        >
          <div
            className="modal-panel"
            style={{ maxWidth: 520, padding: 16 }}
            onClick={(e) => e.stopPropagation()}
          >
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 8 }}>
              <div className="card-title" style={{ marginBottom: 0, display: "flex", alignItems: "center", gap: 6 }}>
                <Upload size={13} color="#5eead4" /> 1-Click Hangar Fleet Importer
              </div>
              <button className="btn icon-only" onClick={() => setImportOpen(false)} aria-label="Close Importer">
                <X size={13} />
              </button>
            </div>
            <div style={{ fontSize: 11, color: "var(--text-muted)", lineHeight: 1.45, marginBottom: 8 }}>
              Paste exported JSON from <strong>HangarXPLOR</strong>, <strong>Fleetyards</strong>, or <strong>Erkul</strong>, or list your ships one per line / comma-separated.
            </div>
            <div style={{ display: "flex", gap: 8, alignItems: "center", marginBottom: 8, flexWrap: "wrap" }}>
              <label className="shipyard-chip-btn active" style={{ cursor: "pointer" }}>
                <Upload size={10} /> Choose .json / .txt File
                <input
                  type="file"
                  accept=".json,.txt,.csv"
                  style={{ display: "none" }}
                  onChange={(e) => {
                    const f = e.target.files?.[0];
                    if (!f) return;
                    const reader = new FileReader();
                    reader.onload = () => setImportText(String(reader.result || ""));
                    reader.readAsText(f);
                  }}
                />
              </label>
              <span style={{ fontSize: 10, color: "#94a3b8" }}>Zero ships pre-loaded until you import.</span>
            </div>
            <textarea
              className="text-input"
              rows={5}
              style={{ width: "100%", fontFamily: "Consolas, monospace", fontSize: 11, marginBottom: 8 }}
              placeholder={'Cutlass Black, MISC Prospector, Anvil Carrack\n— OR paste HangarXPLOR [{"name": "..."}] JSON'}
              value={importText}
              onChange={(e) => setImportText(e.target.value)}
            />
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 6 }}>
              <button className="btn" onClick={() => setImportOpen(false)}>
                Close
              </button>
              <button
                className="btn active"
                disabled={importBusy || !importText.trim()}
                onClick={() => void handleImportFleet()}
              >
                {importBusy ? "Importing..." : "Import Into My Hangar"}
              </button>
            </div>
            {importResult && (
              <div
                style={{
                  marginTop: 8,
                  fontSize: 11,
                  color: importResult.ok ? "#6ee7b7" : "#fca5a5",
                  lineHeight: 1.4,
                }}
              >
                {importResult.ok
                  ? `Imported ${importResult.imported_count} ship(s) into My Hangar.${
                      importResult.unmatched?.length
                        ? ` Unmatched: ${importResult.unmatched.join(", ")}`
                        : ""
                    }`
                  : importResult.error || "No ships matched."}
              </div>
            )}
          </div>
        </div>
      )}

      {(cart.length > 0 || cartOpen) && (
        <div className="shipyard-cart-dock">
          <button
            className="shipyard-cart-pill"
            onClick={() =>
              setCartOpen((v) => {
                const next = !v;
                if (next) {
                  setSelectedSlotId((sel) => {
                    const activeSlot = shipSpec?.slot_groups?.find((s) => s.group_id === sel);
                    return activeSlot?.callout_side === "left" ? "" : sel;
                  });
                }
                return next;
              })
            }
          >
            <ShoppingBag size={13} color="#5eead4" />
            <span>
              SHOPPING LIST · {unpurchased.length} {unpurchased.length === 1 ? "ITEM" : "ITEMS"}
              {totalCartAuec > 0 ? ` · ${fmtAuec(totalCartAuec)}` : ""}
            </span>
          </button>

          {cartOpen && (
            <div className="shipyard-cart-panel">
              <div className="cart-panel-head">
                <span>UPGRADE SHOPPING LIST</span>
                <div style={{ display: "flex", gap: 6 }}>
                  {cart.length > 0 && (
                    <button
                      className="shipyard-chip-btn"
                      onClick={() => void handleCartAction({ action: "clear", only_purchased: false })}
                      title="Clear shopping list"
                    >
                      <Trash2 size={10} /> Clear
                    </button>
                  )}
                  <button className="shipyard-chip-btn" onClick={() => setCartOpen(false)}>
                    <X size={10} />
                  </button>
                </div>
              </div>

              {cart.length === 0 ? (
                <div style={{ fontSize: 11, opacity: 0.65, padding: "8px 0" }}>
                  No upgrades queued yet. Ask Aether or click + List on any part.
                </div>
              ) : (
                <div className="cart-groups">
                  {groupedCart.map(([planet, items]) => (
                    <div key={planet} className="cart-planet-group">
                      <div className="cart-planet-head">
                        <span>{planet.toUpperCase()}</span>
                        <button
                          className="shipyard-chip-btn"
                          onClick={() => void plotShopRoute(planet)}
                          title={`Plot Quantum Route to ${planet}`}
                        >
                          <Navigation size={10} /> Route
                        </button>
                      </div>
                      {items.map((it) => (
                        <div key={it.id} className={`cart-item-row ${it.purchased ? "done" : ""}`}>
                          <div className="cart-item-top">
                            <button
                              className={`cart-check ${it.purchased ? "checked" : ""}`}
                              onClick={() =>
                                void handleCartAction({
                                  action: "toggle",
                                  id: it.id,
                                  install_on_ship: !it.purchased,
                                })
                              }
                              aria-label={`Toggle ${it.item_name}`}
                              title={it.purchased ? "Mark unpurchased" : "Mark purchased & install onto your ship profile"}
                            >
                              {it.purchased && <Check size={10} />}
                            </button>
                            <div className="cart-item-name" title={`${it.quantity}× ${it.item_name}`}>
                              {it.quantity}× {it.item_name}
                            </div>
                            <span className="cart-item-price">{fmtAuec(it.total_price_auec)}</span>
                          </div>
                          <div className="cart-item-bottom">
                            <div className="cart-item-sub" title={it.shop_name}>{it.shop_name}</div>
                            <div className="cart-item-actions">
                              <button
                                className="shipyard-chip-btn"
                                onClick={() =>
                                  void handleCartAction({
                                    action: "remind",
                                    id: it.id,
                                    remind_in_minutes: 15,
                                    remind_on_arrival: true,
                                  })
                                }
                                title="Remind me in 15 minutes"
                              >
                                <Clock size={10} /> +15m
                              </button>
                              <button
                                className={`shipyard-chip-btn ${it.remind_on_arrival ? "active" : ""}`}
                                onClick={() =>
                                  void handleCartAction({
                                    action: "remind",
                                    id: it.id,
                                    remind_on_arrival: !it.remind_on_arrival,
                                  })
                                }
                                title="Remind on planet arrival"
                              >
                                <Bell size={10} />
                              </button>
                            </div>
                          </div>
                        </div>
                      ))}
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
