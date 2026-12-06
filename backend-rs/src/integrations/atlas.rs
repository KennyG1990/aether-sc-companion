//! Star Citizen Universe Location Atlas
//! - Canonical Star Citizen 4.x seed (Stanton, Pyro, Nyx: planets, moons, LEO stations, Lagrange stations, cities, jump gateways, POIs)
//! - Live UEX Corp 2.0 multi-endpoint spatial sync (/star_systems, /planets, /moons, /space_stations, /cities, /outposts, /poi) + economy_terminals ingestion
//! - Phonetic + Levenshtein + token fuzzy location resolver ("Herston" -> "Hurston", "Everest Harbor" -> "Everus Harbor")

use crate::rag::store::{econ_location_match_score, MemoryStore, UniverseLocationRow};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const UEX_BASE: &str = "https://api.uexcorp.space/2.0";

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn slugify_loc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_sep = true;
    for ch in s.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_sep = false;
        } else if !prev_sep {
            out.push('-');
            prev_sep = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Normalize phonetic variations common in Whisper speech-to-text transcripts:
/// "Herston" -> "h*rstn", "Everest Harbor" -> "ev*rs*rb*r", "Serafim" -> "srfm", "Bajini" -> "bjn".
fn phonetic_code(s: &str) -> String {
    let mut t = s.trim().to_lowercase();
    for (pat, rep) in [
        ("ph", "f"),
        ("gh", "g"),
        ("ck", "k"),
        ("qu", "kw"),
        ("wr", "r"),
        ("kn", "n"),
        ("tion", "shn"),
        ("harbour", "harbor"),
        ("est ", "us "),
        ("est", "us"),
    ] {
        t = t.replace(pat, rep);
    }
    let cleaned: String = t
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                match c {
                    'z' => 's',
                    'c' => 'k',
                    _ => c,
                }
            } else {
                ' '
            }
        })
        .collect();
    let mut skeleton = String::new();
    let mut last_ch = '\0';
    for tok in cleaned.split_whitespace() {
        let bytes: Vec<char> = tok.chars().collect();
        for (idx, &ch) in bytes.iter().enumerate() {
            let is_vowel = matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
            // Keep leading vowel and digits; collapse interior vowels into wild-consonant skeleton.
            if idx == 0 || !is_vowel || ch.is_ascii_digit() {
                let norm_ch = if idx == 0 && is_vowel { 'a' } else { ch };
                if norm_ch != last_ch {
                    skeleton.push(norm_ch);
                    last_ch = norm_ch;
                }
            }
        }
        skeleton.push(' ');
        last_ch = ' ';
    }
    skeleton.trim().to_string()
}

fn normalized_levenshtein(a: &str, b: &str) -> f64 {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let n = a_chars.len();
    let m = b_chars.len();
    if n == 0 && m == 0 {
        return 1.0;
    }
    if n == 0 || m == 0 {
        return 0.0;
    }
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];
    for i in 1..=n {
        curr[0] = i;
        for j in 1..=m {
            let cost = if a_chars[i - 1] == b_chars[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    let dist = prev[m];
    1.0 - (dist as f64 / n.max(m) as f64)
}

fn infer_orbit_anchor(system: &str, parent_body: &str, kind: &str, name: &str) -> String {
    let nl = name.to_lowercase();
    if nl.contains("grim hex") {
        return "Yela".to_string();
    }
    if nl.contains("kareah") {
        return "Cellin".to_string();
    }
    if nl.contains("klescher") {
        return "Aberdeen".to_string();
    }
    if nl.contains("everus") {
        return "Hurston".to_string();
    }
    if nl.contains("baijini") {
        return "ArcCorp".to_string();
    }
    if nl.contains("tressler") {
        return "MicroTech".to_string();
    }
    if nl.contains("seraphim") || nl.contains("olisar") {
        return "Crusader".to_string();
    }
    if nl.contains("checkmate") {
        return "Monox".to_string();
    }
    if nl.contains("orbituary") {
        return "Bloom".to_string();
    }
    if nl.contains("ruin station") {
        return "Terminus".to_string();
    }
    if nl.contains("levski") {
        return "Delamar".to_string();
    }
    if nl.starts_with("hur-l") || nl.contains("hur l") {
        return "Hurston".to_string();
    }
    if nl.starts_with("cru-l") || nl.contains("cru l") {
        return "Crusader".to_string();
    }
    if nl.starts_with("arc-l") || nl.contains("arc l") {
        return "ArcCorp".to_string();
    }
    if nl.starts_with("mic-l") || nl.contains("mic l") {
        return "MicroTech".to_string();
    }
    if !parent_body.trim().is_empty() {
        return parent_body.trim().to_string();
    }
    if matches!(kind, "planet" | "moon" | "jump_gateway" | "star_system") {
        return name.trim().to_string();
    }
    if system.trim().is_empty() {
        "Stanton".to_string()
    } else {
        system.trim().to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn loc(
    name: &str,
    aliases: &str,
    kind: &str,
    star_system: &str,
    parent_body: &str,
    orbit_anchor: &str,
    flags: [bool; 8], // [qt, ref, tdd, clinic, rental, cargo, armistice, nqa]
    pad_sizes: &str,
    faction: &str,
    summary: &str,
) -> UniverseLocationRow {
    UniverseLocationRow {
        loc_key: slugify_loc(name),
        name: name.to_string(),
        aliases: aliases.to_string(),
        kind: kind.to_string(),
        star_system: star_system.to_string(),
        parent_body: parent_body.to_string(),
        orbit_anchor: if orbit_anchor.is_empty() {
            infer_orbit_anchor(star_system, parent_body, kind, name)
        } else {
            orbit_anchor.to_string()
        },
        has_quantum_marker: flags[0],
        has_refinery: flags[1],
        has_tdd: flags[2],
        has_clinic: flags[3],
        has_ship_rental: flags[4],
        has_cargo_deck: flags[5],
        is_armistice: flags[6],
        is_nqa: flags[7],
        pad_sizes: pad_sizes.to_string(),
        faction_or_owner: faction.to_string(),
        summary: summary.to_string(),
        source: "builtin".to_string(),
        updated_at: 0.0,
    }
}

pub fn builtin_locations_seed() -> Vec<UniverseLocationRow> {
    vec![
        // === STAR SYSTEMS ===
        loc("Stanton", "stanton system", "star_system", "Stanton", "", "Stanton",
            [true, true, true, true, true, true, false, false], "All Sizes", "UEE / Corporate Megacorps",
            "Four-planet UEE commercial system governed by Hurston Dynamics, Crusader Industries, ArcCorp, and microTech, plus the Pyro Gateway."),
        loc("Pyro", "pyro system", "star_system", "Pyro", "", "Pyro",
            [true, true, true, true, false, true, false, true], "All Sizes", "Rough & Ready / Headhunters / Citizens for Prosperity / XenoThreat",
            "Lawless flare-star frontier system linked to Stanton and Nyx via jump gateways; high-yield Riccite/Stileron mining and unmonitored PvP zones."),
        loc("Nyx", "nyx system", "star_system", "Nyx", "", "Nyx",
            [true, true, true, true, false, true, false, false], "All Sizes", "People's Alliance of Levski",
            "Frontier system anchored by Delamar / Levski asteroid settlement and rich Glaciem Ring asteroid belts."),

        // === STANTON PLANETS & LANDING ZONES ===
        loc("Hurston", "herston, hurston planet, hurston dynamics", "planet", "Stanton", "Stanton", "Hurston",
            [true, false, true, true, true, false, true, false], "S1-Capital", "Hurston Dynamics",
            "Stanton I — heavily industrialized super-Earth owned by Hurston Dynamics. Landing zone: Lorville; orbital LEO hub: Everus Harbor; 4 moons (Arial, Aberdeen, Magda, Ita)."),
        loc("Lorville", "lorvil, lorville cbd, hurston city, teasa spaceport", "city", "Stanton", "Hurston", "Hurston",
            [true, false, true, true, true, false, true, false], "XS-XL + Hangars", "Hurston Dynamics",
            "Main planetary landing zone on Hurston (Teasa Spaceport). Houses the Hurston CBD commodity TDD, Maria Pure of Heart hospital, New Deal ship dealership, and weapon/ship component shops."),
        loc("Crusader", "crusader planet, orison planet", "planet", "Stanton", "Stanton", "Crusader",
            [true, false, true, true, true, false, true, false], "S1-Capital", "Crusader Industries",
            "Stanton II — low-pressure habitable gas giant housing the floating city of Orison and LEO hub Seraphim Station, orbited by Cellin, Daymar, and Yela."),
        loc("Orison", "orisson, orison city, august dunlow spaceport", "city", "Stanton", "Crusader", "Crusader",
            [true, false, true, true, true, false, true, false], "XS-XL + Hangars", "Crusader Industries",
            "Floating cloud city on Crusader (August Dunlow Spaceport) with Crusader Showroom, Cousin Crows Custom Craftworks, TDD commodity trading, and Providence Industrial."),
        loc("ArcCorp", "arccorp planet, arc corp, arc-corp", "planet", "Stanton", "Stanton", "ArcCorp",
            [true, false, true, true, true, false, true, false], "S1-Capital", "ArcCorp",
            "Stanton III — ecumenopolis planet completely covered in industrial cityscapes. Primary city: Area18; orbital hub: Baijini Point; moons: Lyria and Wala."),
        loc("Area18", "area 18, riker memorial spaceport, area eighteen", "city", "Stanton", "ArcCorp", "ArcCorp",
            [true, false, true, true, true, false, true, false], "XS-XL + Hangars", "ArcCorp",
            "Main commercial district on ArcCorp (Riker Memorial Spaceport) with Astro Armada ship dealer, CenterMass, Dumpers Depot, and high-volume TDD commodity kiosks."),
        loc("MicroTech", "micro tech, microtech planet, mt", "planet", "Stanton", "Stanton", "MicroTech",
            [true, false, true, true, true, false, true, false], "S1-Capital", "microTech Corp",
            "Stanton IV — terraformed alpine ice world home to New Babbage and Port Tressler LEO station, orbited by Calliope, Clio, and Euterpe."),
        loc("New Babbage", "new babage, babbage, nbis, new babbage spaceport", "city", "Stanton", "MicroTech", "MicroTech",
            [true, false, true, true, true, false, true, false], "XS-XL + Hangars", "microTech Corp",
            "High-tech flagship landing zone on microTech featuring Brentworth Care Center hospital, MT Planetary Services TDD, and The Commons expo/component shops."),

        // === STANTON LEO ORBITAL STATIONS ===
        loc("Everus Harbor", "everest harbor, everis harbor, everus, hurston leo, hurston orbital", "space_station", "Stanton", "Hurston", "Hurston",
            [true, false, false, true, false, true, true, false], "XS-XL + Docking Collar", "Hurston Dynamics",
            "Low-Earth-Orbit (LEO) station directly above Hurston & Lorville. Features Medical Clinic (Tier 2 respawn), Cargo Deck & freight elevators, Platinum Bay ship components, and large docking collars for capital/sub-cap transfers."),
        loc("Baijini Point", "bajini point, baijini, arccorp leo, arccorp station", "space_station", "Stanton", "ArcCorp", "ArcCorp",
            [true, false, false, true, false, true, true, false], "XS-XL + Docking Collar", "ArcCorp",
            "LEO orbital station directly above Area18 on ArcCorp with Medical Clinic, Cargo Deck, freight elevators, Armor/Weapon shops, and capital docking collars."),
        loc("Port Tressler", "tressler, port tresler, microtech leo, microtech station", "space_station", "Stanton", "MicroTech", "MicroTech",
            [true, false, false, true, false, true, true, false], "XS-XL + Docking Collar", "microTech Corp",
            "LEO orbital station above New Babbage / microTech with Medical Clinic, Cargo Deck, Platinum Bay components, and capital docking collars."),
        loc("Seraphim Station", "serafim station, seraphim, port olisar, crusader leo, crusader station", "space_station", "Stanton", "Crusader", "Crusader",
            [true, false, false, true, false, true, true, false], "XS-XL + Docking Collar", "Crusader Security",
            "Crusader's modern LEO orbital station above Orison (successor to Port Olisar) featuring Medical Clinic, Cargo Deck, Platinum Bay, and large docking collars."),
        loc("Grim HEX", "grimhex, grim hex, green hex", "space_station", "Stanton", "Yela", "Yela",
            [true, false, true, true, false, true, true, true], "XS-Large", "Outlaw / Nine Tails",
            "Outlaw asteroid station hidden inside Yela's belt. Accepts Crimestat pilots, includes Medical Clinic, NQA commodity terminal, Dumper's Depot, and underground racing/bounty hubs."),

        // === STANTON MOONS & KEY OUTPOSTS / POIS ===
        loc("Arial", "hurston 1, arial moon", "moon", "Stanton", "Hurston", "Arial",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "Hurston Dynamics",
            "First moon of Hurston — extreme volcanic heat requiring a Pembroke suit; rich in HDMS Bezdek & Lathan commodity/vehicle pads and surface minerals."),
        loc("HDMS-Bezdek", "bezdek, hdms bezdek", "outpost", "Stanton", "Arial", "Arial",
            [true, false, false, false, false, true, true, false], "Ground Pads", "Hurston Dynamics",
            "Hurston Dynamics mining outpost on Arial with vehicle spawn pads and cargo elevators."),
        loc("HDMS-Lathan", "lathan, hdms lathan", "outpost", "Stanton", "Arial", "Arial",
            [true, false, false, false, false, true, true, false], "Ground Pads", "Hurston Dynamics",
            "Hurston Dynamics mining outpost on Arial with freight elevators and vehicle pads."),
        loc("Aberdeen", "hurston 2, aberdeen moon", "moon", "Stanton", "Hurston", "Aberdeen",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "Hurston Dynamics",
            "Second moon of Hurston — dense sulfurous atmosphere and prime Greycat ROC Hadanite gem mining moon (bring a Pembroke thermal suit). Also houses Klescher Prison."),
        loc("Klescher Rehabilitation Facility", "klescher, prison, klescher prison", "poi", "Stanton", "Aberdeen", "Aberdeen",
            [true, false, false, true, false, false, true, false], "Restricted", "UEE / Hurston Security",
            "Maximum-security correctional facility on Aberdeen where Crimestat offenders mine ore or complete maintenance for merits."),
        loc("HDMS-Anderson", "anderson, hdms anderson", "outpost", "Stanton", "Aberdeen", "Aberdeen",
            [true, false, false, false, false, true, true, false], "Ground Pads", "Hurston Dynamics",
            "Mining & ROC staging outpost on Aberdeen."),
        loc("HDMS-Norgaard", "norgaard, hdms norgaard", "outpost", "Stanton", "Aberdeen", "Aberdeen",
            [true, false, false, false, false, true, true, false], "Ground Pads", "Hurston Dynamics",
            "Mining & vehicle spawn outpost on Aberdeen."),
        loc("Magda", "hurston 3, magda moon", "moon", "Stanton", "Hurston", "Magda",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "Hurston Dynamics",
            "Third moon of Hurston with HDMS Hahn & Perlman mining outposts."),
        loc("Ita", "hurston 4, ita moon", "moon", "Stanton", "Hurston", "Ita",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "Hurston Dynamics",
            "Fourth moon of Hurston with HDMS Ryder & Woodruff outposts."),
        loc("Cellin", "crusader 1, cellin moon", "moon", "Stanton", "Crusader", "Cellin",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "Crusader",
            "Crusader's volcanic moon hosting Security Post Kareah in orbit plus Gallete, Terra Mills, and Tram & Myers surface outposts."),
        loc("Security Post Kareah", "kareah, spk, security post kareah", "space_station", "Stanton", "Cellin", "Cellin",
            [true, false, false, false, false, false, false, false], "XS-Medium", "Crusader Security",
            "Lawful security station orbiting Cellin guarded by Crusader Security turrets; location of the CrimeStat clearing terminal."),
        loc("Daymar", "crusader 2, daymar moon", "moon", "Stanton", "Crusader", "Daymar",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "Crusader",
            "Arid desert moon of Crusader ideal for mild-weather ROC Hadanite gem mining, Shubin SCD-1 cargo, Kudre Ore caves, and Brio's Breaker Yard."),
        loc("Brio's Breaker Yard", "brios, brios breaker yard, brio", "outpost", "Stanton", "Daymar", "Daymar",
            [true, false, true, false, false, true, false, true], "Surface Dirt Pad", "Unregulated / NQA",
            "No-Questions-Asked salvage & drug commodity scrapyard on Daymar; hot PvP ambush zone with high-margin RMC/Maze buyouts."),
        loc("Yela", "crusader 3, yela moon", "moon", "Stanton", "Crusader", "Yela",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "Crusader",
            "Cryo-moon surrounded by a dense asteroid ring housing Grim HEX, surface drug labs (Jumptown / NT-999-XX), and fast asteroid mining clusters."),
        loc("Jumptown", "jump town, jt", "poi", "Stanton", "Yela", "Yela",
            [false, false, true, false, false, false, false, true], "Unmarked Surface", "Outlaw",
            "Contested Maze/illegal narcotics lab on Yela's snowy flats with no quantum marker — reach via bearing from nearby outposts."),
        loc("Lyria", "arccorp 1, lyria moon", "moon", "Stanton", "ArcCorp", "Lyria",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "ArcCorp",
            "Cryo-moon of ArcCorp famous for dense Quantanium & Taranite surface rock clusters, Shubin SAL-2/SAL-5, and Paradise Cove."),
        loc("Wala", "arccorp 2, wala moon", "moon", "Stanton", "ArcCorp", "Wala",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "ArcCorp",
            "Crystalline moon of ArcCorp hosting ArcCorp Mining Areas 045/048/056/061, Samson & Son's salvage yard, and Shady Glen Farms."),
        loc("Samson & Son's Salvage Center", "samson and sons, samsons salvage, samson salvage", "outpost", "Stanton", "Wala", "Wala",
            [true, false, true, false, false, true, false, true], "Surface Pad", "Unregulated / NQA",
            "NQA scrapyard commodity terminal on Wala buying salvaged RMC, Construction Materials, and contraband."),
        loc("Calliope", "microtech 1, calliope moon", "moon", "Stanton", "MicroTech", "Calliope",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "microTech Corp",
            "Frozen icy moon of microTech with Rayari Anvik & Kaltag research outposts and Shubin SMCa-6 / SMCa-8 mining sites."),
        loc("Clio", "microtech 2, clio moon", "moon", "Stanton", "MicroTech", "Clio",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "microTech Corp",
            "Glacial moon of microTech with Rayari Cantwell & McGrath outposts."),
        loc("Euterpe", "microtech 3, euterpe moon", "moon", "Stanton", "MicroTech", "Euterpe",
            [true, false, false, false, false, true, false, false], "Ground Outposts", "microTech Corp",
            "Outer moon of microTech hosting The Icebreaker race track, Bud's Growery, and Devlin Scrap & Salvage."),
        loc("Devlin Scrap & Salvage", "devlin, devlin scrap", "outpost", "Stanton", "Euterpe", "Euterpe",
            [true, false, true, false, false, true, false, true], "Surface Pad", "Unregulated / NQA",
            "Salvage & NQA scrapyard terminal on Euterpe."),
        loc("Aaron Halo Belt", "aaron halo, halo belt", "asteroid_belt", "Stanton", "Stanton", "HUR-L1",
            [false, false, false, false, false, false, false, false], "Open Space", "Unclaimed",
            "Dense cylindrical asteroid belt circling Stanton between Crusader and ArcCorp (drop out mid-QT between HUR-L1/ARC-L1 and CRU-L1 for secluded Quantanium & Taranite mining)."),
        loc("Ghost Hollow", "ghost hollow", "poi", "Stanton", "MicroTech", "MicroTech",
            [true, false, false, false, false, false, false, false], "Wreck Site", "Outlaw / Contested",
            "Wrecked Reclaimer site on microTech with Comm Array-linked credit terminals and FPS combat encounters."),

        // === STANTON LAGRANGE STATIONS ===
        loc("HUR-L1 Green Glade Station", "hur l1, hur-l1, green glade", "lagrange_station", "Stanton", "Hurston", "Hurston",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "Hurston / R&R",
            "Hurston Lagrange L1 industrial station with Ore Refinery, MISC Prospector / Greycat ROC ship rentals, Medical Clinic, and asteroid belt access."),
        loc("HUR-L2 Faithful Dream Station", "hur l2, hur-l2, faithful dream", "lagrange_station", "Stanton", "Hurston", "Hurston",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "Hurston / R&R",
            "Hurston Lagrange L2 station with active Ore Refinery, Mining rentals, and Medical Clinic."),
        loc("HUR-L3 Thundering Express Station", "hur l3, hur-l3, thundering express", "lagrange_station", "Stanton", "Hurston", "Hurston",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "Hurston / R&R",
            "Hurston Lagrange L3 rest stop with refueling, repair, Medical Clinic, and food/supplies."),
        loc("HUR-L4 Melodic Fields Station", "hur l4, hur-l4, melodic fields", "lagrange_station", "Stanton", "Hurston", "Hurston",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "Hurston / R&R",
            "Hurston Lagrange L4 rest stop with ship services and Medical Clinic."),
        loc("HUR-L5 High Course Station", "hur l5, hur-l5, high course", "lagrange_station", "Stanton", "Hurston", "Hurston",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "Hurston / R&R",
            "Hurston Lagrange L5 rest stop near component/weapon shops and Medical Clinic."),
        loc("CRU-L1 Ambitious Dream Station", "cru l1, cru-l1, ambitious dream", "lagrange_station", "Stanton", "Crusader", "Crusader",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "Crusader / R&R",
            "Crusader Lagrange L1 flagship mining & salvage hub with Ore Refinery, Prospector rentals, Medical Clinic, and dense asteroid clusters."),
        loc("CRU-L4 Shallow Fields Station", "cru l4, cru-l4, shallow fields", "lagrange_station", "Stanton", "Crusader", "Crusader",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "Crusader / R&R",
            "Crusader Lagrange L4 rest stop & Platinum Bay stop."),
        loc("CRU-L5 Beautiful Glen Station", "cru l5, cru-l5, beautiful glen", "lagrange_station", "Stanton", "Crusader", "Crusader",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "Crusader / R&R",
            "Crusader Lagrange L5 rest stop with armor/weapon kiosks and Medical Clinic."),
        loc("ARC-L1 Wide Forest Station", "arc l1, arc-l1, wide forest", "lagrange_station", "Stanton", "ArcCorp", "ArcCorp",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "ArcCorp / R&R",
            "ArcCorp Lagrange L1 industrial station with Ore Refinery, Prospector rentals, Medical Clinic, and dense Lagrange salvage/asteroid debris."),
        loc("ARC-L2 Lively Pathway Station", "arc l2, arc-l2, lively pathway", "lagrange_station", "Stanton", "ArcCorp", "ArcCorp",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "ArcCorp / R&R",
            "ArcCorp Lagrange L2 refinery station serving Lyria/Wala/Aaron Halo miners."),
        loc("ARC-L3 Modern Express Station", "arc l3, arc-l3, modern express", "lagrange_station", "Stanton", "ArcCorp", "ArcCorp",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "ArcCorp / R&R",
            "ArcCorp Lagrange L3 rest stop with medical & refuel facilities."),
        loc("ARC-L4 Faint Glen Station", "arc l4, arc-l4, faint glen", "lagrange_station", "Stanton", "ArcCorp", "ArcCorp",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "ArcCorp / R&R",
            "ArcCorp Lagrange L4 station with Refinery Deck and Medical Clinic."),
        loc("ARC-L5 Yellow Core Station", "arc l5, arc-l5, yellow core", "lagrange_station", "Stanton", "ArcCorp", "ArcCorp",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "ArcCorp / R&R",
            "ArcCorp Lagrange L5 rest stop & refuel hub."),
        loc("MIC-L1 Shallow Frontier Station", "mic l1, mic-l1, shallow frontier", "lagrange_station", "Stanton", "MicroTech", "MicroTech",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "microTech / R&R",
            "microTech Lagrange L1 industrial station with Ore Refinery, Prospector rentals, Medical Clinic, and quiet asteroid fields."),
        loc("MIC-L2 Long Forest Station", "mic l2, mic-l2, long forest", "lagrange_station", "Stanton", "MicroTech", "MicroTech",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "microTech / R&R",
            "microTech Lagrange L2 Refinery & Medical station."),
        loc("MIC-L3 Endless Odyssey Station", "mic l3, mic-l3, endless odyssey", "lagrange_station", "Stanton", "MicroTech", "MicroTech",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "microTech / R&R",
            "microTech Lagrange L3 rest stop near the outer Stanton rim."),
        loc("MIC-L4 Red Crossroads Station", "mic l4, mic-l4, red crossroads", "lagrange_station", "Stanton", "MicroTech", "MicroTech",
            [true, false, false, true, false, false, true, false], "XS-XL + Docking", "microTech / R&R",
            "microTech Lagrange L4 rest stop."),
        loc("MIC-L5 Modern Icarus Station", "mic l5, mic-l5, modern icarus", "lagrange_station", "Stanton", "MicroTech", "MicroTech",
            [true, true, false, true, true, false, true, false], "XS-XL + Docking", "microTech / R&R",
            "microTech Lagrange L5 station with Refinery Deck."),

        // === STANTON DISTRIBUTION CENTERS & JUMP GATEWAYS ===
        loc("Pyro Gateway", "stanton pyro gateway, pyro jump gate, pyro jump point", "jump_gateway", "Stanton", "Stanton", "Pyro Gateway",
            [true, false, true, true, false, true, true, false], "XS-XL + Docking", "UEE / Customs",
            "Inter-system Stanton -> Pyro Jump Gate & Customs Station with Cargo Deck, Medical Clinic, and commodity trading before crossing to Pyro."),
        loc("Covalex Distribution Centre S4DC05", "covalex s4dc05, s4dc05", "distribution_center", "Stanton", "MicroTech", "MicroTech",
            [true, false, true, false, false, true, false, false], "Pads & Freight Elevators", "Covalex Shipping",
            "Large planetary Distribution Center on microTech with cargo elevators and security/mercenary contract zones."),
        loc("Greycat Stanton I Production Complex-A", "greycat complex, greycat production complex", "distribution_center", "Stanton", "Hurston", "Hurston",
            [true, false, true, false, false, true, false, false], "Pads & Freight Elevators", "Greycat / Hurston",
            "Hurston industrial distribution facility with cargo pads and freight elevators."),
        loc("HDPC-Cassillo", "cassillo, hdpc cassillo", "distribution_center", "Stanton", "Hurston", "Hurston",
            [true, false, true, false, false, true, false, false], "Pads & Freight Elevators", "Hurston Dynamics",
            "Hurston Dynamics distribution center on Hurston."),
        loc("HDPC-Farnesway", "farnesway, hdpc farnesway", "distribution_center", "Stanton", "Hurston", "Hurston",
            [true, false, true, false, false, true, false, false], "Pads & Freight Elevators", "Hurston Dynamics",
            "Hurston Dynamics distribution center on Hurston."),
        loc("Sakura Sun Magnolia Workcenter", "sakura sun, magnolia workcenter", "distribution_center", "Stanton", "Hurston", "Hurston",
            [true, false, true, false, false, true, false, false], "Pads & Freight Elevators", "Sakura Sun",
            "Hurston logistics workcenter hosting cargo contracts and surface combat."),
        loc("Sakura Sun Goldenrod Workcenter", "goldenrod workcenter", "distribution_center", "Stanton", "MicroTech", "MicroTech",
            [true, false, true, false, false, true, false, false], "Pads & Freight Elevators", "Sakura Sun",
            "microTech logistics workcenter with pads and freight elevators."),
        loc("Dupree Industrial Manufacturing Facility", "dupree industrial", "distribution_center", "Stanton", "Hurston", "Hurston",
            [true, false, true, false, false, true, false, false], "Pads & Freight Elevators", "Hurston Dynamics",
            "Hurston industrial distribution facility."),

        // === PYRO SYSTEM ===
        loc("Pyro I", "pyro 1", "planet", "Pyro", "Pyro", "Pyro I",
            [true, false, false, false, false, false, false, false], "Surface Outposts", "Outlaw / Unclaimed",
            "Innermost scorched planet of Pyro near extreme solar flare danger."),
        loc("Monox", "pyro 2, pyro ii", "planet", "Pyro", "Pyro", "Monox",
            [true, false, false, false, false, true, false, false], "Surface Outposts", "Rough & Ready / Headhunters",
            "Pyro II — heavily polluted frontier planet orbited by Checkmate Station, with Sunset Mesa and Jackson's Swap outposts."),
        loc("Checkmate Station", "checkmate, check mate", "space_station", "Pyro", "Monox", "Monox",
            [true, true, true, true, false, true, true, true], "XS-XL + Docking", "Rough & Ready",
            "Major Pyro frontier hub orbiting Monox with Medical Clinic, Cargo Deck, Refinery/Contested Zone access, and black-market commodity kiosks."),
        loc("Bloom", "pyro 3, pyro iii", "planet", "Pyro", "Pyro", "Bloom",
            [true, false, false, false, false, true, false, false], "Surface Outposts", "Citizens for Prosperity / Headhunters",
            "Pyro III — lush temperate frontier world orbited by Orbituary station; rich in Stileron/Riccite mining and surface settlements like Shepherd's Rest."),
        loc("Orbituary", "orbituary station, obituary", "space_station", "Pyro", "Bloom", "Bloom",
            [true, true, true, true, false, true, true, true], "XS-XL + Docking", "Citizens for Prosperity",
            "Major orbital station above Bloom in Pyro featuring Medical Clinic, Cargo & Freight Elevators, Refinery access, and Contested Zone."),
        loc("Stanton Gateway", "pyro stanton gateway, stanton jump gate", "jump_gateway", "Pyro", "Pyro", "Stanton Gateway",
            [true, false, true, true, false, true, true, false], "XS-XL + Docking", "UEE / Customs",
            "Pyro-side jump gateway back to Stanton with station clinic, fuel, and freight elevators."),
        loc("Pyro IV", "pyro 4", "moon", "Pyro", "Pyro V", "Pyro IV",
            [true, false, false, false, false, true, false, false], "Surface Outposts", "Citizens for Prosperity / Outlaws",
            "Volcanic frontier world captured in Pyro V's outer orbit featuring Chawla's Beach, Sacren's Plot, and Fallow Field."),
        loc("Pyro V", "pyro 5", "planet", "Pyro", "Pyro", "Pyro V",
            [false, false, false, false, false, false, false, false], "Gas Giant", "Unclaimed",
            "Massive green gas giant of Pyro orbited by Pyro IV and six moons (Ignis, Vatra, Adir, Fairo, Fuego)."),
        loc("Ignis", "pyro 5a, ignis moon", "moon", "Pyro", "Pyro V", "Ignis",
            [true, false, false, false, false, true, false, false], "Surface Outposts", "Outlaw", "Volcanic moon of Pyro V (Ashland outpost)."),
        loc("Vatra", "pyro 5b, vatra moon", "moon", "Pyro", "Pyro V", "Vatra",
            [true, false, false, false, false, true, false, false], "Surface Outposts", "Outlaw", "Arid moon of Pyro V (Seer's Canyon outpost)."),
        loc("Adir", "pyro 5c, adir moon", "moon", "Pyro", "Pyro V", "Adir",
            [true, false, false, false, false, true, false, false], "Surface Outposts", "Outlaw", "Moon of Pyro V (Prophet's Peak outpost)."),
        loc("Fairo", "pyro 5d, fairo moon", "moon", "Pyro", "Pyro V", "Fairo",
            [true, false, false, false, false, false, false, false], "Open", "Unclaimed", "Rocky moon of Pyro V."),
        loc("Fuego", "pyro 5e, fuego moon", "moon", "Pyro", "Pyro V", "Fuego",
            [true, false, false, false, false, false, false, false], "Open", "Unclaimed", "Rocky moon of Pyro V."),
        loc("Terminus", "pyro 6, pyro vi", "planet", "Pyro", "Pyro", "Terminus",
            [true, false, false, false, false, true, false, false], "Surface Outposts", "XenoThreat / Headhunters",
            "Pyro VI — frigid outer dwarf world orbited by XenoThreat stronghold Ruin Station."),
        loc("Ruin Station", "ruin, pyro ruin", "space_station", "Pyro", "Terminus", "Terminus",
            [true, true, true, true, false, true, true, true], "XS-XL + Docking", "XenoThreat",
            "XenoThreat headquarters orbiting Terminus (Pyro VI) with Medical Clinic, Cargo Deck, NQA commodity trading, and Contested Zone."),
        loc("Starlight Service Station", "starlight, starlight service", "space_station", "Pyro", "Pyro", "Bloom",
            [true, true, false, true, false, true, true, false], "XS-Large", "Independent",
            "Deep-space Pyro refueling, repair, and refinery stop."),
        loc("Patch City", "patch city", "space_station", "Pyro", "Pyro", "Monox",
            [true, false, true, true, false, true, true, true], "XS-Large", "Rough & Ready",
            "Junk-built Pyro orbital station offering fuel, repairs, Clinic, and scrap/cargo sales."),
        loc("Gaslight", "gaslight station", "space_station", "Pyro", "Pyro", "Pyro V",
            [true, false, false, true, false, true, true, false], "XS-Large", "Citizens for Prosperity",
            "Pyro fuel and logistics rest station near Pyro V."),
        loc("Rod's Fuel 'N Supplies", "rods fuel, rods fuel n supplies", "space_station", "Pyro", "Pyro", "Pyro V",
            [true, false, false, true, false, true, true, false], "XS-Large", "Rough & Ready",
            "Pyro orbital fuel depot & supply hub."),
        loc("Rat's Nest", "rats nest, rat's nest", "space_station", "Pyro", "Pyro", "Pyro V",
            [true, false, true, true, false, true, true, true], "XS-Large", "Rough & Ready",
            "Pyro orbital scrapyard/refuel station."),
        loc("Endgame", "endgame station", "space_station", "Pyro", "Pyro", "Terminus",
            [true, false, false, true, false, true, true, false], "XS-Large", "Rough & Ready",
            "Outer Pyro orbital refueling & repair station near Terminus."),
        loc("Dudley & Daughters", "dudley and daughters, dudley", "space_station", "Pyro", "Pyro", "Terminus",
            [true, false, false, true, false, true, true, false], "XS-Large", "Independent",
            "Pyro orbital rest & repair station."),
        loc("Megumi Refueling", "megumi, megumi refueling", "space_station", "Pyro", "Pyro", "Bloom",
            [true, false, false, true, false, true, true, false], "XS-Large", "Citizens for Prosperity",
            "Pyro orbital refueling depot."),
        loc("Nyx Gateway", "nyx jump gate, pyro nyx gateway", "jump_gateway", "Pyro", "Pyro", "Nyx Gateway",
            [true, false, false, false, false, false, false, false], "Jump Point", "Frontier",
            "Jump Gateway linking Pyro to the Nyx star system."),

        // === NYX SYSTEM ===
        loc("Delamar", "delamar asteroid, nyx delamar", "planet", "Nyx", "Nyx", "Delamar",
            [true, true, true, true, true, true, true, false], "XS-XL + Hangars", "People's Alliance of Levski",
            "Dense protoplanet in Nyx's Glaciem Ring housing the subterranean settlement of Levski."),
        loc("Levski", "levski station, levski city", "city", "Nyx", "Delamar", "Delamar",
            [true, true, true, true, true, true, true, false], "XS-XL + Hangars", "People's Alliance of Levski",
            "Historic anti-corporate subterranean hub carved into Delamar with Bazaar, Clinic, Ship Dealer (Teach's), and commodity kiosks."),
        loc("Glaciem Ring", "glaciem, glaciem asteroid ring", "asteroid_belt", "Nyx", "Nyx", "Glaciem Ring",
            [false, false, false, false, false, false, false, false], "Open Space", "Unclaimed",
            "Dense icy asteroid ring enveloping Delamar in the Nyx system."),
        loc("Pyro Gateway (Nyx)", "nyx pyro gateway", "jump_gateway", "Nyx", "Nyx", "Pyro Gateway",
            [true, false, false, false, false, false, false, false], "Jump Point", "Frontier",
            "Jump point returning from Nyx back to Pyro."),
    ]
}

pub struct UniverseAtlas {
    last_sync_epoch: Mutex<f64>,
    last_sync_source: Mutex<String>,
    last_sync_error: Mutex<String>,
}

impl Default for UniverseAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl UniverseAtlas {
    pub fn new() -> Self {
        Self {
            last_sync_epoch: Mutex::new(0.0),
            last_sync_source: Mutex::new("builtin".to_string()),
            last_sync_error: Mutex::new(String::new()),
        }
    }

    pub fn seed_builtin_if_empty(&self, store: &MemoryStore) {
        let seed = builtin_locations_seed();
        store.upsert_universe_locations(&seed);
        // Also fold in any UEX economy_terminals rows already cached in SQLite
        let econ_rows = store.list_economy_terminal_rows();
        if !econ_rows.is_empty() {
            let extra = convert_economy_terminals_to_locations(&econ_rows);
            store.upsert_universe_locations(&extra);
        }
    }

    pub async fn ensure_synced(&self, http: &reqwest::Client, store: &MemoryStore) {
        self.seed_builtin_if_empty(store);
        let now = now_epoch();
        let stale = {
            let g = self.last_sync_epoch.lock().unwrap_or_else(|e| e.into_inner());
            *g <= 0.0 || (now - *g) > 1800.0
        };
        if stale {
            let _ = self.force_sync(http, store).await;
        }
    }

    pub async fn force_sync(&self, http: &reqwest::Client, store: &MemoryStore) -> Value {
        self.seed_builtin_if_empty(store);
        let endpoints = [
            ("star_system", format!("{UEX_BASE}/star_systems")),
            ("planet", format!("{UEX_BASE}/planets")),
            ("moon", format!("{UEX_BASE}/moons")),
            ("space_station", format!("{UEX_BASE}/space_stations")),
            ("city", format!("{UEX_BASE}/cities")),
            ("outpost", format!("{UEX_BASE}/outposts")),
            ("poi", format!("{UEX_BASE}/poi")),
        ];

        let futs = endpoints.iter().map(|(kind, url)| {
            let kind_s = (*kind).to_string();
            let url_s = url.clone();
            async move {
                let res = http
                    .get(&url_s)
                    .header("User-Agent", "AETHER-SC-Companion/1.0")
                    .timeout(std::time::Duration::from_secs(9))
                    .send()
                    .await;
                match res {
                    Ok(r) if r.status().is_success() => match r.json::<Value>().await {
                        Ok(v) => Ok((kind_s, v)),
                        Err(e) => Err(format!("{url_s}: {e}")),
                    },
                    Ok(r) => Err(format!("{url_s}: HTTP {}", r.status().as_u16())),
                    Err(e) => Err(format!("{url_s}: {e}")),
                }
            }
        });

        let results = futures_util::future::join_all(futs).await;
        let mut parsed_rows: Vec<UniverseLocationRow> = Vec::new();
        let mut errs: Vec<String> = Vec::new();
        let ts = now_epoch();

        for item in results {
            match item {
                Ok((kind, payload)) => {
                    let arr = payload["data"].as_array().cloned().unwrap_or_default();
                    for entry in arr {
                        if let Some(row) = parse_uex_spatial_entry(&kind, &entry, ts) {
                            parsed_rows.push(row);
                        }
                    }
                }
                Err(e) => errs.push(e),
            }
        }

        let synced_uex = store.upsert_universe_locations(&parsed_rows);
        let econ_rows = store.list_economy_terminal_rows();
        let extra_econ = convert_economy_terminals_to_locations(&econ_rows);
        let synced_econ = store.upsert_universe_locations(&extra_econ);
        let total = store.count_universe_locations();

        {
            *self.last_sync_epoch.lock().unwrap_or_else(|e| e.into_inner()) = ts;
            *self.last_sync_source.lock().unwrap_or_else(|e| e.into_inner()) = if synced_uex > 0 {
                format!("uex_2.0 ({synced_uex} records) + builtin + econ ({synced_econ})")
            } else {
                format!("builtin + econ ({synced_econ})")
            };
            *self.last_sync_error.lock().unwrap_or_else(|e| e.into_inner()) = errs.join("; ");
        }

        json!({
            "ok": synced_uex > 0 || errs.is_empty(),
            "uex_synced": synced_uex,
            "economy_terminals_folded": synced_econ,
            "total_locations": total,
            "errors": errs,
        })
    }

    pub fn status_json(&self, store: &MemoryStore) -> Value {
        json!({
            "total_locations": store.count_universe_locations(),
            "last_sync_epoch": *self.last_sync_epoch.lock().unwrap_or_else(|e| e.into_inner()),
            "last_sync_source": self.last_sync_source.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            "last_sync_error": self.last_sync_error.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        })
    }

    pub fn search_locations(
        &self,
        store: &MemoryStore,
        query: &str,
        system_filter: Option<&str>,
        limit: usize,
    ) -> Vec<(UniverseLocationRow, f64)> {
        self.seed_builtin_if_empty(store);
        let all = store.list_universe_locations(system_filter);
        let q_trim = query.trim();
        if q_trim.is_empty() {
            return all.into_iter().take(limit).map(|r| (r, 1.0)).collect();
        }
        let mut scored: Vec<(UniverseLocationRow, f64)> = all
            .into_iter()
            .filter_map(|row| {
                let sc = score_location_match(q_trim, &row);
                if sc >= 0.45 {
                    Some((row, sc))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(limit);
        scored
    }

    pub fn resolve_location(&self, store: &MemoryStore, query: &str) -> Option<(UniverseLocationRow, f64)> {
        self.seed_builtin_if_empty(store);
        let cleaned = strip_location_wrappers(query);
        if cleaned.is_empty() {
            return None;
        }
        let all = store.list_universe_locations(None);
        let mut best: Option<(UniverseLocationRow, f64)> = None;
        for row in all {
            let sc = score_location_match(&cleaned, &row);
            if sc >= 0.72 && best.as_ref().map_or(true, |(_, bs)| sc > *bs) {
                best = Some((row, sc));
            }
        }
        best
    }

    pub fn extract_location_from_utterance(
        &self,
        store: &MemoryStore,
        utterance: &str,
    ) -> Option<(UniverseLocationRow, f64)> {
        self.seed_builtin_if_empty(store);
        let candidate = strip_location_wrappers(utterance);
        if candidate.is_empty() {
            return None;
        }
        // Guard against ship manufacturer false positives like "Crusader C2" or "Crusader Spirit"
        let low = utterance.to_lowercase();
        if ["crusader c1", "crusader a1", "crusader c2", "crusader m2", "crusader a2", "crusader spirit", "crusader intrepid", "crusader mercury", "crusader ares"]
            .iter()
            .any(|p| low.contains(p))
        {
            return None;
        }

        if let Some((row, sc)) = self.resolve_location(store, &candidate) {
            if sc >= 0.78 {
                return Some((row, sc));
            }
        }

        // Slide n-grams (up to 4 tokens) over cleaned utterance to isolate embedded POI/station names
        let words: Vec<&str> = candidate
            .split_whitespace()
            .filter(|w| !w.is_empty())
            .collect();
        if words.len() >= 2 && words.len() <= 14 {
            let all = store.list_universe_locations(None);
            let mut best: Option<(UniverseLocationRow, f64)> = None;
            for n in (1..=words.len().min(4)).rev() {
                for start in 0..=words.len() - n {
                    let span = words[start..start + n].join(" ");
                    if span.len() < 4 {
                        continue;
                    }
                    if matches!(span.to_lowercase().as_str(), "station" | "harbor" | "planet" | "moon" | "system" | "city" | "star" | "gateway") {
                        continue;
                    }
                    for row in &all {
                        let sc = score_location_match(&span, row);
                        if sc >= 0.84 && best.as_ref().map_or(true, |(_, bs)| sc > *bs) {
                            best = Some((row.clone(), sc));
                        }
                    }
                }
            }
            return best;
        }
        None
    }
}

fn strip_location_wrappers(raw: &str) -> String {
    let mut s = raw
        .trim()
        .replace(['?', '!', '.', ',', '"', '\''], " ");
    let lower_prefixes = [
        "hey aether",
        "hey, aether",
        "aether",
        "hey ted",
        "can you",
        "could you",
        "please",
        "show me where",
        "show me the",
        "show me",
        "pull up",
        "bring up",
        "zoom in on",
        "zoom to",
        "focus on",
        "focus the map on",
        "where is the",
        "where is",
        "where's",
        "what is",
        "tell me about",
        "locate the",
        "locate",
        "find the",
        "find",
    ];
    let mut changed = true;
    while changed {
        changed = false;
        let low = s.trim().to_lowercase();
        for p in &lower_prefixes {
            if let Some(rest) = low.strip_prefix(p) {
                let trimmed_len = s.trim().len() - rest.len();
                let next = s.trim()[trimmed_len..].trim().to_string();
                if next.len() != s.trim().len() {
                    s = next;
                    changed = true;
                    break;
                }
            }
        }
    }
    let lower_suffixes = ["on the map", "on the starmap", "on the holo", "in star citizen", "in the verse"];
    for suf in &lower_suffixes {
        let low = s.trim().to_lowercase();
        if low.ends_with(suf) {
            let cut = s.trim().len().saturating_sub(suf.len());
            s = s.trim()[..cut].trim().to_string();
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn score_location_match(query: &str, row: &UniverseLocationRow) -> f64 {
    let q_low = query.trim().to_lowercase();
    if q_low.is_empty() {
        return 0.0;
    }
    let mut candidates: Vec<String> = vec![row.name.to_lowercase()];
    for al in row.aliases.split(',') {
        let t = al.trim().to_lowercase();
        if !t.is_empty() {
            candidates.push(t);
        }
    }
    // Also accept base station name without trailing " Station" (e.g. "Seraphim" -> "Seraphim Station")
    let stripped_station = row
        .name
        .to_lowercase()
        .replace(" station", "")
        .trim()
        .to_string();
    if stripped_station.len() >= 4 && stripped_station != row.name.to_lowercase() {
        candidates.push(stripped_station);
    }

    let mut best = 0.0f64;
    let q_phon = phonetic_code(&q_low);

    for cand in &candidates {
        if cand == &q_low {
            return 1.0;
        }
        let cand_phon = phonetic_code(cand);
        if !q_phon.is_empty() && cand_phon == q_phon {
            best = best.max(0.96);
        }
        let lev = normalized_levenshtein(&q_low, cand);
        if lev >= 0.74 {
            best = best.max(lev * 0.94);
        }
        if !q_phon.is_empty() && !cand_phon.is_empty() {
            let plev = normalized_levenshtein(&q_phon, &cand_phon);
            if plev >= 0.80 {
                best = best.max(plev * 0.93);
            }
        }
        if cand.contains(&q_low) && q_low.len() >= 4 {
            let ratio = q_low.len() as f64 / cand.len().max(1) as f64;
            if ratio >= 0.45 {
                best = best.max(0.82 + 0.10 * ratio);
            }
        }
    }

    let tok_score = econ_location_match_score(query, &[&row.name, &row.aliases]);
    if tok_score >= 60 {
        best = best.max(0.88);
    } else if tok_score >= 30 {
        best = best.max(0.76);
    }

    // Prefer major canonical bodies slightly on ties so "Hurston" beats "HDMS-..." on ambiguous partial inputs
    if row.source == "builtin" && matches!(row.kind.as_str(), "planet" | "space_station" | "city" | "moon" | "lagrange_station") {
        best = (best + 0.02).min(1.0);
    }
    best
}

fn parse_uex_spatial_entry(kind: &str, v: &Value, ts: f64) -> Option<UniverseLocationRow> {
    let name = v["name"]
        .as_str()
        .or_else(|| v["nickname"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let star_system = v["star_system_name"]
        .as_str()
        .or_else(|| v["star_system"].as_str())
        .unwrap_or_else(|| if kind == "star_system" { &name } else { "Stanton" })
        .trim()
        .to_string();
    let planet = v["planet_name"].as_str().unwrap_or("").trim();
    let moon = v["moon_name"].as_str().unwrap_or("").trim();
    let parent_body = if !moon.is_empty() {
        moon.to_string()
    } else if !planet.is_empty() {
        planet.to_string()
    } else if kind == "moon" || kind == "planet" {
        star_system.clone()
    } else {
        String::new()
    };
    let orbit_anchor = infer_orbit_anchor(&star_system, &parent_body, kind, &name);
    let bool_flag = |key: &str| -> bool {
        v[key].as_i64().unwrap_or(0) != 0 || v[key].as_bool().unwrap_or(false)
    };
    let effective_kind = if kind == "space_station" && (name.contains("-L") || v["is_lagrange"].as_i64().unwrap_or(0) != 0) {
        "lagrange_station".to_string()
    } else {
        kind.to_string()
    };
    let aliases = v["nickname"].as_str().unwrap_or("").trim().to_string();
    let faction = v["faction_name"].as_str().or_else(|| v["jurisdiction_name"].as_str()).unwrap_or("").trim().to_string();
    let has_ref = bool_flag("has_refinery");
    let has_clinic = bool_flag("has_clinic") || bool_flag("is_medical");
    let has_cargo = bool_flag("has_cargo_center") || bool_flag("has_freight_elevator");
    let has_rental = bool_flag("is_ship_rental") || has_ref;
    let is_armistice = bool_flag("is_armistice");
    let is_nqa = bool_flag("is_nqa");
    let mut pads: Vec<String> = Vec::new();
    for (k, lbl) in [("pad_types", "pad_types"), ("has_docking_port", "Docking Collar")] {
        if let Some(s) = v[k].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            pads.push(s.to_string());
        } else if bool_flag(k) && lbl == "Docking Collar" {
            pads.push("Docking Collar".to_string());
        }
    }
    let summary = format!(
        "{name} ({effective_kind} in {star_system}{}).",
        if parent_body.is_empty() {
            String::new()
        } else {
            format!(", around {parent_body}")
        }
    );
    Some(UniverseLocationRow {
        loc_key: slugify_loc(&name),
        name,
        aliases,
        kind: effective_kind,
        star_system,
        parent_body,
        orbit_anchor,
        has_quantum_marker: v["has_quantum_marker"].as_i64().unwrap_or(1) != 0,
        has_refinery: has_ref,
        has_tdd: bool_flag("has_trade_terminal") || bool_flag("is_tdd"),
        has_clinic,
        has_ship_rental: has_rental,
        has_cargo_deck: has_cargo,
        is_armistice,
        is_nqa,
        pad_sizes: pads.join(", "),
        faction_or_owner: faction,
        summary,
        source: "uex_2.0".to_string(),
        updated_at: ts,
    })
}

fn convert_economy_terminals_to_locations(rows: &[crate::rag::store::EconomyTerminalRow]) -> Vec<UniverseLocationRow> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for t in rows {
        let primary_place = if !t.space_station.trim().is_empty() {
            t.space_station.trim()
        } else if !t.outpost.trim().is_empty() {
            t.outpost.trim()
        } else if !t.city.trim().is_empty() {
            t.city.trim()
        } else {
            t.display_name.trim()
        };
        if primary_place.is_empty() {
            continue;
        }
        let key = slugify_loc(primary_place);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        let sys = if t.star_system.trim().is_empty() { "Stanton" } else { t.star_system.trim() };
        let parent = if !t.moon.trim().is_empty() {
            t.moon.trim()
        } else if !t.planet.trim().is_empty() {
            t.planet.trim()
        } else {
            sys
        };
        let kind = match t.location_kind.as_str() {
            "space_station" => if primary_place.contains("-L") { "lagrange_station" } else { "space_station" },
            "city" => "city",
            "outpost" => "outpost",
            _ => "poi",
        };
        let anchor = infer_orbit_anchor(sys, parent, kind, primary_place);
        out.push(UniverseLocationRow {
            loc_key: key,
            name: primary_place.to_string(),
            aliases: t.nickname.clone(),
            kind: kind.to_string(),
            star_system: sys.to_string(),
            parent_body: parent.to_string(),
            orbit_anchor: anchor,
            has_quantum_marker: true,
            has_refinery: false,
            has_tdd: t.location_kind == "city" || primary_place.contains("TDD"),
            has_clinic: kind == "space_station" || kind == "city" || kind == "lagrange_station",
            has_ship_rental: false,
            has_cargo_deck: t.has_freight_elevator,
            is_armistice: kind == "city" || kind == "space_station",
            is_nqa: t.is_nqa,
            pad_sizes: if t.max_container_size > 0 { format!("Cargo up to {} SCU", t.max_container_size) } else { String::new() },
            faction_or_owner: String::new(),
            summary: format!("{primary_place} ({kind} in {sys}, {parent}) — active commodity trade terminal synced via UEX."),
            source: "uex_terminal".to_string(),
            updated_at: t.updated_at,
        });
    }
    out
}

pub fn location_services_list(row: &UniverseLocationRow) -> Vec<String> {
    let mut svcs = Vec::new();
    if row.has_clinic { svcs.push("Medical Clinic".to_string()); }
    if row.has_refinery { svcs.push("Ore Refinery".to_string()); }
    if row.has_tdd { svcs.push("Commodity TDD".to_string()); }
    if row.has_cargo_deck { svcs.push("Cargo Deck / Freight Elevator".to_string()); }
    if row.has_ship_rental { svcs.push("Ship Rentals".to_string()); }
    if row.is_nqa { svcs.push("NQA Contraband".to_string()); }
    if row.is_armistice { svcs.push("Armistice Zone".to_string()); }
    svcs
}

pub fn location_to_dossier_json(row: &UniverseLocationRow) -> Value {
    let services = location_services_list(row);
    json!({
        "loc_key": row.loc_key,
        "name": row.name,
        "kind": row.kind,
        "star_system": row.star_system,
        "parent_body": row.parent_body,
        "orbit_anchor": row.orbit_anchor,
        "pad_sizes": row.pad_sizes,
        "services": services,
        "faction_or_owner": row.faction_or_owner,
        "has_quantum_marker": row.has_quantum_marker,
        "summary": row.summary,
        "source": row.source,
    })
}

pub fn format_location_tool_summary(row: &UniverseLocationRow) -> String {
    let services = location_services_list(row);
    let svc_txt = if services.is_empty() {
        "surface/space waypoint".to_string()
    } else {
        services.join(", ")
    };
    let parent_txt = if row.parent_body.is_empty() || row.parent_body.eq_ignore_ascii_case(&row.name) {
        row.star_system.clone()
    } else {
        format!("{} ({})", row.parent_body, row.star_system)
    };
    format!(
        "Location Verified: {} — {} at {} | Pads: {} | Services: {} | {}",
        row.name,
        row.kind.replace('_', " "),
        parent_txt,
        if row.pad_sizes.is_empty() { "Standard" } else { &row.pad_sizes },
        svc_txt,
        row.summary
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_whisper_misspellings_herston_and_everest_harbor() {
        let store = MemoryStore::open(":memory:").unwrap();
        let atlas = UniverseAtlas::new();
        atlas.seed_builtin_if_empty(&store);

        let (hurston, h_score) = atlas
            .extract_location_from_utterance(&store, "Hey Aether, show me Herston")
            .expect("should resolve Herston -> Hurston");
        assert_eq!(hurston.name, "Hurston");
        assert!(h_score >= 0.78);

        let (everus, e_score) = atlas
            .extract_location_from_utterance(&store, "Hey, show me Everest Harbor")
            .expect("should resolve Everest Harbor -> Everus Harbor");
        assert_eq!(everus.name, "Everus Harbor");
        assert_eq!(everus.orbit_anchor, "Hurston");
        assert!(e_score >= 0.78);
    }
}
