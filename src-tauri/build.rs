fn main() {
    tauri_build::build();
    for source in [
        "widget-data.mjs",
        "../src/almanac.ts",
        "../src/pets.ts",
        "../package-lock.json",
    ] {
        println!("cargo:rerun-if-changed={source}");
    }
    let dates = std::process::Command::new("node")
        .arg("widget-data.mjs")
        .output()
        .expect("Node.js 24 is required to build the offline widget calendar");
    assert!(
        dates.status.success(),
        "{}",
        String::from_utf8_lossy(&dates.stderr)
    );
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("widget_dates.rs"), dates.stdout).unwrap();
    {
        for file in [
            "src/dashboard/data.mjs",
            "../src/holidays.ts",
            "../src/work-calendar.json",
        ] {
            println!("cargo:rerun-if-changed={file}");
        }
        let data = std::process::Command::new("node")
            .arg("src/dashboard/data.mjs")
            .output()
            .expect("Node.js 24 is required");
        assert!(
            data.status.success(),
            "{}",
            String::from_utf8_lossy(&data.stderr)
        );
        std::fs::write(out.join("dashboard_dates.rs"), data.stdout).unwrap();
    }
    // Tauri links its icon and Common Controls v6 manifest only into binary targets.
    // The opt-in Windows example needs the same manifest for TaskDialogIndirect.
    #[cfg(all(windows, feature = "native-preview"))]
    println!(
        "cargo:rustc-link-arg-examples={}\\resource.lib",
        std::env::var("OUT_DIR").unwrap()
    );
}
