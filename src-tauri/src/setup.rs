use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

use crate::settings::Settings;
use crate::transcribe_local;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub node_available: bool,
    pub cargo_available: bool,
    pub cmake_available: bool,
    pub msvc_available: bool,
    pub selected_model_downloaded: bool,
    pub sidecar_ready: bool,
    pub summary: String,
    pub recommended_action: String,
}

pub fn get_setup_status(app_dir: &PathBuf, settings: &Settings) -> SetupStatus {
    let node_available = command_exists("node");
    let cargo_available = command_exists("cargo");
    let cmake_available = command_exists("cmake");
    let msvc_available = windows_msvc_available();
    let selected_model_downloaded = app_dir
        .join(transcribe_local::model_filename(&settings.whisper_model))
        .exists();
    let sidecar_ready = expected_sidecar_path().exists();

    let missing = [
        (!cargo_available, "Rust"),
        (!cmake_available, "CMake"),
        (!msvc_available, "Visual C++ Build Tools"),
        (!selected_model_downloaded && settings.engine == "local", "Whisper model"),
        (!sidecar_ready && settings.engine == "local", "whisper.cpp sidecar"),
    ]
    .into_iter()
    .filter_map(|(missing, label)| missing.then_some(label))
    .collect::<Vec<_>>();

    let summary = if missing.is_empty() {
        "Windows setup looks good.".to_string()
    } else {
        format!("Missing: {}", missing.join(", "))
    };

    let recommended_action = if !cargo_available || !cmake_available || !msvc_available {
        "Install Rust, CMake, and Visual C++ Build Tools, then restart the app.".to_string()
    } else if settings.engine == "local" && !selected_model_downloaded {
        "Download the selected local Whisper model from the Engine section.".to_string()
    } else if settings.engine == "local" && !sidecar_ready {
        "Run a Tauri build once the toolchain is installed so the whisper.cpp sidecar can be prepared.".to_string()
    } else {
        "You can start dictating now.".to_string()
    };

    SetupStatus {
        node_available,
        cargo_available,
        cmake_available,
        msvc_available,
        selected_model_downloaded,
        sidecar_ready,
        summary,
        recommended_action,
    }
}

fn command_exists(command: &str) -> bool {
    let mut probe = if cfg!(target_os = "windows") {
        let mut cmd = Command::new("where");
        cmd.arg(command);
        cmd
    } else {
        let mut cmd = Command::new("which");
        cmd.arg(command);
        cmd
    };

    probe
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn windows_msvc_available() -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }

    if command_exists("cl") {
        return true;
    }

    let Some(program_files_x86) = std::env::var_os("ProgramFiles(x86)") else {
        return false;
    };

    let vswhere = PathBuf::from(program_files_x86)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");

    if !vswhere.exists() {
        return false;
    }

    Command::new(vswhere)
        .args([
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
        ])
        .output()
        .map(|output| {
            output.status.success() && !String::from_utf8_lossy(&output.stdout).trim().is_empty()
        })
        .unwrap_or(false)
}

fn expected_sidecar_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join(format!("whisper-cpp-{}{}", runtime_target_triple(), exe_suffix()))
}

fn runtime_target_triple() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "x86_64-pc-windows-msvc"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "aarch64-pc-windows-msvc"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "unsupported-target"
    }
}

fn exe_suffix() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        ".exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        ""
    }
}
