fn main() {
    // Tauri supplies a Common Controls v6 manifest. Some MinGW distributions
    // also inject a conflicting default manifest in the final linker step.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        let gcc = std::env::var_os("RUSTC_LINKER").unwrap_or_else(|| "gcc".into());
        if let Ok(out) = std::process::Command::new(gcc).arg("-dumpspecs").output() {
            let specs = String::from_utf8_lossy(&out.stdout);
            let mut lines = specs.lines();
            let marker = "%{!shared:%:if-exists(default-manifest.o%s)}";
            if lines.any(|l| l == "*endfile:") {
                if let Some(line) = lines.next().filter(|l| l.contains(marker)) {
                    let file = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
                        .join("tauri.specs");
                    std::fs::write(
                        &file,
                        format!("*endfile:\n{}\n\n", line.replace(marker, "")),
                    )
                    .unwrap();
                    println!("cargo:rustc-link-arg=-specs={}", file.display());
                }
            }
        }
    }
    tauri_build::build()
}
