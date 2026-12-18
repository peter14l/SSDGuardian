use guardian_core::types::WorkloadCategory;

/// Classifies a process into a storage workload category using executable name and path.
/// Never treats unknown processes as errors; falls back to `WorkloadCategory::Unknown`.
pub fn classify_process(process_name: &str, exe_path: Option<&str>) -> WorkloadCategory {
    let raw_name = process_name.to_ascii_lowercase();
    let mut name = raw_name.trim_end_matches(".exe").trim().to_string();
    // normalize macOS helper names: "Google Chrome Helper (Renderer)" -> "google chrome helper"
    if let Some(idx) = name.find(" (") { name = name[..idx].trim().to_string(); }
    let path = exe_path.map(|p| p.to_ascii_lowercase()).unwrap_or_default();
    let path_base = std::path::Path::new(&path).file_name().and_then(|x| x.to_str()).unwrap_or("").trim_end_matches(".exe").to_string();

    // System / OS
    if matches!(
        name.as_str(),
        "system"
            | "registry"
            | "svchost"
            | "csrss"
            | "smss"
            | "services"
            | "lsass"
            | "wininit"
            | "dwm"
            | "explorer"
            | "searchindexer"
            | "tiworker"
            | "trustedinstaller"
            | "msmpeng"
            | "nissrv"
            | "audiodg"
            | "wudfhost"
            | "ntoskrnl"
            // macOS
            | "kernel_task"
            | "launchd"
            | "windowserver"
            | "loginwindow"
            | "syslogd"
            | "opendirectoryd"
            | "diskarbitrationd"
            | "fseventsd"
            | "mds"
            | "mds_stores"
            | "mdworker"
            | "mdworker_shared"
            | "trustd"
            | "securityd"
            | "sandboxd"
            | "coreduetd"
            | "launchservicesd"
            | "airportd"
            | "configd"
            | "powerd"
            | "logd"
            | "notifyd"
            | "usermanagerd"
            | "bluetoothd"
            | "hidd"
            | "cfprefsd"
            | "distnoted"
            | "coreservicesd"
            | "systemstats"
            | "spotlight"
            | "spotlightknowledged"
            | "photoanalysisd"
            | "bird"
            | "cloudd"
            | "nsurlsessiond"
            | "finder"
            | "dock"
            | "iconservicesagent"
            | "tccd"
            | "runningboardd"
            | "symptomsd"
            | "rapportd"
    ) || path.contains("\\windows\\system32\\")
        || path.starts_with("/system/")
        || path.starts_with("/usr/libexec/")
        || path.starts_with("/sbin/")
        || path.contains("/coreservices/")
        || path.contains("/system/library/")
    {
        return WorkloadCategory::SystemActivity;
    }

    // AI / ML
    if matches!(
        name.as_str(),
        "ollama" | "ollama_llama_server" | "lm studio" | "python" | "python3" | "comfyui" | "stable diffusion" | "jan" | "gpt4all"
    ) || path.contains("ollama")
        || path.contains("huggingface")
        || path.contains("lm-studio")
        || path.contains("lmstudio")
        || path.contains("comfyui")
        || path.contains("stable-diffusion")
        || path.contains(".ollama")
    {
        return WorkloadCategory::AiApplications;
    }

    // Build systems / compilers
    if matches!(
        name.as_str(),
        "cargo"
            | "rustc"
            | "rust-analyzer"
            | "msbuild"
            | "cl"
            | "link"
            | "lld-link"
            | "cmake"
            | "ninja"
            | "gradle"
            | "dotnet"
            | "tsc"
            | "esbuild"
            | "swiftc"
            | "swift-frontend"
            | "clang"
            | "clang++"
            | "cc"
            | "c++"
            | "ld"
            | "ld64"
            | "xcodebuild"
            | "make"
            | "bazel"
            | "go"
            | "javac"
            | "sccache"
            | "mold"
            | "vite"
            | "webpack"
            | "turbo"
    ) || path.contains("/deriveddata/")
        || path.contains("/target/debug/")
        || path.contains("/target/release/")
        || path.contains("/cmakefiles/")
    {
        return WorkloadCategory::BuildSystems;
    }

    // Package managers
    if matches!(
        name.as_str(),
        "npm" | "pnpm" | "yarn" | "pip" | "pip3" | "uv" | "winget" | "choco" | "brew" | "homebrew" | "pod" | "gem" | "composer" | "nuget" | "cargo-install" | "apt" | "dpkg"
    ) || path.contains("/homebrew/")
        || path.contains("/cellar/")
        || path.contains("/.npm/")
        || path.contains("/.pnpm-store/")
    {
        return WorkloadCategory::PackageManagers;
    }

    // Dev tools / IDEs
    if matches!(
        name.as_str(),
        "code"
            | "code helper"
            | "code helper (renderer)"
            | "code helper (gpu)"
            | "devenv"
            | "rider64"
            | "idea64"
            | "rustrover64"
            | "cursor"
            | "windsurf"
            | "git"
            | "node"
            | "zed"
            | "xcode"
            | "sourcetree"
            | "iterm2"
            | "terminal"
            | "warp"
            | "wezterm-gui"
            | "alacritty"
            | "fork"
            | "tower"
            | "sublime_text"
            | "sublime merge"
            | "nova"
            | "bbedit"
            | "vim"
            | "nvim"
            | "emacs"
    ) || path.contains("visual studio code")
        || path.contains("/xcode.app/")
        || path.contains("/cursor.app/")
        || path.contains("/windsurf.app/")
        || path.contains("/zed.app/")
    {
        return WorkloadCategory::DevelopmentTools;
    }

    // Browsers
    if matches!(
        name.as_str(),
        "chrome"
            | "google chrome"
            | "google chrome helper"
            | "msedge"
            | "msedgewebview2"
            | "firefox"
            | "brave"
            | "brave browser"
            | "brave browser helper"
            | "opera"
            | "arc"
            | "arc helper"
            | "safari"
            | "safari networking"
            | "webkitnetworkprocess"
            | "com.apple.webkit.networking"
            | "orion"
            | "vivaldi"
            | "tor browser"
    ) || path.contains("google chrome")
        || path.contains("/safari.app/")
        || path.contains("/firefox.app/")
        || path.contains("/arc.app/")
        || path.contains("/brave browser.app/")
    {
        return WorkloadCategory::Browsers;
    }

    // Games / launchers
    if matches!(
        name.as_str(),
        "steam" | "steam_osx" | "epicgameslauncher" | "riotclientservices" | "leagueclient" | "battle.net" | "heroic"
    ) || path.contains("\\steamapps\\")
        || path.contains("/steam/")
        || path.contains("/steamapps/")
    {
        return WorkloadCategory::Games;
    }

    // Background apps / sync / comms
    if matches!(
        name.as_str(),
        "onedrive"
            | "dropbox"
            | "discord"
            | "discord helper"
            | "slack"
            | "slack helper"
            | "spotify"
            | "spotify helper"
            | "teams"
            | "microsoft teams"
            | "zoom"
            | "zoom.us"
            | "telegram"
            | "whatsapp"
            | "icloud"
            | "iclouddrive"
            | "fileproviderd"
            | "backupd"
            | "timemachine"
            | "photos"
            | "photolibraryd"
            | "notion"
            | "obsidian"
            | "mail"
            | "calendar"
            | "reminders"
    ) || path.contains("/dropbox")
        || path.contains("/onedrive")
        || path.contains("/discord.app/")
        || path.contains("/slack.app/")
    {
        return WorkloadCategory::BackgroundApps;
    }

    // Fallback: classify by executable basename from path when process name is generic
    if !path_base.is_empty() && path_base != name {
        let by_path = classify_by_name(&path_base, &path);
        if by_path != WorkloadCategory::Unknown { return by_path; }
    }

    WorkloadCategory::Unknown
}

fn classify_by_name(name: &str, path: &str) -> WorkloadCategory {
    // minimal secondary pass using basename only
    if matches!(name, "chrome"|"google chrome"|"msedge"|"firefox"|"brave"|"safari"|"arc"|"opera") { return WorkloadCategory::Browsers; }
    if matches!(name, "node"|"git"|"code"|"cursor"|"zed"|"xcode"|"python"|"python3") { return WorkloadCategory::DevelopmentTools; }
    if matches!(name, "cargo"|"rustc"|"clang"|"swiftc"|"go"|"java"|"javac") { return WorkloadCategory::BuildSystems; }
    if path.contains("/applications/") && (path.contains("chrome") || path.contains("safari") || path.contains("firefox") || path.contains("arc.app") || path.contains("brave")) { return WorkloadCategory::Browsers; }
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

    #[test]
    fn classifies_macos_names() {
        assert_eq!(classify_process("Google Chrome Helper", Some("/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper")), WorkloadCategory::Browsers);
        assert_eq!(classify_process("node", Some("/usr/local/bin/node")), WorkloadCategory::DevelopmentTools);
        assert_eq!(classify_process("mds_stores", None), WorkloadCategory::SystemActivity);
        assert_eq!(classify_process("cargo", Some("/Users/me/.cargo/bin/cargo")), WorkloadCategory::BuildSystems);
    }
}
