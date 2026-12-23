export interface ShieldQuadrants {
  front: number;
  back: number;
  left: number;
  right: number;
}

export interface PlayerVitals {
  health_pct: number;
  oxygen_pct: number;
  hydration_pct: number;
  hunger_pct: number;
  heart_rate_bpm: number;
  body_temp_c: number;
  locomotion: string;
}

export type IffCategory = "party" | "friendly" | "hostile" | "unknown";

export interface RadarContact {
  contact_id: string;
  callsign?: string;
  ship_name: string;
  hostile: boolean;
  iff?: IffCategory | string;
  bearing_clock: string;
  distance_m: number;
  speed_mps: number;
  planet?: string;
  zone?: string;
  orbit_angle_rad?: number;
  orbit_radius?: number;
  locked?: boolean;
  telemetry_authority?: string;
}

export interface Sc50TelemetryExtras {
  api_schema_version?: string;
  operator_mode?: string;
  quantum_state?: string;
  quantum_spool_pct?: number;
  quantum_calibration_pct?: number;
  quantum_destination?: string;
  quantum_eta_sec?: number | null;
  quantum_remaining_m?: number | null;
  location_hierarchy?: string[];
  jurisdiction?: string;
  armistice_zone?: boolean;
  crime_stat?: number;
  tracked_contract_title?: string;
  tracked_contract_objective?: string;
  tracked_contract_progress?: string;
  external_temp_c?: number | null;
  radiation_rate?: number | null;
  breathable_atmosphere?: boolean | null;
  game_state?: string;
  menu_open?: boolean;
  game_mode?: string;
  client_fps?: number | null;
  server_fps?: number | null;
  ping_ms?: number | null;
  shard_id?: string;
  shard_name?: string;
}

export interface ShipTelemetry {
  timestamp: number;
  source: string;
  zone: string;
  planet: string;
  speed_mps: number;
  vertical_speed_mps: number;
  radar_altitude_m: number;
  pitch_deg: number;
  roll_deg: number;
  yaw_deg: number;
  g_force: number;
  hydrogen_fuel_pct: number;
  quantum_fuel_pct: number;
  hull_pct: number;
  shields: ShieldQuadrants;
  master_mode: "SCM" | "NAV" | string;
  landing_gear_down: boolean;
  exterior_lights_on: boolean;
  vtol_enabled: boolean;
  doors_open: boolean;
  quantum_spooling: boolean;
  in_quantum?: boolean;
  flight_assist: boolean;
  cruise_control?: boolean;
  mining_mode?: boolean;
  power_allocation?: string;
  power_state?: ShipPowerState;
  gimbal_mode?: string;
  decoy_count?: number;
  noise_count?: number;
  under_fire: boolean;
  alert_level: "NOMINAL" | "CAUTION" | "COMBAT" | string;
  vitals: PlayerVitals;
  radar_contacts?: RadarContact[];
  sc50?: Sc50TelemetryExtras;
}

export interface PowerAnnunciatorStatus {
  pwr: number;
  wpn: number;
  thr: number;
  shld: number;
  cool: number;
  qdrv: number;
}

export interface ShipPowerState {
  master_on: boolean;
  throttle_pct: number;
  preset: string;
  weapons_on: boolean;
  thrusters_on: boolean;
  shields_on: boolean;
  coolers_on?: boolean;
  life_support_on?: boolean;
  gravity_generators_on?: boolean;
  sensors_on?: boolean;
  shield_emitters_on?: boolean;
  weapons_pct: number;
  thrusters_pct: number;
  shields_pct: number;
  weapons_pips: number;
  thrusters_pips: number;
  shields_pips: number;
  max_pips_per_sys: number;
  total_pip_pool: number;
  shield_bias: string;
  telemetry_authority: string;
  annunciators?: PowerAnnunciatorStatus;
}

export interface AllyShipState {
  callsign: string;
  pilot_name: string;
  ship_name: string;
  ship_class: string;
  squad: string;
  role: string;
  planet: string;
  zone: string;
  orbit_angle_rad: number;
  orbit_radius: number;
  shields_pct: number;
  hull_pct: number;
  fuel_pct: number;
  quantum_fuel_pct?: number;
  shield_front_pct?: number;
  shield_back_pct?: number;
  shield_left_pct?: number;
  shield_right_pct?: number;
  ammo_pct?: number;
  health_pct?: number;
  oxygen_pct?: number;
  missiles_remaining?: number;
  missiles_max?: number;
  weapons_summary?: string;
  missiles_summary?: string;
  shields_summary?: string;
  power_summary?: string;
  telemetry_authority?: string;
  status: string;
  under_fire: boolean;
  incoming_missile?: boolean;
  incapacitated?: boolean;
  shard_id?: string;
  kos_alert_handle?: string;
  rally_planet?: string;
  rally_zone?: string;
  rally_note?: string;
  last_seen: number;
  relay_source: string;
}

export interface RallyPinData {
  planet: string;
  zone: string;
  note?: string;
  set_by?: string;
  timestamp?: number;
  source?: string;
}

export interface RefineryJobItem {
  id: string;
  station: string;
  ore_name: string;
  method: string;
  scu: number;
  ready_at?: number;
  remaining_sec: number;
  formatted?: string;
  ready: boolean;
}

export interface CombatAutopsyEvent {
  id?: string;
  kind: string;
  zone?: string;
  planet?: string;
  killer?: string;
  raw_killer?: string;
  handle?: string;
  autopsy_kind?: string;
  is_player_killer?: boolean;
  vehicle_class?: string;
  cause?: string;
  timestamp?: number;
  summary: string;
}

export interface HoloRouteDescriptor {
  system: "Stanton" | "Pyro" | "Nyx" | string;
  from_node: string;
  to_node: string;
  distance_gm: number;
  eta_label: string;
  via_jump_point: boolean;
  fuel_ok: boolean;
}

export interface HoloLocationDossier {
  loc_key?: string;
  name: string;
  kind: string;
  star_system: string;
  parent_body: string;
  orbit_anchor: string;
  pad_sizes: string;
  services: string[];
  faction_or_owner: string;
  has_quantum_marker?: boolean;
  summary: string;
}

export interface DeathMarker {
  planet: string;
  zone: string;
  raw_zone?: string;
  killer: string;
  weapon?: string;
  timestamp: number;
}

export interface TelemetryEvent {
  event_id: string;
  event_type: string;
  severity: string;
  summary: string;
  timestamp: number;
}

export interface PendingConfirmation {
  token: string;
  kind?: "destructive" | "model_switch" | string;
  action_id: string;
  display_label?: string;
  detail_badge?: string;
  parameters?: Record<string, any>;
  created_at: number;
}

export interface RetrievedMemoryHit {
  id: string;
  domain: string;
  truth_class: string;
  provenance: string;
  content: string;
  bm25_rank?: number | null;
  vector_score?: number;
  rrf_score?: number;
}

export interface ActionReceipt {
  id: string;
  action_id: string;
  status: string;
  reason: string;
  source: string;
  created_at: number;
  confirmation_token?: string;
}

export interface ChatMessage {
  id: string;
  role: "user" | "assistant" | "alert";
  content: string;
  mood?: string;
  provider?: string;
  injectionFlagged?: boolean;
  retrieved?: RetrievedMemoryHit[];
  receipts?: ActionReceipt[];
  timestamp: number;
}

export interface VoiceOption {
  voice_id: string;
  name: string;
  display_name?: string;
  accent: string;
  gender: string;
  category: string;
}

export interface LLMModelOption {
  id: string;
  name: string;
  detail: string;
  category?: string;
  tags?: string[];
  supports_tools?: boolean;
  price_label?: string;
  context_length?: number;
}

export interface HeartbeatState {
  count: number;
  last_ok: boolean;
  last_at: number | null;
  client_version: string | null;
  mod_id: string;
  interval_sec: number;
  last_error: string | null;
}

export interface Player2Status {
  api_online: boolean;
  base_url?: string;
  mod_id?: string;
  client_version: string | null;
  heartbeat?: HeartbeatState;
  joules: number | null;
  patron_tier: string | null;
  elevenlabs_voices_count: number;
  mcp_online: boolean;
  mcp_server: string | null;
}

export type OrbStyle = "dissolved_atoms" | "classic_aether" | "quantum_nebula" | "tars_lattice";

export interface PersonaProfile {
  ai_name: string;
  pilot_name: string;
  archetype?: string;
  quirk?: string;
  tone: string;
  verbosity: string;
  question_style: string;
  humor_style: string;
  custom_rules: string;
  persona_summary: string;
  calibrated: boolean;
  seed_locked?: boolean;
  humor_pct?: number;
  honesty_pct?: number;
  sass_pct?: number;
  skepticism_pct?: number;
  verbosity_pct?: number;
  loyalty_pct?: number;
}

export interface CalibrationStep {
  id: string;
  label: string;
  status: "RUNNING" | "OK" | "WARN";
  detail: string;
  progress: number;
  timestamp: number;
}

export interface CalibrationResult {
  status: string;
  briefing: string;
  provider_used: string;
  duration_sec: number;
  steps: CalibrationStep[];
}

export interface SpotifyStatus {
  mode: "spotify_web_api" | "local_launcher" | string;
  oauth_connected: boolean;
  client_id_set: boolean;
  redirect_uri: string;
  platform: string;
}

export interface GameLinkStatus {
  state: "red" | "yellow" | "green";
  status: string;
  exe_configured: boolean;
  exe_path: string;
  exe_running: boolean;
  exe_pid: number | null;
  grpc_env_enabled: boolean;
  api_connected: boolean;
  grpc_target: string;
  api_version?: string;
  auth_status?: string;
  stream_connected?: boolean;
  frames_received?: number;
  triggerable_actions_count?: number;
  proto_loaded?: boolean;
  label: string;
  detail: string;
  override?: string | null;
}

export interface ClockInfo {
  mode: string;
  offset_minutes: number;
  label: string;
  iso: string;
  readable: string;
  time_12h: string;
  time_24h: string;
  epoch: number;
}

export interface HosasDeviceInfo {
  name: string;
  vendor_id: string;
  product_id: string;
  is_vkb: boolean;
  button_count: number;
}

export interface HosasStatus {
  supported: boolean;
  listener_running: boolean;
  device_count: number;
  devices: HosasDeviceInfo[];
  bound_ptt_device: string;
  bound_ptt_button: number;
  last_pressed?: {
    device_name: string;
    button: number;
    pressed: boolean;
  } | null;
}

export interface P2pPeerRecord {
  addr: string;
  peer_id: string;
  callsign: string;
  ship_name: string;
  planet: string;
  zone: string;
  shields_pct: number;
  hull_pct: number;
  fuel_pct: number;
  master_mode: string;
  status: string;
  packets_rx: number;
  last_seen_epoch: number;
}

export interface P2pMeshStatus {
  active: boolean;
  room_token?: string;
  invite_code?: string;
  p2p_invite_token?: string;
  local_addr?: string;
  external_addr?: string;
  peer_id?: string;
  callsign?: string;
  peer_count?: number;
  peers?: P2pPeerRecord[];
  packets_sent?: number;
  packets_received?: number;
  auth_rejections?: number;
  replay_rejections?: number;
  rate_drop_count?: number;
  last_error?: string | null;
}

export interface UpdaterStatusInfo {
  repo?: string;
  current_version?: string;
  auto_update_check_enabled?: boolean;
  last_checked_at?: string | null;
  update_available?: boolean;
  latest_version?: string;
  release_url?: string;
  exe_download_url?: string;
  exe_size_bytes?: number;
  sha256_url?: string;
  notes_preview?: string;
  staged_ready?: boolean;
  staged_exe_path?: string;
  staged_sha256?: string;
  apply_cmd_path?: string;
  detail?: string;
  ok?: boolean;
}

export interface VisionScanResult {
  ok: boolean;
  eac_safe?: boolean;
  mode?: string;
  width?: number;
  height?: number;
  capture_ms?: number;
  ocr_ms?: number;
  line_count?: number;
  text_length?: number;
  economy_rows_saved?: number;
  mining_scan?: { matched: boolean; analysis?: Record<string, any> };
  terminal_scan?: { matched: boolean; location?: string; row_count?: number; rows?: any[] };
  detail?: string;
}

export interface CigApiSourceInfo {
  source: string;
  label: string;
  eac_safe: boolean;
  status: string;
  version_label: string;
  fingerprint: string;
  updated_at: number;
  detail: string;
  meta?: Record<string, any>;
}

export interface CigApiWatchStatus {
  watch_enabled: boolean;
  interval_minutes: number;
  checking: boolean;
  last_checked_at: string | null;
  last_error?: string | null;
  unread_count: number;
  breaking_unread_count: number;
  sources: CigApiSourceInfo[];
}

export interface CigApiChangeEvent {
  id: string;
  source: string;
  severity: "BREAKING" | "MINOR" | "INFO" | string;
  change_kind: "ADDED" | "MODIFIED" | "REMOVED" | "BUILD_UPDATE" | "BASELINE" | string;
  target_path: string;
  summary: string;
  old_value: string;
  new_value: string;
  detected_at: number;
  acknowledged: boolean;
}

export interface CigApiProtoPayload {
  available: boolean;
  version_label: string;
  fingerprint: string;
  updated_at: number;
  total_sc_proto_count: number;
  sc_proto_paths: string[];
  game_protos: Array<{
    name: string;
    package: string;
    syntax: string;
    dependencies: string[];
    services: Array<{
      name: string;
      methods: Array<{
        name: string;
        input_type: string;
        output_type: string;
        client_streaming: boolean;
        server_streaming: boolean;
      }>;
    }>;
    messages: any[];
    enums: any[];
  }>;
  proto_text: string;
}

export interface AetherConfigData {
  engine?: string;
  overlay_visible?: boolean;
  hosas?: HosasStatus;
  llm_provider: string;
  player2_base_url: string;
  player2_mcp_url: string;
  player2_game_key: string;
  player2_model: string;
  openrouter_api_key_set: boolean;
  openrouter_model: string;
  tts_provider: string;
  elevenlabs_voice_id: string;
  elevenlabs_model_id: string;
  elevenlabs_api_key_set: boolean;
  spotify_client_id?: string;
  spotify_redirect_uri?: string;
  spotify_status?: SpotifyStatus;
  telemetry_mode: string;
  grpc_target: string;
  grpc_passphrase_set?: boolean;
  grpc_stream?: {
    api_version?: string;
    auth_status?: string;
    stream_connected?: boolean;
    live_recent?: boolean;
    frames_received?: number;
    triggerable_actions_count?: number;
    last_error?: string;
  };
  star_citizen_exe_path?: string;
  proactive_alerts_enabled: boolean;
  tts_enabled: boolean;
  wake_word_enabled: boolean;
  barge_in_enabled?: boolean;
  barge_in_hold_ms?: number;
  barge_in_sensitivity_pct?: number;
  wake_followup_sec?: number;
  pilot_callsign: string;
  pilot_role?: string;
  pilot_squad?: string;
  ship_name: string;
  local_whisper?: {
    cli_path?: string;
    cli_ready?: boolean;
    model_path?: string;
    model_ready?: boolean;
    url?: string;
    ready?: boolean;
  };
  orb_style?: OrbStyle;
  gamelog_enabled?: boolean;
  keybind_bridge_enabled?: boolean;
  global_ptt_enabled?: boolean;
  global_ptt_key?: string;
  show_launcher_on_startup?: boolean;
  minimize_to_tray?: boolean;
  auto_duck_enabled?: boolean;
  auto_duck_level_pct?: number;
  duck_target_processes?: string[];
  radio_dsp_enabled?: boolean;
  vision_enabled?: boolean;
  vision_monitor_index?: number;
  p2p_auto_stun?: boolean;
  friend_code?: string;
  party_relay_mode?: string;
  custom_relay_url?: string;
  jev_enabled?: boolean;
  jev_model?: string;
  jev_active?: boolean;
  jev_diagnostics?: {
    total_calls?: number;
    ok_calls?: number;
    failed_calls?: number;
    total_cost_usd?: number;
    consecutive_failures?: number;
    circuit_open?: boolean;
    circuit_cooldown_sec?: number;
    last_decision?: any;
    last_error?: string | null;
  };
  auto_update_check_enabled?: boolean;
  api_watch_enabled?: boolean;
  api_watch_interval_minutes?: number;
  api_watcher?: CigApiWatchStatus;
  tray?: {
    supported: boolean;
    tray_active: boolean;
    main_visible: boolean;
    minimize_to_tray: boolean;
    overlay_visible: boolean;
  };
  p2p?: P2pMeshStatus;
  updater?: UpdaterStatusInfo;
  persona: PersonaProfile;
  game_link?: GameLinkStatus;
  gamelog?: {
    available: boolean;
    path: string;
    pilot_handle: string;
    detected_shard?: string;
    shard_label?: string;
    detected_build?: string;
    detected_ship: string;
    detected_planet: string;
    detected_zone: string;
    in_quantum?: boolean;
    last_death?: DeathMarker | null;
    recent_combat_events?: CombatAutopsyEvent[];
    events_parsed: number;
  };
  keybinds?: {
    xml_found: boolean;
    xml_path: string;
    profile_name: string;
    devices: string[];
    custom_rebinds_count: number;
    kb_unbound_hosas_only_count: number;
    ptt_key: string;
    ptt_conflicts: string[];
    bindings: Array<{
      action_id: string;
      label?: string;
      supported: boolean;
      dispatchable: boolean;
      source: string;
      combo: string;
      key_label: string;
      hosas_bindings: string[];
      sc_action: string;
    }>;
  };
  timers?: {
    quantanium: { active: boolean; remaining_sec: number; formatted: string; scu: number };
    refinery_jobs: RefineryJobItem[];
  };
  clock?: ClockInfo;
  codex_count?: number;
  mood?: string;
  grpc_status?: {
    target: string;
    port_open: boolean;
    proto_loaded: boolean;
    last_error: string | null;
  };
  player2_status?: Player2Status;
}

export interface LauncherPingResult {
  ok: boolean;
  provider: string;
  model: string;
  latency_ms: number;
  status_code?: number;
  reply_preview?: string;
  detail: string;
  joules?: number | null;
  client_version?: string | null;
}

export interface LauncherPreflightData {
  version: string;
  is_frozen_exe: boolean;
  exe_path: string;
  data_dir: string;
  db_path: string;
  show_launcher_on_startup: boolean;
  desktop_shortcut_exists: boolean;
  desktop_shortcut_path: string;
  start_menu_shortcut_exists: boolean;
  spa_dist_ready: boolean;
  api_doc_ready: boolean;
  codex_count: number;
  install?: {
    recommended_install_dir: string;
    installed_dir: string;
    installed_exe_path: string;
    installed_exe_exists: boolean;
    running_from_install_dir: boolean;
    portable_data_active: boolean;
    source_exe_ready: boolean;
    source_exe_path: string;
    appdata_vault_dir: string;
  };
  star_citizen: {
    game_link: GameLinkStatus;
    gamelog: AetherConfigData["gamelog"];
    keybinds: AetherConfigData["keybinds"];
  };
  ai_provider: {
    active: string;
    player2_base_url: string;
    player2_model: string;
    player2_online: boolean;
    player2_joules: number | null;
    player2_version: string | null;
    openrouter_key_set: boolean;
    openrouter_model: string;
  };
  voice: {
    tts_provider: string;
    tts_enabled: boolean;
    elevenlabs_voice_id: string;
    elevenlabs_key_set: boolean;
  };
}

export interface ShopListing {
  terminal_id: number;
  terminal_name: string;
  location_name: string;
  planet: string;
  system: string;
  price_auec: number;
}

export interface ComponentStats {
  burst_dps: number;
  sustained_dps: number;
  alpha_damage: number;
  rpm: number;
  projectile_speed: number;
  range_m: number;
  ammo_capacity: number;
  shield_hp: number;
  shield_regen: number;
  downed_delay_s: number;
  qt_speed_mms: number;
  qt_spool_s: number;
  qt_fuel_scu_gm: number;
  travel_10gm_s: number;
  power_gen: number;
  cooling_gen: number;
}

export interface ShipComponentItem {
  uuid: string;
  slug: string;
  name: string;
  category: string;
  sub_type: string;
  size: number;
  grade: string;
  class_name: string;
  manufacturer: string;
  stats: ComponentStats;
  shops: ShopListing[];
  lowest_price_auec: number;
}

export interface ShipHardpointSlot {
  group_id: string;
  label: string;
  category: string;
  count: number;
  max_size: number;
  anchor_3d: [number, number, number];
  callout_side: string;
  stock_item: ShipComponentItem | null;
  equipped_item: ShipComponentItem | null;
  modified: boolean;
  best_upgrade: ShipComponentItem | null;
  local_upgrade: ShipComponentItem | null;
  upgrade_note: string;
}

export interface ShipAggregateStats {
  total_burst_dps: number;
  shield_hp: number;
  shield_regen: number;
  qt_speed_mms: number;
  qt_10gm_s: number;
  power_gen: number;
  cooling_gen: number;
}

export interface ShipSpecData {
  slug: string;
  name: string;
  class_name: string;
  manufacturer: string;
  role: string;
  chassis_archetype: string;
  dimensions: [number, number, number];
  hull_hp: number;
  scm_mps: number;
  nav_max_mps: number;
  cargo_scu: number;
  crew_max: number;
  source: string;
  slot_groups: ShipHardpointSlot[];
  base_totals: ShipAggregateStats;
  current_totals: ShipAggregateStats;
  modified_slots: number;
  available_ships: string[];
}

export interface ShoppingListItem {
  id: string;
  ship_slug: string;
  ship_name: string;
  slot_group: string;
  item_uuid: string;
  item_name: string;
  category: string;
  sub_type: string;
  size: number;
  quantity: number;
  unit_price_auec: number;
  total_price_auec: number;
  planet: string;
  shop_name: string;
  notes: string;
  remind_on_arrival: boolean;
  remind_at_epoch: number | null;
  purchased: boolean;
  created_at: number;
}

export interface ShipyardCommand {
  id: number;
  action: string;
  ship_name?: string;
  focus_slot?: string;
  tab?: "upgrades" | "catalog";
  filter?: {
    category?: string;
    sub_type?: string;
    planet?: string;
    max_size?: number | null;
    query?: string;
  };
  open_cart?: boolean;
  refresh?: boolean;
}

// === v0.5.1 Extended Shipyard Telemetry & 3-Layer Hangar Profiles ===
export interface HangarShipSummary {
  ship_slug: string;
  ship_name: string;
  slots_modified: number;
  updated_at?: number;
}

export interface VehicleCatalogEntry {
  slug: string;
  name: string;
  manufacturer: string;
  role: string;
  size: string;
}

export interface ComponentStats {
  missile_damage?: number;
  missile_signal?: string;
  missile_lock_s?: number;
  mining_power?: number;
  mining_range_m?: number;
  mining_resistance_mod?: number;
  mining_instability_mod?: number;
  power_draw?: number;
  em_sig?: number;
  ir_sig?: number;
}

export interface ShipHardpointSlot {
  installed_item?: ShipComponentItem | null;
  has_custom_installed?: boolean;
  has_planned_swap?: boolean;
  min_size?: number;
  exact_size_only?: boolean;
}

export interface HangarShipEntry {
  ship_slug: string;
  ship_name: string;
  nickname?: string;
  status: "ACTIVE" | "STORED" | "DESTROYED" | "CLAIMING" | "UNKNOWN" | string;
  claimed: boolean;
  location: string;
  destroyed_at?: number | null;
  destroyed_age_sec?: number | null;
  destroyed_zone?: string;
  destroyed_reason?: string;
  claim_started_at?: number | null;
  claim_ready_at?: number | null;
  claim_remaining_sec?: number;
  claim_formatted?: string;
  claim_expedited?: boolean;
  hardpoint_summary?: string;
  slots_modified?: number;
}

export interface ShipAggregateStats {
  total_sustained_dps?: number;
  total_alpha_damage?: number;
  missile_damage_total?: number;
  qt_max_range_gm?: number;
  power_draw_est?: number;
  em_signature?: number;
  ir_signature?: number;
  pip_speeds?: number[];
  pip_mismatch_warning?: string | null;
}

export interface ShipSpecData {
  pitch_deg_s?: number;
  yaw_deg_s?: number;
  roll_deg_s?: number;
  h2_fuel_capacity?: number;
  qt_fuel_capacity?: number;
  qt_base_range_m?: number;
  base_ir?: number;
  base_em?: number;
  installed_totals?: ShipAggregateStats;
  installed_slots?: number;
  planned_slots?: number;
  saved_hangar_ships?: HangarShipSummary[];
  owned_hangar_ships?: HangarShipEntry[];
  hangar_status?: HangarShipEntry | null;
  hardpoint_envelope?: string;
  all_ships_catalog?: VehicleCatalogEntry[];
}

export interface PartyFriend {
  friend_code: string;
  nickname: string;
  last_callsign?: string;
  last_ship?: string;
  last_zone?: string;
  last_seen_at?: number;
  added_at?: number;
}

export interface PendingPartyInvite {
  invite_id: string;
  sender_callsign: string;
  sender_pilot_name: string;
  sender_friend_code: string;
  party_invite_code: string;
  relay_url: string;
  timestamp: number;
}

export interface PartyLobbyStatus {
  active: boolean;
  connected?: boolean;
  simulated?: boolean;
  role?: string;
  invite_code?: string;
  invite_code_masked?: string;
  room_token_short?: string;
  relay_url?: string;
  active_broker?: string;
  peer_id?: string;
  peer_count?: number;
  peers?: Array<{
    peer_id: string;
    callsign: string;
    pilot_name?: string;
    ship_name: string;
    ship_class?: string;
    squad?: string;
    role?: string;
    planet?: string;
    zone: string;
    shard_id?: string;
    status: string;
    shields_pct?: number;
    shield_front_pct?: number;
    shield_back_pct?: number;
    shield_left_pct?: number;
    shield_right_pct?: number;
    hull_pct?: number;
    fuel_pct?: number;
    quantum_fuel_pct?: number;
    ammo_pct?: number;
    health_pct?: number;
    oxygen_pct?: number;
    missiles_remaining?: number;
    missiles_max?: number;
    weapons_summary?: string;
    missiles_summary?: string;
    shields_summary?: string;
    power_summary?: string;
    telemetry_authority?: string;
    under_fire?: boolean;
    incoming_missile?: boolean;
    incapacitated?: boolean;
    last_seen?: number;
  }>;
  packets_sent?: number;
  packets_received?: number;
  packets_rejected?: number;
  last_error?: string | null;
}

export interface PartyStatusData {
  ok: boolean;
  my_friend_code: string;
  pilot_callsign: string;
  pilot_role?: string;
  pilot_squad?: string;
  party_relay_mode: string;
  custom_relay_url?: string;
  rally_pin?: RallyPinData | null;
  active_kos_broadcast?: string;
  inbox_connected: boolean;
  inbox?: {
    active?: boolean;
    connected?: boolean;
    active_broker?: string;
    last_error?: string | null;
    pending_count?: number;
  };
  lobby: PartyLobbyStatus;
  p2p: P2pMeshStatus;
  friends: PartyFriend[];
  pending_invites: PendingPartyInvite[];
  local_location?: {
    planet?: string;
    zone?: string;
    ship_name?: string;
    shard_id?: string;
    in_quantum?: boolean;
  };
}
