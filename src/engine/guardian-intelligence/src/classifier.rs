use guardian_core::types::WorkloadCategory;

/// Classifies a process into a storage workload category using executable name and path.
/// Never treats unknown processes as errors; falls back to `WorkloadCategory::Unknown`.
pub fn classify_process(process_name: &str, exe_path: Option<&str>) -> WorkloadCategory {
    let name = process_name.to_ascii_lowercase();
    let path = exe_path.map(|p| p.to_ascii_lowercase()).unwrap_or_default();

    if matches!(
        name.as_str(),
        "system"
            | "svchost.exe"
            | "csrss.exe"
            | "smss.exe"
            | "services.exe"
            | "lsass.exe"
            | "wininit.exe"
            | "dwm.exe"
            | "explorer.exe"
            | "searchindexer.exe"
            | "tiworker.exe"
            | "trustedinstaller.exe"
            | "msmpeng.exe"
    ) || path.contains("\\windows\\system32\\")
    {
        return WorkloadCategory::SystemActivity;
    }

    if matches!(
        name.as_str(),
        "ollama.exe" | "ollama_llama_server.exe" | "lm studio.exe" | "python.exe" | "python3.exe"
    ) || path.contains("ollama")
        || path.contains("huggingface")
        || path.contains("lm-studio")
    {
        return WorkloadCategory::AiApplications;
    }

    if matches!(
        name.as_str(),
        "cargo.exe"
            | "rustc.exe"
            | "msbuild.exe"
            | "cl.exe"
            | "link.exe"
            | "lld-link.exe"
            | "cmake.exe"
            | "ninja.exe"
            | "gradle.exe"
            | "dotnet.exe"
            | "tsc.exe"
            | "esbuild.exe"
    ) {
        return WorkloadCategory::BuildSystems;
    }

    if matches!(
        name.as_str(),
        "npm.exe" | "pnpm.exe" | "yarn.exe" | "pip.exe" | "uv.exe" | "winget.exe" | "choco.exe"
    ) {
        return WorkloadCategory::PackageManagers;
    }

    if matches!(
        name.as_str(),
        "code.exe"
            | "devenv.exe"
            | "rider64.exe"
            | "idea64.exe"
            | "rustrover64.exe"
            | "cursor.exe"
            | "windsurf.exe"
            | "git.exe"
            | "node.exe"
    ) {
        return WorkloadCategory::DevelopmentTools;
    }

    if matches!(
        name.as_str(),
        "chrome.exe" | "msedge.exe" | "msedgewebview2.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "arc.exe"
    ) {
        return WorkloadCategory::Browsers;
    }

    if matches!(
        name.as_str(),
        "steam.exe" | "epicgameslauncher.exe" | "riotclientservices.exe"
    ) || path.contains("\\steamapps\\")
    {
        return WorkloadCategory::Games;
    }

    if matches!(
        name.as_str(),
        "onedrive.exe" | "dropbox.exe" | "discord.exe" | "slack.exe" | "spotify.exe" | "teams.exe"
    ) {
        return WorkloadCategory::BackgroundApps;
    }

    WorkloadCategory::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_known_processes_accurately() {
        assert_eq!(classify_process("cargo.exe", None), WorkloadCategory::BuildSystems);
        assert_eq!(classify_process("chrome.exe", None), WorkloadCategory::Browsers);
        assert_eq!(classify_process("ollama.exe", None), WorkloadCategory::AiApplications);
        assert_eq!(classify_process("svchost.exe", None), WorkloadCategory::SystemActivity);
        assert_eq!(classify_process("mystery.exe", None), WorkloadCategory::Unknown);
    }
}
