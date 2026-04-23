use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=WISPR_SKIP_SIDECAR_BUILD");

    let target = env::var("TARGET").unwrap_or_default();
    if target.contains("windows") {
        if env::var("WISPR_SKIP_SIDECAR_BUILD").ok().as_deref() == Some("1") {
            if let Err(error) = ensure_sidecar_placeholder(&target) {
                panic!("Failed to create sidecar placeholder: {error}");
            }
        } else if let Err(error) = prepare_whisper_sidecar(&target) {
            panic!("Failed to prepare whisper.cpp sidecar: {error}");
        }
    }

    tauri_build::build();
}

fn ensure_sidecar_placeholder(target: &str) -> Result<(), String> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?);
    let binaries_dir = manifest_dir.join("binaries");
    let output_bin = binaries_dir.join(format!("whisper-cpp-{target}{}", exe_suffix(target)));

    if output_bin.exists() {
        return Ok(());
    }

    fs::create_dir_all(&binaries_dir).map_err(|e| e.to_string())?;
    fs::write(&output_bin, b"placeholder sidecar for cargo test\n").map_err(|e| e.to_string())?;
    Ok(())
}

fn prepare_whisper_sidecar(target: &str) -> Result<(), String> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?);
    let binaries_dir = manifest_dir.join("binaries");
    let cache_dir = manifest_dir.join(".cache");
    let whisper_dir = cache_dir.join("whisper.cpp");
    let build_dir = whisper_dir.join("build-tauri");
    let output_bin = binaries_dir.join(format!("whisper-cpp-{target}{}", exe_suffix(target)));

    if output_bin.exists() && !is_placeholder_sidecar(&output_bin) {
        return Ok(());
    }

    fs::create_dir_all(&binaries_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;

    ensure_tool("git")?;
    ensure_tool("cmake")?;

    if !whisper_dir.exists() {
        run(
            Command::new("git")
                .arg("clone")
                .arg("--depth")
                .arg("1")
                .arg("--branch")
                .arg("v1.8.1")
                .arg("https://github.com/ggml-org/whisper.cpp.git")
                .arg(&whisper_dir),
            "git clone whisper.cpp",
        )?;
    }

    run(
        Command::new("cmake")
            .arg("-S")
            .arg(&whisper_dir)
            .arg("-B")
            .arg(&build_dir)
            .arg("-D")
            .arg("BUILD_SHARED_LIBS=OFF")
            .arg("-D")
            .arg("WHISPER_BUILD_TESTS=OFF"),
        "cmake configure whisper.cpp",
    )?;

    run(
        Command::new("cmake")
            .arg("--build")
            .arg(&build_dir)
            .arg("--config")
            .arg("Release")
            .arg("--target")
            .arg("whisper-cli"),
        "cmake build whisper-cli",
    )?;

    let candidate_paths = [
        build_dir.join("bin").join("Release").join(binary_name(target)),
        build_dir.join("bin").join(binary_name(target)),
        build_dir.join("Release").join(binary_name(target)),
    ];

    let built_binary = candidate_paths
        .iter()
        .find(|path| path.exists())
        .ok_or_else(|| "whisper-cli binary was not produced by the CMake build".to_string())?;

    fs::copy(built_binary, &output_bin).map_err(|e| e.to_string())?;
    Ok(())
}

fn is_placeholder_sidecar(path: &PathBuf) -> bool {
    fs::read(path)
        .map(|bytes| bytes.starts_with(b"placeholder sidecar for cargo test"))
        .unwrap_or(false)
}

fn ensure_tool(tool: &str) -> Result<(), String> {
    let output = Command::new("where")
        .arg(tool)
        .output()
        .map_err(|e| e.to_string())?;

    if output.status.success() {
        Ok(())
    } else {
        Err(format!("{tool} is required to build the whisper.cpp sidecar"))
    }
}

fn run(command: &mut Command, description: &str) -> Result<(), String> {
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "{description} failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
    ))
}

fn binary_name(target: &str) -> String {
    format!("whisper-cli{}", exe_suffix(target))
}

fn exe_suffix(target: &str) -> &'static str {
    if target.contains("windows") {
        ".exe"
    } else {
        ""
    }
}
