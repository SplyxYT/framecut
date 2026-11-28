use std::{env, error::Error, io, path::PathBuf, process::Command};
fn main() -> Result<(), Box<dyn Error>> {
    let mut build = cxx_build::bridge("src/render/bridge.rs");
    build
        .include(".")
        .include("vendor/imgui")
        .include("vendor/imgui/backends")
        .std("c++17")
        .flag_if_supported("/utf-8")
        .flag_if_supported("/EHsc")
        .define("NOMINMAX", None);
    for file in [
        "native/bridge.cpp",
        "vendor/imgui/imgui.cpp",
        "vendor/imgui/imgui_draw.cpp",
        "vendor/imgui/imgui_tables.cpp",
        "vendor/imgui/imgui_widgets.cpp",
        "vendor/imgui/backends/imgui_impl_win32.cpp",
        "vendor/imgui/backends/imgui_impl_dx11.cpp",
    ] {
        build.file(file);
    }
    build.try_compile("framecut_imgui")?;
    for path in ["native", "vendor/imgui", "src/render/bridge.rs", "assets"] {
        println!("cargo:rerun-if-changed={path}");
    }
    for lib in [
        "d3d11",
        "dxgi",
        "d3dcompiler",
        "dwmapi",
        "gdi32",
        "imm32",
        "user32",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
    let resource = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR")?).join("app.res");
    let args = [
        "/nologo",
        "/fo",
        resource.to_str().ok_or("resource path")?,
        "assets/app.rc",
    ];
    let status = match Command::new("rc.exe").args(args).status() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").ok_or("Windows SDK")?)
                .join("Windows Kits/10/bin");
            let mut tools: Vec<_> = sdk
                .read_dir()?
                .filter_map(Result::ok)
                .map(|e| e.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .collect();
            tools.sort();
            Command::new(tools.last().ok_or("Windows SDK rc.exe")?)
                .args(args)
                .status()?
        }
        other => other?,
    };
    if !status.success() {
        return Err("rc.exe failed".into());
    }
    println!("cargo:rustc-link-arg-bin=framecut={}", resource.display());
    Ok(())
}
