// Embeds a UAC manifest so Windows asks for administrator rights when the
// exe is started (WinDivert can only be opened by an elevated process).
// Only applied to the binary, so `cargo test` still runs unelevated.
// Set LOBBYGUARD_NO_MANIFEST=1 to build an unelevated copy for UI work
// (filtering then shows the "administrator rights required" notice).
fn main() {
    println!("cargo:rerun-if-env-changed=LOBBYGUARD_NO_MANIFEST");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let skip = std::env::var_os("LOBBYGUARD_NO_MANIFEST").is_some();
    if os == "windows" && env == "msvc" && !skip {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
        );
    }
}
