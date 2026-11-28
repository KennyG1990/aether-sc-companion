fn main() {
    #[cfg(target_os = "windows")]
    {
        let ico = std::path::Path::new("../packaging/aether.ico");
        if ico.is_file() {
            println!("cargo:rerun-if-changed=../packaging/aether.ico");
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../packaging/aether.ico");
            res.set("ProductName", "AETHER — Star Citizen AI Co-Pilot");
            res.set("FileDescription", "AETHER Autonomous Executive Telemetry & Holographic Engagement Relay");
            let _ = res.compile();
        }
        println!("cargo:rerun-if-changed=../frontend/dist");
        println!("cargo:rerun-if-changed=../docs/STAR_CITIZEN_AND_AETHER_API.md");
    }
}
