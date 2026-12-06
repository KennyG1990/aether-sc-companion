//! Star Citizen Deep Ship Capabilities, Dimensions & Carrier/Bay Fitment Engine
//! - Seeds 90+ Star Citizen spacecraft & ground vehicles into SQLite `universe_vehicles`
//! - Syncs live dimensions, pad sizes, SCU, crew, and concept/flight-ready status from UEX 2.0 (`/2.0/vehicles`)
//! - Evaluates deterministic ship-in-ship & vehicle-in-ship fitment for Carrack, Liberator, Idris, Polaris, C2/M2/A2, 890 Jump, Odyssey, Galaxy, Ironclad, Kraken, Starlancer, Constellation, Corsair, Cutlass, etc.

use crate::integrations::atlas::slugify_loc;
use crate::rag::store::{MemoryStore, UniverseVehicleRow};
use serde_json::{json, Value};

fn veh(
    name: &str,
    manufacturer: &str,
    role: &str,
    size_class: &str,
    pad_size_num: i32,
    dims: [f64; 3], // [length_m, beam_m, height_m]
    cargo_scu: i64,
    crew: [i32; 2],
    is_ground: bool,
    status: &str,
) -> UniverseVehicleRow {
    UniverseVehicleRow {
        vehicle_key: slugify_loc(name),
        name: name.to_string(),
        manufacturer: manufacturer.to_string(),
        role: role.to_string(),
        size_class: size_class.to_string(),
        pad_size_num,
        length_m: dims[0],
        beam_m: dims[1],
        height_m: dims[2],
        cargo_scu,
        crew_min: crew[0],
        crew_max: crew[1],
        is_ground_vehicle: is_ground,
        production_status: status.to_string(),
        pledge_usd: 0.0,
        auec_price: 0,
        source: "builtin".to_string(),
        updated_at: 0.0,
    }
}

pub fn builtin_vehicles_seed() -> Vec<UniverseVehicleRow> {
    vec![
        // === GROUND VEHICLES & EXO-SUITS ===
        veh("Argo ATLS", "Argo Astronautics", "Cargo Power Suit", "Ground", 0, [1.8, 1.5, 2.8], 0, [1, 1], true, "flight_ready"),
        veh("Argo ATLS GEO", "Argo Astronautics", "Mining Power Suit", "Ground", 0, [1.8, 1.6, 2.9], 0, [1, 1], true, "flight_ready"),
        veh("Mirai Pulse", "Mirai", "Hoverbike", "Ground", 0, [3.0, 1.1, 1.1], 0, [1, 1], true, "flight_ready"),
        veh("Greycat PTV", "Greycat Industrial", "Utility Buggy", "Ground", 0, [3.2, 2.0, 1.5], 0, [1, 2], true, "flight_ready"),
        veh("Greycat STV", "Greycat Industrial", "Sport Ground Vehicle", "Ground", 0, [4.2, 2.3, 1.6], 0, [1, 2], true, "flight_ready"),
        veh("Greycat Mule", "Greycat Industrial", "Ground Cargo Loader", "Ground", 0, [4.6, 2.7, 2.4], 1, [1, 1], true, "flight_ready"),
        veh("Greycat ROC", "Greycat Industrial", "Surface Mining Vehicle", "Ground", 0, [4.5, 2.6, 3.2], 0, [1, 1], true, "flight_ready"),
        veh("Greycat ROC-DS", "Greycat Industrial", "Dual-Crew Mining Vehicle", "Ground", 0, [7.2, 3.4, 3.6], 0, [1, 2], true, "flight_ready"),
        veh("Greycat MTC", "Greycat Industrial", "Armored Tactical Rover", "Ground", 0, [6.5, 3.4, 2.8], 0, [1, 2], true, "flight_ready"),
        veh("Drake Dragonfly", "Drake Interplanetary", "Open-Canopy Hoverbike", "Ground", 0, [5.5, 2.0, 1.4], 0, [1, 2], true, "flight_ready"),
        veh("Aopoa Nox", "Aopoa", "Racing Hoverbike", "Ground", 0, [5.5, 2.0, 1.5], 0, [1, 1], true, "flight_ready"),
        veh("Consolidated Outland HoverQuad", "Consolidated Outland", "Hoverbike", "Ground", 0, [3.7, 1.7, 1.2], 0, [1, 1], true, "flight_ready"),
        veh("Tumbril Cyclone", "Tumbril Land Systems", "Reconnaissance Buggy", "Ground", 0, [6.0, 3.4, 2.6], 1, [1, 2], true, "flight_ready"),
        veh("RSI Ursa Rover", "Roberts Space Industries", "Exploration Armored Rover", "Ground", 0, [8.0, 5.2, 3.5], 4, [1, 6], true, "flight_ready"),
        veh("RSI Ursa Medivac", "Roberts Space Industries", "Mobile Medical Rover (Tier 3)", "Ground", 0, [8.0, 5.2, 3.5], 0, [1, 4], true, "flight_ready"),
        veh("RSI Lynx", "Roberts Space Industries", "Luxury Rover", "Ground", 0, [8.0, 5.2, 3.5], 2, [1, 4], true, "flight_ready"),
        veh("Tumbril Storm", "Tumbril Land Systems", "Light Tank", "Ground", 0, [8.6, 5.6, 3.4], 0, [1, 1], true, "flight_ready"),
        veh("Tumbril Nova", "Tumbril Land Systems", "Heavy Battle Tank", "Ground", 0, [16.0, 7.0, 5.0], 0, [1, 3], true, "flight_ready"),
        veh("Anvil Spartan", "Anvil Aerospace", "Armored Troop Transport", "Ground", 0, [14.5, 5.5, 4.6], 0, [1, 10], true, "flight_ready"),
        veh("Anvil Ballista", "Anvil Aerospace", "Mobile Anti-Air Missile Platform", "Ground", 0, [16.8, 5.6, 5.5], 0, [1, 2], true, "flight_ready"),
        veh("Anvil Centurion", "Anvil Aerospace", "Mobile Anti-Air Gun Platform", "Ground", 0, [15.5, 5.6, 5.0], 0, [1, 2], true, "flight_ready"),

        // === SNUBS & XXS SHIPS (PAD SIZE 1 / SNUB HANGARS) ===
        veh("Mirai Fury", "Mirai", "Snub Interceptor", "Snub", 1, [7.5, 7.0, 2.6], 0, [1, 1], false, "flight_ready"),
        veh("Kruger P-52 Merlin", "Kruger Intergalactic", "Snub Fighter", "Snub", 1, [12.0, 7.5, 2.5], 0, [1, 1], false, "flight_ready"),
        veh("Kruger P-72 Archimedes", "Kruger Intergalactic", "Snub Racer", "Snub", 1, [12.5, 7.5, 2.5], 0, [1, 1], false, "flight_ready"),
        veh("Argo MPUV Cargo", "Argo Astronautics", "Utility Shuttle", "Snub", 1, [9.5, 7.5, 4.0], 2, [1, 1], false, "flight_ready"),
        veh("Argo MPUV Tractor", "Argo Astronautics", "Utility Tractor Shuttle", "Snub", 1, [10.0, 7.5, 4.2], 16, [1, 1], false, "flight_ready"),
        veh("Origin 85X", "Origin Jumpworks", "Luxury Touring Runabout", "Snub", 1, [13.0, 9.5, 3.0], 0, [1, 2], false, "flight_ready"),
        veh("Origin M50", "Origin Jumpworks", "Interceptor Racer", "Snub", 1, [11.5, 10.5, 3.0], 0, [1, 1], false, "flight_ready"),
        veh("MISC Razor", "MISC", "Racing / Stealth Snub", "Snub", 1, [11.5, 8.2, 2.7], 0, [1, 1], false, "flight_ready"),
        veh("Anvil C8X Pisces Expedition", "Anvil Aerospace", "Snub Pathfinder Shuttle", "Snub", 1, [13.0, 10.3, 3.3], 4, [1, 3], false, "flight_ready"),
        veh("Anvil C8R Pisces Rescue", "Anvil Aerospace", "Medical Snub Shuttle (Tier 3 Bed)", "Snub", 1, [13.0, 10.3, 3.3], 0, [1, 2], false, "flight_ready"),

        // === XS SHIPS (PAD SIZE 2 — FITS ON LIBERATOR / POLARIS / IDRIS / 890 / ODYSSEY / KRAKEN) ===
        veh("Origin 100i", "Origin Jumpworks", "Starter Touring", "XS", 2, [19.0, 11.5, 4.0], 2, [1, 1], false, "flight_ready"),
        veh("Origin 125a", "Origin Jumpworks", "Light Fighter / Touring", "XS", 2, [19.0, 11.5, 4.0], 2, [1, 1], false, "flight_ready"),
        veh("Origin 135c", "Origin Jumpworks", "Light Freight", "XS", 2, [19.0, 11.5, 4.0], 6, [1, 1], false, "flight_ready"),
        veh("Anvil Arrow", "Anvil Aerospace", "Light Fighter (Folding Wings)", "XS", 2, [16.0, 12.0, 4.0], 0, [1, 1], false, "flight_ready"),
        veh("Aegis Gladius", "Aegis Dynamics", "Light Fighter", "XS", 2, [20.0, 17.0, 5.5], 0, [1, 1], false, "flight_ready"),
        veh("RSI Aurora MR", "Roberts Space Industries", "Starter Light Ship", "XS", 2, [18.5, 8.0, 4.0], 3, [1, 1], false, "flight_ready"),
        veh("Consolidated Outland Mustang Alpha", "Consolidated Outland", "Starter Light Ship", "XS", 2, [17.0, 13.0, 5.5], 4, [1, 1], false, "flight_ready"),
        veh("Drake Cutter", "Drake Interplanetary", "Starter Expedition", "XS", 2, [18.0, 12.0, 6.0], 4, [1, 1], false, "flight_ready"),
        veh("Crusader Intrepid", "Crusader Industries", "Starter Courier", "XS", 2, [21.0, 16.0, 5.0], 8, [1, 1], false, "flight_ready"),
        veh("Aegis Avenger Titan", "Aegis Dynamics", "Light Freight / Interceptor", "XS", 2, [22.5, 16.5, 5.5], 8, [1, 1], false, "flight_ready"),
        veh("Drake Buccaneer", "Drake Interplanetary", "Light Interceptor", "XS", 2, [20.0, 17.0, 5.0], 0, [1, 1], false, "flight_ready"),
        veh("Anvil Hawk", "Anvil Aerospace", "Light Bounty Hunter", "XS", 2, [17.5, 16.5, 5.0], 0, [1, 1], false, "flight_ready"),
        veh("Anvil F7A Hornet Mk II", "Anvil Aerospace", "Medium Carrier Fighter", "XS", 2, [24.0, 21.5, 5.0], 0, [1, 1], false, "flight_ready"),
        veh("Anvil F7C Hornet Mk II", "Anvil Aerospace", "Medium Fighter", "XS", 2, [24.0, 21.5, 5.0], 0, [1, 1], false, "flight_ready"),
        veh("Aegis Sabre", "Aegis Dynamics", "Stealth Medium Fighter", "XS", 2, [24.0, 24.0, 4.5], 0, [1, 1], false, "flight_ready"),
        veh("Aegis Sabre Firebird", "Aegis Dynamics", "Stealth Missile Fighter", "XS", 2, [24.0, 24.0, 4.5], 0, [1, 1], false, "flight_ready"),
        veh("Anvil Terrapin", "Anvil Aerospace", "Armored Pathfinder / Recon", "XS", 2, [19.5, 14.5, 6.0], 0, [1, 2], false, "flight_ready"),
        veh("Anvil Terrapin Medic", "Anvil Aerospace", "Armored Medical Rescue (Tier 2 Bed)", "XS", 2, [19.5, 14.5, 6.0], 0, [1, 2], false, "flight_ready"),
        veh("Banu Defender", "Banu", "Light / Medium Escort Fighter", "XS", 2, [28.5, 30.0, 5.5], 0, [1, 2], false, "flight_ready"),
        veh("RSI Scorpius", "Roberts Space Industries", "Heavy Fighter (Folding X-Wings)", "XS", 2, [23.5, 22.0, 5.0], 0, [1, 2], false, "flight_ready"),
        veh("Anvil F8C Lightning", "Anvil Aerospace", "Heavy Superiority Fighter", "XS", 2, [25.5, 25.5, 5.5], 0, [1, 1], false, "flight_ready"),
        veh("Aegis Eclipse", "Aegis Dynamics", "Stealth Torpedo Bomber", "XS", 2, [20.5, 22.0, 4.0], 0, [1, 1], false, "flight_ready"),
        veh("Drake Golem", "Drake Interplanetary", "Compact Ship Miner", "XS", 2, [18.5, 12.0, 5.5], 32, [1, 1], false, "flight_ready"),
        veh("MISC Prospector", "MISC", "Solo Mining Ship", "XS", 2, [24.0, 17.5, 7.0], 32, [1, 1], false, "flight_ready"),
        veh("Drake Vulture", "Drake Interplanetary", "Solo Salvage Ship", "XS", 2, [33.0, 16.0, 9.0], 12, [1, 1], false, "flight_ready"),
        veh("MISC Fortune", "MISC", "Solo Salvage Ship", "XS", 2, [24.5, 17.5, 7.0], 12, [1, 1], false, "flight_ready"),

        // === SMALL SHIPS (PAD SIZE 3) ===
        veh("Consolidated Outland Nomad", "Consolidated Outland", "Light Freight & Open Rover Truck Bed", "Small", 3, [26.5, 16.5, 8.0], 24, [1, 1], false, "flight_ready"),
        veh("Drake Cutlass Black", "Drake Interplanetary", "Multi-Role Medium Freight / Dropship", "Small", 3, [37.5, 26.5, 11.5], 46, [1, 2], false, "flight_ready"),
        veh("Drake Cutlass Red", "Drake Interplanetary", "Search & Rescue Ambulance (2x Tier 3 Medbeds)", "Small", 3, [37.5, 26.5, 11.5], 12, [1, 2], false, "flight_ready"),
        veh("Crusader C1 Spirit", "Crusader Industries", "Medium Freight / Courier", "Small", 3, [46.5, 44.0, 10.5], 64, [1, 2], false, "flight_ready"),
        veh("RSI Zeus Mk II CL", "Roberts Space Industries", "Medium Cargo Clipper", "Small", 3, [46.0, 32.0, 8.5], 128, [1, 3], false, "flight_ready"),
        veh("RSI Zeus Mk II ES", "Roberts Space Industries", "Medium Exploration", "Small", 3, [46.0, 32.0, 8.5], 32, [1, 3], false, "flight_ready"),
        veh("MISC Freelancer MAX", "MISC", "Enlarged Medium Freighter", "Small", 3, [38.0, 36.0, 9.5], 120, [1, 4], false, "flight_ready"),
        veh("MISC Hull A", "MISC", "Light External-Grid Hauler", "Small", 3, [30.0, 14.5, 9.5], 64, [1, 1], false, "flight_ready"),
        veh("Argo MOLE", "Argo Astronautics", "Multi-Crew Mining Ship (3x S2 Turrets)", "Small", 3, [38.5, 28.0, 10.0], 96, [1, 4], false, "flight_ready"),
        veh("Anvil Valkyrie", "Anvil Aerospace", "Armored Dropship & Vehicle Transport", "Small", 3, [38.0, 28.0, 9.5], 30, [1, 5], false, "flight_ready"),
        veh("Anvil Asgard", "Anvil Aerospace", "Heavy Armored Vehicle Dropship", "Small", 3, [42.0, 30.0, 11.0], 180, [1, 2], false, "flight_ready"),

        // === MEDIUM SHIPS (PAD SIZE 4) ===
        veh("Drake Corsair", "Drake Interplanetary", "Expedition Gunship", "Medium", 4, [55.0, 31.0, 15.0], 72, [1, 4], false, "flight_ready"),
        veh("RSI Constellation Andromeda", "Roberts Space Industries", "Multi-Crew Gunship / Freighter (Merlin Dock)", "Medium", 4, [61.2, 26.0, 14.0], 96, [1, 5], false, "flight_ready"),
        veh("RSI Constellation Taurus", "Roberts Space Industries", "Heavy Cargo Constellation", "Medium", 4, [69.2, 26.0, 14.0], 174, [1, 4], false, "flight_ready"),
        veh("RSI Constellation Aquila", "Roberts Space Industries", "Exploration Constellation (Merlin Dock)", "Medium", 4, [61.2, 26.0, 14.0], 96, [1, 4], false, "flight_ready"),
        veh("RSI Constellation Phoenix", "Roberts Space Industries", "Luxury Touring Constellation (Archimedes Dock)", "Medium", 4, [61.2, 26.0, 14.0], 80, [1, 4], false, "flight_ready"),
        veh("Crusader Mercury Star Runner", "Crusader Industries", "Data & Cargo Blockade Runner", "Medium", 4, [56.0, 51.0, 16.0], 114, [1, 3], false, "flight_ready"),
        veh("Origin 400i", "Origin Jumpworks", "Luxury Explorer (X1 Nose Garage)", "Medium", 4, [60.0, 32.0, 12.5], 42, [1, 3], false, "flight_ready"),
        veh("MISC Starlancer MAX", "MISC", "Deep-Space Cargo & Rover Hauler", "Medium", 4, [83.0, 50.0, 17.5], 224, [1, 4], false, "flight_ready"),
        veh("MISC Starlancer TAC", "MISC", "Tactical Gunship / Dropship / Medbay / Snub Hangar", "Medium", 4, [83.0, 50.0, 17.5], 96, [2, 8], false, "flight_ready"),

        // === LARGE SHIPS (PAD SIZE 5) ===
        veh("Origin 600i Explorer", "Origin Jumpworks", "Luxury Touring / Expedition", "Large", 5, [91.5, 52.0, 17.0], 44, [2, 5], false, "flight_ready"),
        veh("Drake Caterpillar", "Drake Interplanetary", "Modular Heavy Freighter", "Large", 5, [111.5, 36.0, 13.5], 576, [1, 4], false, "flight_ready"),
        veh("Crusader C2 Hercules", "Crusader Industries", "Heavy Starlifter / Vehicle Carrier", "Large", 5, [94.0, 70.0, 23.0], 696, [1, 2], false, "flight_ready"),
        veh("Crusader M2 Hercules", "Crusader Industries", "Military Starlifter / Armored Carrier", "Large", 5, [94.0, 70.0, 23.0], 522, [1, 3], false, "flight_ready"),
        veh("Crusader A2 Hercules", "Crusader Industries", "Heavy Gunship / Bomber", "Large", 5, [94.0, 70.0, 23.0], 216, [1, 8], false, "flight_ready"),
        veh("Anvil Carrack", "Anvil Aerospace", "Long-Range Expedition Carrier (Snub Hangar + Rover Bay + Medbay)", "Large", 5, [126.5, 76.5, 30.0], 456, [4, 6], false, "flight_ready"),
        veh("Anvil Liberator", "Anvil Aerospace", "Dedicated Fleet & Vehicle Carrier (3x Ship Pads + 2-Vehicle Garage + 400 SCU)", "Large", 5, [120.0, 76.0, 21.0], 400, [1, 2], false, "in_concept"),
        veh("RSI Galaxy", "Roberts Space Industries", "Modular Utility Flagship (XS Hangar + Cargo/Medbay/Refinery Module)", "Large", 5, [110.0, 60.0, 22.0], 512, [1, 6], false, "in_concept"),
        veh("MISC Odyssey", "MISC", "Self-Sustaining Deep-Space Carrier & Refinery (XS Hangar)", "Large", 5, [140.0, 72.0, 27.0], 252, [2, 6], false, "in_concept"),
        veh("Drake Ironclad", "Drake Interplanetary", "Retractable-Roof Heavy Cargo Freighter", "Large", 5, [118.0, 62.0, 24.0], 1536, [2, 6], false, "in_concept"),
        veh("Drake Ironclad Assault", "Drake Interplanetary", "Armored Assault & Vehicle Fabrication Carrier", "Large", 5, [118.0, 62.0, 24.0], 1152, [2, 8], false, "in_concept"),
        veh("Aegis Reclaimer", "Aegis Dynamics", "Capital Industrial Salvager", "Large", 5, [155.0, 118.0, 50.0], 420, [2, 5], false, "flight_ready"),
        veh("Aegis Hammerhead", "Aegis Dynamics", "Heavy Anti-Fighter Corvette", "Large", 5, [115.0, 75.0, 16.0], 40, [3, 9], false, "flight_ready"),

        // === CAPITAL SHIPS (PAD SIZE 6) ===
        veh("RSI Polaris", "Roberts Space Industries", "Torpedo Corvette & Pocket Carrier (XS Hangar + Rover Bay + Tier 2 Medbay)", "Capital", 6, [166.0, 82.0, 35.0], 576, [6, 12], false, "flight_ready"),
        veh("Origin 890 Jump", "Origin Jumpworks", "Capital Touring Yacht (XS Dorsal Hangar + Rover Garage + Tier 2 Medbay)", "Capital", 6, [210.0, 71.0, 41.0], 388, [3, 5], false, "flight_ready"),
        veh("Aegis Idris-P", "Aegis Dynamics", "Capital Frigate Carrier (Full Flight Deck + MPUV Bay + Tier 1 Medbay)", "Capital", 6, [242.0, 134.0, 51.0], 995, [8, 28], false, "flight_ready"),
        veh("Aegis Idris-M", "Aegis Dynamics", "Military Railgun Frigate Carrier (Flight Deck + MPUV Bay + Tier 1 Medbay)", "Capital", 6, [242.0, 134.0, 51.0], 995, [8, 28], false, "flight_ready"),
        veh("Drake Kraken", "Drake Interplanetary", "Light Capital Fleet Carrier (2x Medium + 4x XS Flight Deck + 2x Internal Hangars)", "Capital", 6, [270.0, 104.0, 64.0], 3792, [8, 10], false, "in_concept"),
    ]
}

#[derive(Clone, Debug)]
pub struct CarrierBaySpec {
    pub bay_name: &'static str,
    pub bay_type: &'static str, // "internal_hangar" | "external_pad" | "vehicle_garage" | "snub_dock"
    pub max_dims_m: [f64; 3],   // [L, W, H] usable clearance envelope
    pub max_pad_size: i32,      // 0=ground only, 1=snub, 2=XS, 3=Small
    pub accepts_ships: bool,
    pub accepts_ground_vehicles: bool,
    pub bay_capacity_note: &'static str,
    pub verified_examples: &'static [&'static str],
    pub tight_examples: &'static [&'static str],
    pub notable_exclusions: &'static [&'static str],
}

#[derive(Clone, Debug)]
pub struct ShipCapabilityProfile {
    pub canonical_key: &'static str,
    pub aliases: &'static [&'static str],
    pub ship_display: &'static str,
    pub production_status: &'static str,
    pub medical_bed: &'static str,
    pub industrial_class: &'static str, // "SHIP_AND_VEHICLE_CARRIER" | "SNUB_AND_ROVER_CARRIER" | "ROVER_CARRIER" | "NONE"
    pub special_systems: &'static [&'static str],
    pub bays: &'static [CarrierBaySpec],
}

static LIBERATOR_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Upper Dorsal Landing Pads (x2) + Forward Bow Pad (x1)",
        bay_type: "external_pad",
        max_dims_m: [35.0, 26.0, 12.0],
        max_pad_size: 2, // 3x XS / Extra-Small ship pads
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "3x XS external open-sky flight pads (2 dorsal, 1 forward) with tractor/refuel access; zero roof height ceiling for vertical landing",
        verified_examples: &[
            "MISC Prospector", "Drake Golem", "Drake Vulture", "MISC Fortune",
            "Anvil Arrow", "Aegis Gladius", "Anvil F7A Hornet Mk II", "Aegis Sabre",
            "Anvil F8C Lightning", "Aegis Avenger Titan", "Aegis Eclipse",
            "Anvil C8R Pisces Rescue", "Anvil Terrapin", "RSI Scorpius",
            "Mirai Fury", "Origin 100i", "Drake Cutter"
        ],
        tight_examples: &["Argo MOLE (overhangs XS pad boundaries; not standard XS)"],
        notable_exclusions: &["Drake Cutlass Black", "RSI Constellation Andromeda", "Aegis Reclaimer", "Anvil Carrack"],
    },
    CarrierBaySpec {
        bay_name: "Internal Drive-Through Ground Vehicle Bay",
        bay_type: "vehicle_garage",
        max_dims_m: [42.0, 14.0, 6.2],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Internal armored garage sized for 2x Nova-class heavy tanks / Ballista / Spartan OR up to 4x Ursa / Greycat ROCs alongside 400 SCU cargo",
        verified_examples: &[
            "Tumbril Nova", "Anvil Ballista", "Anvil Spartan", "Anvil Centurion",
            "Tumbril Storm", "RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC",
            "Greycat ROC-DS", "Argo ATLS GEO", "Tumbril Cyclone", "Mirai Pulse"
        ],
        tight_examples: &[],
        notable_exclusions: &[],
    },
];

static CARRACK_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Dorsal Snub Hangar (Top Bay)",
        bay_type: "internal_hangar",
        max_dims_m: [17.5, 13.5, 5.0],
        max_pad_size: 1,
        accepts_ships: true,
        accepts_ground_vehicles: false,
        bay_capacity_note: "Purpose-built for 1x Anvil C8/C8X/C8R Pisces OR multiple Mirai Furys; tight vertical clearance blocks full light fighters",
        verified_examples: &[
            "Anvil C8X Pisces Expedition", "Anvil C8R Pisces Rescue", "Mirai Fury",
            "Origin M50", "MISC Razor", "Origin 85X", "Kruger P-52 Merlin",
            "Kruger P-72 Archimedes", "Argo MPUV Cargo"
        ],
        tight_examples: &["Origin 100i (very tight nose/gear fit; fold/park diagonally)", "Anvil Arrow (requires wings folded trick / clips door without care)"],
        notable_exclusions: &["Aegis Gladius", "MISC Prospector", "Drake Vulture", "Anvil F7A Hornet Mk II", "Aegis Avenger Titan"],
    },
    CarrierBaySpec {
        bay_name: "Forward Ramp Ground Vehicle Garage",
        bay_type: "vehicle_garage",
        max_dims_m: [14.0, 7.5, 4.3],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Front lowering ramp garage natively houses an Ursa/Nursa Rover plus ROCs, hoverbikes, or ATLS suits",
        verified_examples: &[
            "RSI Ursa Rover", "RSI Ursa Medivac", "RSI Lynx", "Greycat ROC",
            "Greycat MTC", "Tumbril Cyclone", "Greycat STV", "Greycat PTV",
            "Argo ATLS", "Argo ATLS GEO", "Drake Dragonfly", "Mirai Pulse"
        ],
        tight_examples: &["Tumbril Storm (tight ramp clearance)", "Greycat ROC-DS (tight height)"],
        notable_exclusions: &["Tumbril Nova", "Anvil Ballista", "Anvil Spartan"],
    },
];

static IDRIS_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Main Capital Flight Deck (Through-Deck Hangar)",
        bay_type: "internal_hangar",
        max_dims_m: [120.0, 34.0, 12.0],
        max_pad_size: 3, // Can fit 3x XS fighters AND even Cutlass/Freelancer/Prospector/Vulture-scale hulls
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Full bow-to-stern frigate flight deck holding 3x XS carrier fighters (Gladius/F7A/Sabre) or industrial XS/Small craft (Prospector/Vulture/Cutlass Black)",
        verified_examples: &[
            "Aegis Gladius", "Anvil Arrow", "Anvil F7A Hornet Mk II", "Aegis Sabre",
            "Anvil F8C Lightning", "Aegis Eclipse", "RSI Scorpius", "Aegis Avenger Titan",
            "MISC Prospector", "Drake Vulture", "MISC Fortune", "Drake Golem",
            "Anvil Terrapin", "Anvil C8R Pisces Rescue", "Mirai Fury",
            "Drake Cutlass Black", "Drake Cutlass Red", "Consolidated Outland Nomad"
        ],
        tight_examples: &["Argo MOLE (tight beam clearance at aft doors)", "Anvil Valkyrie (tight door width)"],
        notable_exclusions: &["Aegis Hammerhead", "Anvil Carrack", "Crusader C2 Hercules", "RSI Constellation Andromeda"],
    },
    CarrierBaySpec {
        bay_name: "Aft Stern Vehicle Ramp & Dedicated Argo MPUV Bay",
        bay_type: "vehicle_garage",
        max_dims_m: [38.0, 15.0, 7.5],
        max_pad_size: 1,
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Stern landing ramp loads Nova Tanks, Ballistas, Spartans, Ursas, and ROCs plus dedicated ventral MPUV shuttle cradle",
        verified_examples: &[
            "Argo MPUV Cargo", "Argo MPUV Tractor", "Tumbril Nova", "Anvil Ballista",
            "Anvil Spartan", "Anvil Centurion", "Tumbril Storm", "RSI Ursa Rover",
            "RSI Ursa Medivac", "Greycat ROC", "Greycat ROC-DS", "Argo ATLS GEO"
        ],
        tight_examples: &[],
        notable_exclusions: &[],
    },
];

static POLARIS_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Dorsal Corvette Hangar",
        bay_type: "internal_hangar",
        max_dims_m: [32.0, 24.5, 9.2],
        max_pad_size: 2,
        accepts_ships: true,
        accepts_ground_vehicles: false,
        bay_capacity_note: "Single XS capital-corvette hangar fit for Sabre, Scorpius, F7A Hornet, Gladius, Prospector, Vulture (tight tail), or Terrapin",
        verified_examples: &[
            "Aegis Sabre", "RSI Scorpius", "Anvil F7A Hornet Mk II", "Aegis Gladius",
            "Anvil Arrow", "Aegis Avenger Titan", "MISC Prospector", "MISC Fortune",
            "Drake Golem", "Anvil Terrapin", "Anvil C8R Pisces Rescue", "Mirai Fury",
            "Aegis Eclipse"
        ],
        tight_examples: &["Drake Vulture (fits tight lengthwise at 33m)", "Anvil F8C Lightning (tight wingtips)"],
        notable_exclusions: &["Drake Cutlass Black", "RSI Zeus Mk II CL", "Argo MOLE", "Aegis Hammerhead"],
    },
    CarrierBaySpec {
        bay_name: "Ventral Cargo & Vehicle Ramp",
        bay_type: "vehicle_garage",
        max_dims_m: [26.0, 12.0, 6.2],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Full pass-through cargo bay holding 576 SCU plus Nova Tank, Spartan, Ursa/Nursa, or Greycat ROCs",
        verified_examples: &[
            "Tumbril Nova", "Tumbril Storm", "Anvil Spartan", "Anvil Ballista",
            "RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC", "Greycat ROC-DS",
            "Argo ATLS", "Argo ATLS GEO", "Tumbril Cyclone", "Mirai Pulse"
        ],
        tight_examples: &[],
        notable_exclusions: &[],
    },
];

static JUMP_890_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Forward Elevator Hangar Bay",
        bay_type: "internal_hangar",
        max_dims_m: [30.0, 22.0, 9.0],
        max_pad_size: 2,
        accepts_ships: true,
        accepts_ground_vehicles: false,
        bay_capacity_note: "Elevating XS yacht hangar comfortably seating 300i/Arrow/Gladius/Prospector/Vulture-class craft (or 2x Pisces/Fury)",
        verified_examples: &[
            "Anvil Arrow", "Aegis Gladius", "Origin 100i", "Origin 85X", "Origin M50",
            "Anvil C8R Pisces Rescue", "MISC Prospector", "MISC Fortune", "Mirai Fury",
            "Aegis Avenger Titan", "Anvil Terrapin", "Drake Golem"
        ],
        tight_examples: &["Anvil F7A Hornet Mk II", "Aegis Sabre", "Drake Vulture"],
        notable_exclusions: &["Drake Cutlass Black", "RSI Constellation Andromeda", "Argo MOLE"],
    },
    CarrierBaySpec {
        bay_name: "Forward Cargo & Rover Lift",
        bay_type: "vehicle_garage",
        max_dims_m: [20.0, 10.0, 5.2],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "388 SCU forward vehicle garage fitting Ursa Rovers, Lynx, Storm, or multiple ROCs",
        verified_examples: &[
            "RSI Lynx", "RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC",
            "Tumbril Storm", "Tumbril Cyclone", "Argo ATLS GEO", "Mirai Pulse"
        ],
        tight_examples: &[],
        notable_exclusions: &[],
    },
];

static C2_HERCULES_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Massive Drive-Through Cargo & Vehicle Deck",
        bay_type: "vehicle_garage",
        max_dims_m: [38.0, 11.8, 7.5],
        max_pad_size: 1,
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "696 SCU bow-and-stern drive-through bay accommodating 2x Nova Tanks / Ballistas OR snub/compact ships (Pisces, Fury, M50, Razor, MPUV, Arrow tight)",
        verified_examples: &[
            "Tumbril Nova", "Anvil Ballista", "Anvil Spartan", "Anvil Centurion",
            "Tumbril Storm", "RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC",
            "Greycat ROC-DS", "Argo ATLS GEO", "Anvil C8X Pisces Expedition",
            "Anvil C8R Pisces Rescue", "Mirai Fury", "MISC Razor", "Origin M50",
            "Origin 85X", "Kruger P-52 Merlin", "Argo MPUV Cargo"
        ],
        tight_examples: &["Anvil Arrow (fits folded, tight ramp angle)", "Origin 100i (very tight)"],
        notable_exclusions: &["MISC Prospector", "Aegis Gladius", "Drake Vulture", "Drake Cutlass Black"],
    },
];

static ODYSSEY_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Dorsal Expedition XS Hangar",
        bay_type: "internal_hangar",
        max_dims_m: [30.0, 22.0, 8.5],
        max_pad_size: 2,
        accepts_ships: true,
        accepts_ground_vehicles: false,
        bay_capacity_note: "Dedicated XS internal hangar sized specifically for Sabre/Prospector/Vulture/Terrapin/Pisces-class support ships alongside onboard Quantanium refinery",
        verified_examples: &[
            "Aegis Sabre", "Anvil Arrow", "Aegis Gladius", "MISC Prospector",
            "MISC Fortune", "Drake Golem", "Anvil Terrapin", "Anvil C8R Pisces Rescue",
            "Mirai Fury", "Aegis Avenger Titan"
        ],
        tight_examples: &["Drake Vulture"],
        notable_exclusions: &["Drake Cutlass Black", "Argo MOLE"],
    },
    CarrierBaySpec {
        bay_name: "Lower Cargo & Rover Hold",
        bay_type: "vehicle_garage",
        max_dims_m: [22.0, 10.0, 5.0],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "252 SCU vehicle/cargo deck for Ursa/Nursa, Cyclone, Storm, and Greycat ROCs",
        verified_examples: &["RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC", "Tumbril Storm", "Tumbril Cyclone", "Argo ATLS GEO"],
        tight_examples: &[],
        notable_exclusions: &[],
    },
];

static GALAXY_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Rear XXS/XS Hangar Bay",
        bay_type: "internal_hangar",
        max_dims_m: [18.0, 14.0, 5.5],
        max_pad_size: 1,
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Rear ship hangar sized for C8 Pisces, Argo MPUV, Mirai Fury, plus Ursa/ROC ground vehicles in the ramp deck",
        verified_examples: &[
            "Anvil C8X Pisces Expedition", "Anvil C8R Pisces Rescue", "Argo MPUV Cargo",
            "Mirai Fury", "RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC", "Argo ATLS GEO"
        ],
        tight_examples: &["Origin 100i", "Anvil Arrow"],
        notable_exclusions: &["MISC Prospector", "Aegis Gladius"],
    },
];

static IRONCLAD_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Retractable-Roof Heavy Cargo & Utility Bay",
        bay_type: "internal_hangar",
        max_dims_m: [42.0, 20.0, 9.5],
        max_pad_size: 2,
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Open-top retractable armored cargo hold (1536 SCU standard / 1152 SCU Assault with ramp) capable of housing multiple ground tanks AND compact utility/snub craft (Prospector/Golem/Vulture/Pisces/MPUV)",
        verified_examples: &[
            "Tumbril Nova", "Anvil Spartan", "Anvil Ballista", "RSI Ursa Rover",
            "Greycat ROC", "Greycat ROC-DS", "Argo ATLS", "Argo ATLS GEO",
            "Anvil C8R Pisces Rescue", "Drake Golem", "MISC Prospector", "Mirai Fury",
            "Argo MPUV Cargo"
        ],
        tight_examples: &["Drake Vulture", "Aegis Avenger Titan"],
        notable_exclusions: &["Drake Cutlass Black", "RSI Constellation Andromeda"],
    },
];

static KRAKEN_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "External Flight Deck (2x Medium + 4x Small Pads) + 2x Internal Hangars",
        bay_type: "external_pad",
        max_dims_m: [68.0, 44.0, 18.0],
        max_pad_size: 4,
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Dedicated light fleet carrier carrying up to Medium gunships/haulers (Cutlass, Freelancer, Vanguard, Mole, Constellation/Corsair on Medium pads) + 4x XS fighters on Small pads",
        verified_examples: &[
            "Drake Cutlass Black", "Drake Corsair", "MISC Freelancer MAX", "Argo MOLE",
            "MISC Prospector", "Drake Vulture", "Anvil F7A Hornet Mk II", "Aegis Gladius",
            "Anvil Arrow", "Drake Buccaneer", "Aegis Sabre", "Anvil C8R Pisces Rescue"
        ],
        tight_examples: &[],
        notable_exclusions: &["Anvil Carrack", "Aegis Idris-P", "Origin 890 Jump"],
    },
];

static CONNIE_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Aft Ventral Parasite Snub Dock (Andromeda/Aquila/Phoenix only)",
        bay_type: "snub_dock",
        max_dims_m: [13.0, 8.0, 2.8],
        max_pad_size: 1,
        accepts_ships: true,
        accepts_ground_vehicles: false,
        bay_capacity_note: "External ventral Kruger P-52 Merlin / P-72 Archimedes parasite dock (not present on Taurus)",
        verified_examples: &["Kruger P-52 Merlin", "Kruger P-72 Archimedes"],
        tight_examples: &[],
        notable_exclusions: &["Mirai Fury", "Anvil C8X Pisces Expedition"],
    },
    CarrierBaySpec {
        bay_name: "Ventral Cargo & Rover Elevator",
        bay_type: "vehicle_garage",
        max_dims_m: [11.0, 6.2, 3.8],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Lowering cargo elevator built natively around the RSI Ursa/Lynx Rover + Greycat ROC / Cyclones",
        verified_examples: &[
            "RSI Ursa Rover", "RSI Ursa Medivac", "RSI Lynx", "Greycat ROC",
            "Tumbril Cyclone", "Greycat STV", "Greycat PTV", "Argo ATLS", "Argo ATLS GEO", "Mirai Pulse"
        ],
        tight_examples: &[],
        notable_exclusions: &["Tumbril Nova", "Anvil Ballista"],
    },
];

static STARLANCER_TAC_BAYS: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Upper Dorsal Snub Hangar (TAC) + Aft Vehicle Ramp",
        bay_type: "internal_hangar",
        max_dims_m: [13.5, 8.5, 3.6],
        max_pad_size: 1,
        accepts_ships: true,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Upper bay fits a Mirai Fury snub fighter; rear cargo ramp comfortably carries an Ursa/Nursa Rover, Storm (tight), or Greycat ROC",
        verified_examples: &[
            "Mirai Fury", "RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC",
            "Tumbril Cyclone", "Argo ATLS", "Argo ATLS GEO", "Mirai Pulse"
        ],
        tight_examples: &["Tumbril Storm"],
        notable_exclusions: &["Aegis Gladius", "MISC Prospector", "Anvil C8X Pisces Expedition"],
    },
];

static STANDARD_ROVER_BAY: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Aft Cargo & Ground Vehicle Ramp",
        bay_type: "vehicle_garage",
        max_dims_m: [10.0, 5.8, 3.8],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Fits Ursa-class rovers (on Corsair/Starlancer MAX/MSR/Valkyrie/600i) or ROC/Cyclone/ATLS class ground vehicles",
        verified_examples: &[
            "RSI Ursa Rover", "RSI Ursa Medivac", "Greycat ROC", "Tumbril Cyclone",
            "Greycat STV", "Greycat PTV", "Argo ATLS", "Argo ATLS GEO", "Mirai Pulse"
        ],
        tight_examples: &[],
        notable_exclusions: &["MISC Prospector", "Aegis Gladius"],
    },
];

static MEDIUM_UTILITY_RAMP: &[CarrierBaySpec] = &[
    CarrierBaySpec {
        bay_name: "Aft Utility Ramp (ROC / Cyclone / Hoverbike Class)",
        bay_type: "vehicle_garage",
        max_dims_m: [7.5, 3.6, 3.4],
        max_pad_size: 0,
        accepts_ships: false,
        accepts_ground_vehicles: true,
        bay_capacity_note: "Fits Greycat ROC, ATLS / ATLS GEO, Tumbril Cyclone, Greycat STV/PTV/Mule, and hoverbikes (Ursa Rover is too wide for Cutlass/Freelancer/Zeus/C1/Nomad doors)",
        verified_examples: &[
            "Greycat ROC", "Argo ATLS", "Argo ATLS GEO", "Tumbril Cyclone",
            "Greycat STV", "Greycat PTV", "Greycat Mule", "Mirai Pulse", "Drake Dragonfly"
        ],
        tight_examples: &["Mirai Fury (fits snugly inside Cutlass Black / C1 / Nomad bed)"],
        notable_exclusions: &["RSI Ursa Rover", "Tumbril Nova", "MISC Prospector"],
    },
];

pub static SHIP_CAPABILITY_PROFILES: &[ShipCapabilityProfile] = &[
    ShipCapabilityProfile {
        canonical_key: "anvil-liberator",
        aliases: &["liberator", "anvil liberator"],
        ship_display: "Anvil Liberator",
        production_status: "in_concept",
        medical_bed: "None",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["3x XS External Ship Pads (2 Dorsal + 1 Bow)", "400 SCU Cargo Hold", "Internal 2-Tank/Vehicle Drive-Through Garage", "Ship Tractor & Refuel/Repair Support"],
        bays: LIBERATOR_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "anvil-carrack",
        aliases: &["carrack", "anvil carrack", "carrack expedition"],
        ship_display: "Anvil Carrack",
        production_status: "flight_ready",
        medical_bed: "Tier 2 Medbay (Respawn + Serious Injury Treatment)",
        industrial_class: "SNUB_AND_ROVER_CARRIER",
        special_systems: &["Tier 2 Medical Bay (Respawn)", "Dorsal Snub Hangar", "Forward Rover Garage", "456 SCU Modular Cargo Pods", "Cartography Deck & Repair/Drone Bay"],
        bays: CARRACK_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "aegis-idris",
        aliases: &["idris", "idris p", "idris m", "aegis idris", "idris-p", "idris-m"],
        ship_display: "Aegis Idris-P / Idris-M",
        production_status: "flight_ready",
        medical_bed: "Tier 1 Capital Medbay (Full Trauma & Respawn)",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["Tier 1 Medbay (Full Trauma & Respawn)", "Through-Deck Capital Flight Hangar (3x XS / Small Hulls)", "Dedicated Ventral Argo MPUV Bay", "995 SCU Cargo & Vehicle Stern Ramp", "Capital Railgun / PDC Turrets"],
        bays: IDRIS_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "rsi-polaris",
        aliases: &["polaris", "rsi polaris"],
        ship_display: "RSI Polaris",
        production_status: "flight_ready",
        medical_bed: "Tier 2 Medbay (Respawn + Brig)",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["Tier 2 Medical Bay (Respawn)", "Dorsal XS Ship Hangar", "576 SCU Drive-Through Vehicle Bay", "28x Size 10 Torpedoes", "Brig & Armory"],
        bays: POLARIS_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "origin-890-jump",
        aliases: &["890", "890 jump", "origin 890"],
        ship_display: "Origin 890 Jump",
        production_status: "flight_ready",
        medical_bed: "Tier 2 Medbay (Respawn)",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["Tier 2 Medical Bay (Respawn)", "Elevating Dorsal XS Hangar", "388 SCU Forward Vehicle Lift", "Capital Point-Defense & Luxury Suites"],
        bays: JUMP_890_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "crusader-hercules",
        aliases: &["c2", "c2 hercules", "m2", "m2 hercules", "a2", "a2 hercules", "hercules"],
        ship_display: "Crusader C2 / M2 / A2 Hercules",
        production_status: "flight_ready",
        medical_bed: "None (bring Nursa Medivac inside bay for Tier 3 Respawn)",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["Bow & Stern Drive-Through Ramp", "Up to 696 SCU (C2) / 522 SCU (M2) / 216 SCU + S10 Bombs (A2)", "Carries 2x Heavy Tanks or Multiple Snubs"],
        bays: C2_HERCULES_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "misc-odyssey",
        aliases: &["odyssey", "misc odyssey"],
        ship_display: "MISC Odyssey",
        production_status: "in_concept",
        medical_bed: "Tier 2 Medbay (Respawn)",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["XS Internal Ship Hangar", "Built-in Quantanium Mining Arm & Onboard Refinery", "Tier 2 Medical Bay", "252 SCU Cargo & Rover Hold"],
        bays: ODYSSEY_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "rsi-galaxy",
        aliases: &["galaxy", "rsi galaxy"],
        ship_display: "RSI Galaxy",
        production_status: "in_concept",
        medical_bed: "Optional Tier 1/2/3 Hospital Module",
        industrial_class: "SNUB_AND_ROVER_CARRIER",
        special_systems: &["Rear XXS/XS Hangar", "Swappable Center Module (512 SCU Cargo / Refinery / Medbay Hospital)"],
        bays: GALAXY_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "drake-ironclad",
        aliases: &["ironclad", "ironclad assault", "drake ironclad"],
        ship_display: "Drake Ironclad / Assault",
        production_status: "in_concept",
        medical_bed: "None (room for Nursa inside hold)",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["Retractable Roof Cargo Bay (1536 SCU / 1152 SCU Assault)", "Front Assault Ramp & Ship Tractor Beams"],
        bays: IRONCLAD_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "drake-kraken",
        aliases: &["kraken", "kraken privateer", "drake kraken"],
        ship_display: "Drake Kraken",
        production_status: "in_concept",
        medical_bed: "Tier 2 Medbay",
        industrial_class: "SHIP_AND_VEHICLE_CARRIER",
        special_systems: &["2x Medium + 4x XS External Flight Pads", "2x Internal Dragonfly/Repair Hangars", "3792 SCU Cargo Hold"],
        bays: KRAKEN_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "rsi-constellation",
        aliases: &["constellation", "connie", "andromeda", "taurus", "aquila", "phoenix"],
        ship_display: "RSI Constellation Series",
        production_status: "flight_ready",
        medical_bed: "None (elevator fits Ursa Medivac)",
        industrial_class: "SNUB_AND_ROVER_CARRIER",
        special_systems: &["Aft P-52/P-72 Snub Dock (except Taurus)", "96-174 SCU Lowering Cargo/Rover Elevator", "High-DPS Pilot Gimballed Guns"],
        bays: CONNIE_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "misc-starlancer-tac",
        aliases: &["starlancer tac", "tac"],
        ship_display: "MISC Starlancer TAC",
        production_status: "flight_ready",
        medical_bed: "Tier 3 Dual Medbay",
        industrial_class: "SNUB_AND_ROVER_CARRIER",
        special_systems: &["Upper Mirai Fury Snub Hangar", "Tier 3 Medical Bay (2 Beds)", "96 SCU Aft Rover Hold", "Dropship Jumpseats"],
        bays: STARLANCER_TAC_BAYS,
    },
    ShipCapabilityProfile {
        canonical_key: "drake-corsair",
        aliases: &["corsair", "drake corsair", "starlancer max", "valkyrie", "asgard", "mercury", "msr", "600i"],
        ship_display: "Ursa-Class Rover Carrier (Corsair / Starlancer MAX / MSR / Valkyrie / 600i)",
        production_status: "flight_ready",
        medical_bed: "None (can park Ursa Medivac inside for Tier 3 Respawn)",
        industrial_class: "ROVER_CARRIER",
        special_systems: &["Wide Rear Vehicle Ramp", "Fits Full Ursa Rover / Nursa Medivac / Greycat ROC / Cyclones"],
        bays: STANDARD_ROVER_BAY,
    },
    ShipCapabilityProfile {
        canonical_key: "medium-utility",
        aliases: &["cutlass", "cutlass black", "cutlass red", "nomad", "freelancer", "zeus", "c1", "spirit", "400i", "caterpillar", "avenger titan"],
        ship_display: "ROC / Buggy Utility Carrier (Cutlass / Nomad / Freelancer / Zeus / C1)",
        production_status: "flight_ready",
        medical_bed: "Cutlass Red has 2x Tier 3 Medbeds; others none",
        industrial_class: "ROVER_CARRIER",
        special_systems: &["Rear Cargo Ramp / Open Truck Bed (Nomad)", "Fits Greycat ROC, ATLS GEO, Cyclone, Mule & Hoverbikes"],
        bays: MEDIUM_UTILITY_RAMP,
    },
];

pub fn find_carrier_profile(ship_query: &str) -> Option<&'static ShipCapabilityProfile> {
    let low = ship_query.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }
    for prof in SHIP_CAPABILITY_PROFILES {
        if prof.aliases.iter().any(|a| low == *a || low.contains(*a)) {
            return Some(prof);
        }
    }
    None
}

pub fn seed_builtin_vehicles_if_empty(store: &MemoryStore) {
    let existing = store.list_universe_vehicles();
    if existing.len() >= 80 {
        return;
    }
    store.upsert_universe_vehicles(&builtin_vehicles_seed());
}

pub async fn sync_vehicles_from_apis(http: &reqwest::Client, store: &MemoryStore) -> Value {
    seed_builtin_vehicles_if_empty(store);
    let url = "https://api.uexcorp.space/2.0/vehicles";
    let mut synced = 0usize;
    let mut err_msg = String::new();
    match http
        .get(url)
        .header("User-Agent", "AETHER-SC-Companion/1.0")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(payload) = resp.json::<Value>().await {
                if let Some(arr) = payload["data"].as_array() {
                    let mut rows = Vec::with_capacity(arr.len());
                    for v in arr {
                        let Some(name) = v["name_full"]
                            .as_str()
                            .or_else(|| v["name"].as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        else {
                            continue;
                        };
                        let is_ground = v["is_ground_vehicle"].as_i64().unwrap_or(0) != 0
                            || (v["is_spaceship"].as_i64().unwrap_or(1) == 0);
                        let length_m = v["length"].as_f64().unwrap_or(0.0);
                        let beam_m = v["width"].as_f64().unwrap_or(0.0);
                        let height_m = v["height"].as_f64().unwrap_or(0.0);
                        let pad_str = v["pad_type"].as_str().unwrap_or("");
                        let (size_class, pad_num) = if is_ground {
                            ("Ground".to_string(), 0)
                        } else if pad_str.eq_ignore_ascii_case("XXS") {
                            ("Snub".to_string(), 1)
                        } else if pad_str.eq_ignore_ascii_case("XS") {
                            ("XS".to_string(), 2)
                        } else if pad_str.eq_ignore_ascii_case("S") || pad_str.eq_ignore_ascii_case("Small") {
                            ("Small".to_string(), 3)
                        } else if pad_str.eq_ignore_ascii_case("M") || pad_str.eq_ignore_ascii_case("Medium") {
                            ("Medium".to_string(), 4)
                        } else if pad_str.eq_ignore_ascii_case("L") || pad_str.eq_ignore_ascii_case("Large") {
                            ("Large".to_string(), 5)
                        } else if pad_str.eq_ignore_ascii_case("XL") || pad_str.eq_ignore_ascii_case("Capital") {
                            ("Capital".to_string(), 6)
                        } else if length_m > 160.0 {
                            ("Capital".to_string(), 6)
                        } else if length_m > 85.0 {
                            ("Large".to_string(), 5)
                        } else if length_m > 48.0 {
                            ("Medium".to_string(), 4)
                        } else if length_m > 25.0 {
                            ("Small".to_string(), 3)
                        } else if length_m > 14.0 {
                            ("XS".to_string(), 2)
                        } else {
                            ("Snub".to_string(), 1)
                        };
                        let role = [
                            ("is_mining", "Mining"),
                            ("is_salvage", "Salvage"),
                            ("is_refinery", "Refinery"),
                            ("is_medical", "Medical"),
                            ("is_carrier", "Carrier"),
                            ("is_cargo", "Cargo"),
                            ("is_exploration", "Exploration"),
                            ("is_military", "Combat"),
                        ]
                        .iter()
                        .filter_map(|(k, lbl)| {
                            if v[*k].as_i64().unwrap_or(0) != 0 {
                                Some(*lbl)
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" / ");
                        let status = if v["is_concept"].as_i64().unwrap_or(0) != 0 {
                            "in_concept"
                        } else {
                            "flight_ready"
                        };
                        rows.push(UniverseVehicleRow {
                            vehicle_key: slugify_loc(name),
                            name: name.to_string(),
                            manufacturer: v["company_name"].as_str().unwrap_or("").trim().to_string(),
                            role,
                            size_class,
                            pad_size_num: pad_num,
                            length_m,
                            beam_m,
                            height_m,
                            cargo_scu: v["scu"].as_i64().unwrap_or(0),
                            crew_min: v["crew"].as_str().and_then(|s| s.split('-').next()?.trim().parse().ok()).unwrap_or(1),
                            crew_max: v["crew"].as_str().and_then(|s| s.split('-').last()?.trim().parse().ok()).unwrap_or(1),
                            is_ground_vehicle: is_ground,
                            production_status: status.to_string(),
                            pledge_usd: v["url_store"].as_f64().unwrap_or(0.0),
                            auec_price: 0,
                            source: "uex_2.0".to_string(),
                            updated_at: 0.0,
                        });
                    }
                    synced = store.upsert_universe_vehicles(&rows);
                }
            }
        }
        Ok(resp) => err_msg = format!("UEX /vehicles HTTP {}", resp.status().as_u16()),
        Err(e) => err_msg = format!("UEX /vehicles error: {e}"),
    }
    json!({
        "ok": synced > 0 || err_msg.is_empty(),
        "uex_vehicles_synced": synced,
        "total_vehicles": store.list_universe_vehicles().len(),
        "error": err_msg,
    })
}

pub fn resolve_vehicle_row(store: &MemoryStore, query: &str) -> Option<UniverseVehicleRow> {
    seed_builtin_vehicles_if_empty(store);
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    // Common short aliases
    let norm_q = match q.as_str() {
        "nursa" => "ursa medivac",
        "tonk" => "tumbril nova",
        "nova" => "tumbril nova",
        "merlin" => "p-52 merlin",
        "archimedes" => "p-72 archimedes",
        "pisces" => "c8x pisces",
        "c8r" => "c8r pisces",
        "c8x" => "c8x pisces",
        "geo" => "atls geo",
        "connie" => "constellation andromeda",
        _ => q.as_str(),
    };
    let all = store.list_universe_vehicles();
    let mut best: Option<(UniverseVehicleRow, i32)> = None;
    for r in all {
        let rl = r.name.to_lowercase();
        let sc = if rl == norm_q {
            100
        } else if rl.ends_with(norm_q) || rl.contains(norm_q) {
            80 - ((rl.len() as i32 - norm_q.len() as i32).abs().min(30))
        } else {
            let toks: Vec<&str> = norm_q.split_whitespace().filter(|t| t.len() >= 2).collect();
            if !toks.is_empty() && toks.iter().all(|t| rl.contains(t)) {
                60
            } else {
                0
            }
        };
        if sc > 0 && best.as_ref().map_or(true, |(_, bs)| sc > *bs) {
            best = Some((r, sc));
        }
    }
    best.map(|(r, _)| r)
}

pub fn evaluate_payload_fit_in_carrier(
    carrier_prof: &ShipCapabilityProfile,
    payload: &UniverseVehicleRow,
) -> Value {
    let pname_low = payload.name.to_lowercase();
    for bay in carrier_prof.bays {
        if bay.notable_exclusions.iter().any(|ex| ex.to_lowercase() == pname_low || pname_low.contains(&ex.to_lowercase())) {
            continue;
        }
        if bay.verified_examples.iter().any(|v| v.to_lowercase() == pname_low || pname_low.contains(&v.to_lowercase())) {
            return json!({
                "fit_verdict": "FITS_VERIFIED",
                "matched_bay": bay.bay_name,
                "reason": format!("{} is verified to fit in {}'s {} ({}).", payload.name, carrier_prof.ship_display, bay.bay_name, bay.bay_capacity_note),
            });
        }
        if bay.tight_examples.iter().any(|v| {
            let head = v.split('(').next().unwrap_or(v).trim().to_lowercase();
            head == pname_low || pname_low.contains(&head)
        }) {
            return json!({
                "fit_verdict": "FITS_TIGHT",
                "matched_bay": bay.bay_name,
                "reason": format!("{} is a tight/conditional fit inside {}'s {} (watch wings/door clearance).", payload.name, carrier_prof.ship_display, bay.bay_name),
            });
        }
    }

    // Dimensional + pad-class fallback across the carrier's bays
    for bay in carrier_prof.bays {
        if payload.is_ground_vehicle && !bay.accepts_ground_vehicles {
            continue;
        }
        if !payload.is_ground_vehicle && !bay.accepts_ships {
            continue;
        }
        if !payload.is_ground_vehicle && payload.pad_size_num > bay.max_pad_size {
            continue;
        }
        if payload.length_m > 0.1
            && payload.length_m <= bay.max_dims_m[0] - 0.5
            && payload.beam_m <= bay.max_dims_m[1] - 0.5
            && payload.height_m <= bay.max_dims_m[2] - 0.3
        {
            return json!({
                "fit_verdict": "FITS_BY_DIMENSIONS",
                "matched_bay": bay.bay_name,
                "reason": format!(
                    "{} ({:.1}x{:.1}x{:.1}m, pad {}) fits within {}'s {} ({:.1}x{:.1}x{:.1}m).",
                    payload.name,
                    payload.length_m,
                    payload.beam_m,
                    payload.height_m,
                    payload.size_class,
                    carrier_prof.ship_display,
                    bay.bay_name,
                    bay.max_dims_m[0],
                    bay.max_dims_m[1],
                    bay.max_dims_m[2]
                ),
            });
        }
    }

    json!({
        "fit_verdict": "DOES_NOT_FIT",
        "matched_bay": Value::Null,
        "reason": format!(
            "{} ({:.1}x{:.1}x{:.1}m, {}) exceeds the hangar/bay clearance on {}.",
            payload.name,
            payload.length_m,
            payload.beam_m,
            payload.height_m,
            payload.size_class,
            carrier_prof.ship_display
        ),
    })
}

pub fn query_ship_capabilities(
    store: &MemoryStore,
    ship_query: &str,
    payload_query: Option<&str>,
) -> Value {
    seed_builtin_vehicles_if_empty(store);
    let carrier_prof = find_carrier_profile(ship_query);
    let ship_row = resolve_vehicle_row(store, ship_query);
    let payload_row = payload_query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|pq| resolve_vehicle_row(store, pq));

    let fit_check = match (carrier_prof, payload_row.as_ref()) {
        (Some(prof), Some(pay)) => Some(evaluate_payload_fit_in_carrier(prof, pay)),
        (None, Some(pay)) => Some(json!({
            "fit_verdict": "DOES_NOT_FIT",
            "matched_bay": Value::Null,
            "reason": format!("{} has no internal vehicle or ship hangar capable of carrying {}.", ship_row.as_ref().map(|r| r.name.as_str()).unwrap_or(ship_query), pay.name),
        })),
        _ => None,
    };

    if let Some(prof) = carrier_prof {
        let mut ships_fit: Vec<String> = Vec::new();
        let mut vehicles_fit: Vec<String> = Vec::new();
        let mut exclusions: Vec<String> = Vec::new();
        let bays_json: Vec<Value> = prof
            .bays
            .iter()
            .map(|b| {
                for v in b.verified_examples {
                    if b.accepts_ships && !v.contains("Ursa") && !v.contains("ROC") && !v.contains("Nova") && !v.contains("Storm") && !v.contains("Ballista") && !v.contains("Spartan") && !v.contains("Centurion") && !v.contains("Cyclone") && !v.contains("ATLS") && !v.contains("STV") && !v.contains("PTV") && !v.contains("Mule") && !v.contains("Pulse") && !v.contains("Dragonfly") && !v.contains("MTC") && !v.contains("Lynx") {
                        if !ships_fit.contains(&(*v).to_string()) {
                            ships_fit.push((*v).to_string());
                        }
                    } else if !vehicles_fit.contains(&(*v).to_string()) {
                        vehicles_fit.push((*v).to_string());
                    }
                }
                for ex in b.notable_exclusions {
                    if !exclusions.contains(&(*ex).to_string()) {
                        exclusions.push((*ex).to_string());
                    }
                }
                json!({
                    "bay_name": b.bay_name,
                    "bay_type": b.bay_type,
                    "max_dims_m": b.max_dims_m,
                    "max_pad_size": b.max_pad_size,
                    "accepts_ships": b.accepts_ships,
                    "accepts_ground_vehicles": b.accepts_ground_vehicles,
                    "capacity_note": b.bay_capacity_note,
                    "verified_examples": b.verified_examples,
                    "tight_examples": b.tight_examples,
                    "notable_exclusions": b.notable_exclusions,
                })
            })
            .collect();

        // Populate separate verified ships vs vehicles using universe_vehicles ground flag for clean classification
        let all_veh = store.list_universe_vehicles();
        let mut clean_ships = Vec::new();
        let mut clean_ground = Vec::new();
        for item_name in ships_fit.into_iter().chain(vehicles_fit.into_iter()) {
            let is_g = all_veh
                .iter()
                .find(|r| r.name.eq_ignore_ascii_case(&item_name))
                .map(|r| r.is_ground_vehicle)
                .unwrap_or(false);
            if is_g {
                if !clean_ground.contains(&item_name) {
                    clean_ground.push(item_name);
                }
            } else if !clean_ships.contains(&item_name) {
                clean_ships.push(item_name);
            }
        }

        let summary = if let Some(ref fc) = fit_check {
            fc["reason"].as_str().unwrap_or("").to_string()
        } else {
            let ship_part = if clean_ships.is_empty() {
                "no internal ship bay".to_string()
            } else {
                format!("Ships/Snubs: {}", clean_ships.iter().take(10).cloned().collect::<Vec<_>>().join(", "))
            };
            let g_part = if clean_ground.is_empty() {
                String::new()
            } else {
                format!(" | Ground Vehicles: {}", clean_ground.iter().take(8).cloned().collect::<Vec<_>>().join(", "))
            };
            let status_note = if prof.production_status == "in_concept" {
                " [NOTE: In Concept — verify active LIVE vs loaner availability]"
            } else {
                ""
            };
            format!(
                "{}{} — Medical: {} | Systems: {} | {}{}",
                prof.ship_display,
                status_note,
                prof.medical_bed,
                prof.special_systems.join(", "),
                ship_part,
                g_part
            )
        };

        return json!({
            "found": true,
            "ship_name": prof.ship_display,
            "production_status": prof.production_status,
            "dimensions_m": ship_row.as_ref().map(|r| [r.length_m, r.beam_m, r.height_m]),
            "cargo_scu": ship_row.as_ref().map(|r| r.cargo_scu),
            "crew_max": ship_row.as_ref().map(|r| r.crew_max),
            "role": ship_row.as_ref().map(|r| r.role.clone()),
            "medical_bed": prof.medical_bed,
            "industrial_class": prof.industrial_class,
            "special_systems": prof.special_systems,
            "bays": bays_json,
            "ships_that_fit": clean_ships,
            "vehicles_that_fit": clean_ground,
            "notable_exclusions": exclusions,
            "fit_check": fit_check,
            "summary": summary,
        });
    }

    if let Some(r) = ship_row {
        // Also list which major carriers can transport this craft!
        let mut carried_by: Vec<String> = Vec::new();
        for prof in SHIP_CAPABILITY_PROFILES {
            let res = evaluate_payload_fit_in_carrier(prof, &r);
            if matches!(res["fit_verdict"].as_str(), Some("FITS_VERIFIED" | "FITS_BY_DIMENSIONS")) {
                carried_by.push(prof.ship_display.to_string());
            }
        }
        let summary = if let Some(ref fc) = fit_check {
            fc["reason"].as_str().unwrap_or("").to_string()
        } else {
            format!(
                "{} ({}, {}, {}): {:.1}x{:.1}x{:.1}m, {} SCU cargo, crew {}-{}, pad class {}. No dedicated internal hangar/vehicle bay; fits inside carriers: {}.",
                r.name,
                r.manufacturer,
                r.role,
                r.production_status,
                r.length_m,
                r.beam_m,
                r.height_m,
                r.cargo_scu,
                r.crew_min,
                r.crew_max,
                r.size_class,
                if carried_by.is_empty() { "Stations / Capital docking only".to_string() } else { carried_by.join(", ") }
            )
        };
        return json!({
            "found": true,
            "ship_name": r.name,
            "manufacturer": r.manufacturer,
            "role": r.role,
            "production_status": r.production_status,
            "dimensions_m": [r.length_m, r.beam_m, r.height_m],
            "pad_size": r.size_class,
            "cargo_scu": r.cargo_scu,
            "crew_max": r.crew_max,
            "medical_bed": "None",
            "industrial_class": "NONE",
            "bays": [],
            "carried_by_ships": carried_by,
            "fit_check": fit_check,
            "summary": summary,
        });
    }

    json!({
        "found": false,
        "ship_name": ship_query,
        "summary": format!("No verified ship or vehicle specification matched '{ship_query}'."),
    })
}

/// Deterministic helper for `tactical::plan_industrial_operation` so every carrier hull
/// (including Anvil Liberator, Idris, Polaris, 890 Jump, Odyssey, Ironclad, C2, Carrack, etc.)
/// gives an accurate mining/salvage deployment plan.
pub fn classify_industrial_carrier(ship_name: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    find_carrier_profile(ship_name).map(|p| {
        let pads_note = p.bays.first().map(|b| b.bay_capacity_note).unwrap_or("");
        (p.industrial_class, p.ship_display, p.production_status, pads_note)
    })
}
