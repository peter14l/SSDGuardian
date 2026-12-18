import SwiftUI
import CGuardian
import Foundation
import ServiceManagement
import AppKit

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return false // keep running in menu bar when window is closed
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // If user chose "start hidden", hide the main window shortly after launch.
        let startHidden = UserDefaults.standard.bool(forKey: "startHiddenInMenuBar")
        if startHidden {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                for w in NSApp.windows where w.title.contains("SSD Guardian") {
                    w.orderOut(nil)
                }
            }
        }
    }
}

@main
struct SSDGuardianMacApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var appDelegate
    @StateObject private var model = GuardianViewModel()
    var body: some Scene {
        WindowGroup("SSD Guardian", id: "main") {
            ContentView()
                .environmentObject(model)
                .frame(minWidth: 1080, minHeight: 720)
        }
        .windowStyle(.hiddenTitleBar)
        .commands {
            CommandGroup(replacing: .newItem) {}
        }

        MenuBarExtra {
            MenuBarView()
                .environmentObject(model)
        } label: {
            HStack(spacing: 4) {
                Image(systemName: "internaldrive.fill")
                if let h = model.primaryHealthPercent {
                    Text("(h)% (menuBarRate(model.currentWriteRate))")
                } else if model.primaryDrive?.smartSupported == true {
                    Text("OK (menuBarRate(model.currentWriteRate))")
                } else {
                    Text(menuBarRate(model.currentWriteRate))
                }
            }
        }
        .menuBarExtraStyle(.window)
    }
}

private func menuBarRate(_ bps: Double) -> String {
    if bps <= 0 { return "0" }
    let kb = bps / 1024
    if kb < 1024 { return String(format: "%.0fK", kb) }
    return String(format: "%.1fM", kb/1024)
}

private func menuBarLabel(rate: Double, health: UInt8?) -> String {
    let r = menuBarRate(rate)
    if let h = health { return "\(h)% \(r)" }
    return "SSD \(r)"
}

struct MenuBarView: View {
    @EnvironmentObject var model: GuardianViewModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Label("SSD Guardian", systemImage: "internaldrive.fill").font(.headline)
                Spacer()
                Circle().fill(model.isMonitoring ? Color.green : Color.orange).frame(width: 8, height: 8)
            }
            Divider()
            statRow("SSD health", model.primaryHealthText)
            if let d = model.primaryDrive {
                statRow("Drive", d.model)
            }
            statRow("Write rate", formatRate(model.currentWriteRate))
            statRow("Total writes", formatBytes(model.totalSessionWrites))
            statRow("Total reads", formatBytes(model.totalSessionReads))
            statRow("Processes", "\(model.processes.count)")
            Divider()
            if let top = model.processes.sorted(by: { $0.totalWriteBytes > $1.totalWriteBytes }).first {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Top writer").font(.caption).foregroundStyle(.secondary)
                    Text("\(top.processName) — \(formatBytes(top.totalWriteBytes))").font(.callout)
                }
            }
            Divider()
            HStack {
                Button("Open Dashboard") {
                    NSApp.activate(ignoringOtherApps: true)
                    if let w = NSApp.windows.first(where: { $0.canBecomeMain || $0.title.contains("SSD Guardian") }) {
                        w.makeKeyAndOrderFront(nil)
                        w.orderFrontRegardless()
                    } else {
                        // Fallback: reopen by activating app; window group may need manual reopen from Dock if fully dismissed
                        NSApp.unhide(nil)
                    }
                }
                .buttonStyle(.borderedProminent).tint(.mint)
                Spacer()
                Button("Refresh") { model.refresh() }.buttonStyle(.bordered)
            }
            HStack {
                Text("Closing the window keeps SSD Guardian in the menu bar.")
                    .font(.caption2).foregroundStyle(.secondary)
                Spacer()
                Button("Quit") { NSApplication.shared.terminate(nil) }
                    .buttonStyle(.plain)
                    .foregroundStyle(.secondary)
                    .font(.caption)
            }
        }
        .padding(14)
        .frame(width: 340)
    }

    func statRow(_ k: String, _ v: String) -> some View {
        HStack { Text(k).foregroundStyle(.secondary); Spacer(); Text(v).fontWeight(.medium) }.font(.callout)
    }
}

final class GuardianViewModel: ObservableObject {
    @Published var status: EngineStatus = .placeholder
    @Published var drives: [DriveInfo] = []
    @Published var processes: [ProcessInfo] = []
    @Published var timeseries: [SeriesPoint] = []
    @Published var recommendations: [Recommendation] = []
    @Published var patterns: [PatternInfo] = []
    @Published var selectedTab: Tab = .overview
    @Published var lastMessage: String = ""
    @Published var isMonitoring: Bool = false

    // UI state
    @Published var searchText: String = ""
    @Published var selectedCategory: String = "All"
    @Published var sortMode: ProcessSortMode = .totalWrites
    @Published var throttledPids: Set<UInt32> = []
    @Published var launchAtLogin: Bool = false
    @Published var launchAtLoginMessage: String = ""
    @Published var startHiddenInMenuBar: Bool = UserDefaults.standard.bool(forKey: "startHiddenInMenuBar")

    let categories = ["All", "DevelopmentTools", "BuildSystems", "Browsers", "PackageManagers", "AiApplications", "SystemActivity", "BackgroundApps", "Games", "Unknown"]

    private var handle: OpaquePointer?
    private var timer: Timer?

    init() {
        syncLaunchAtLoginStatus()
        start()
    }

    func start() {
        guard handle == nil else { return }
        handle = guardian_engine_create(nil)
        guard let h = handle else { lastMessage = "Failed to create engine."; return }
        _ = guardian_engine_start(h)
        isMonitoring = true
        refresh()
        timer = Timer.scheduledTimer(withTimeInterval: 2.0, repeats: true) { [weak self] _ in self?.refresh() }
    }

    func stop() {
        timer?.invalidate(); timer = nil
        if let h = handle { guardian_engine_stop(h); guardian_engine_destroy(h); handle = nil }
        isMonitoring = false
    }

    func refresh() {
        guard let h = handle else { return }
        status = decode(guardian_get_status_json(h)) ?? .placeholder
        drives = decode(guardian_get_drives_json(h)) ?? []
        processes = decode(guardian_get_processes_json(h, 300)) ?? []
        timeseries = decode(guardian_get_timeseries_json(h)) ?? []
        recommendations = decode(guardian_get_recommendations_json(h)) ?? []
        patterns = decode(guardian_get_patterns_json(h)) ?? []
        let pids: [UInt32] = decode(guardian_get_throttled_pids_json(h)) ?? []
        throttledPids = Set(pids)
        isMonitoring = status.isMonitoring
    }

    func refreshDrives() {
        guard let h = handle else { return }
        _ = guardian_refresh_drives(h)
        refresh()
    }

    func runOptimization(_ rec: Recommendation, dryRun: Bool) {
        guard let h = handle else { return }
        let res: OptimizationResult? = rec.id.withCString { cstr in
            decode(guardian_execute_optimization(h, cstr, dryRun, !dryRun))
        }
        if let res { lastMessage = res.message } else { lastMessage = "Optimization failed." }
        refresh()
    }

    func toggleThrottle(for process: ProcessInfo) {
        guard let h = handle else { return }
        let pid = process.pid
        let wasThrottled = throttledPids.contains(pid)
        let res: ThrottleResult? = {
            if wasThrottled { return decode(guardian_unthrottle_process(h, pid)) }
            return decode(guardian_throttle_process(h, pid, 5 * 1024 * 1024, true))
        }()
        if let res { lastMessage = res.message } else { lastMessage = wasThrottled ? "Failed to unthrottle process." : "Failed to throttle process." }
        refresh()
    }

    func syncLaunchAtLoginStatus() {
        if #available(macOS 13.0, *) {
            launchAtLogin = SMAppService.mainApp.status == .enabled
        }
    }

    func setLaunchAtLogin(_ enabled: Bool) {
        if #available(macOS 13.0, *) {
            do {
                if enabled { try SMAppService.mainApp.register(); launchAtLoginMessage = "SSD Guardian will start at login." }
                else { try SMAppService.mainApp.unregister(); launchAtLoginMessage = "Removed SSD Guardian from login items." }
                launchAtLogin = SMAppService.mainApp.status == .enabled
            } catch {
                launchAtLoginMessage = "Could not update login item: \(error.localizedDescription)"
                launchAtLogin = SMAppService.mainApp.status == .enabled
            }
        } else {
            launchAtLoginMessage = "Launch at login requires macOS 13+."
        }
    }

    deinit { stop() }

    private func decode<T: Decodable>(_ ptr: UnsafeMutablePointer<CChar>?) -> T? {
        guard let ptr else { return nil }
        defer { guardian_string_free(ptr) }
        let str = String(cString: ptr)
        return try? JSONDecoder().decode(T.self, from: Data(str.utf8))
    }

    // MARK: Derived
    var totalSessionWrites: UInt64 { processes.reduce(0) { $0 + $1.totalWriteBytes } }
    var totalSessionReads: UInt64 { processes.reduce(0) { $0 + $1.totalReadBytes } }
    var currentWriteRate: Double { timeseries.last?.writeRateBps ?? 0 }
    var peakWriteRate: Double { timeseries.map(\.writeRateBps).max() ?? 0 }
    var visibleTotalWrites: UInt64 { timeseries.reduce(0) { $0 + $1.writeBytes } }

    var filteredProcesses: [ProcessInfo] {
        let q = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        var list = processes.filter { p in
            let matchesQuery = q.isEmpty || p.processName.lowercased().contains(q) || p.category.lowercased().contains(q) || String(p.pid).contains(q) || (p.exePath?.lowercased().contains(q) ?? false)
            let matchesCat = selectedCategory == "All" || p.category == selectedCategory
            return matchesQuery && matchesCat
        }
        switch sortMode {
        case .totalWrites: list.sort { $0.totalWriteBytes > $1.totalWriteBytes }
        case .writeRate: list.sort { $0.writeRateBps > $1.writeRateBps }
        case .totalReads: list.sort { $0.totalReadBytes > $1.totalReadBytes }
        case .name: list.sort { $0.processName.localizedCaseInsensitiveCompare($1.processName) == .orderedAscending }
        case .pid: list.sort { $0.pid < $1.pid }
        case .category: list.sort { ($0.category, $0.processName) < ($1.category, $1.processName) }
        }
        return list
    }

    var categoryTotals: [(String, UInt64)] {
        var map: [String: UInt64] = [:]
        for p in processes { map[p.category, default: 0] += p.totalWriteBytes }
        return map.sorted { $0.value > $1.value }
    }

    var primaryDrive: DriveInfo? {
        // prefer internal SSD with real SMART/health info
        let internalDrives = drives.filter { $0.busType.lowercased() != "usb" }
        let pool = internalDrives.isEmpty ? drives : internalDrives
        return pool.first(where: { $0.healthRemainingPct != nil || $0.percentageUsed != nil })
            ?? pool.first(where: { $0.smartSupported })
            ?? pool.first
            ?? drives.first
    }

    var primaryHealthPercent: UInt8? {
        guard let d = primaryDrive else { return nil }
        if let h = d.healthRemainingPct { return h }
        if let used = d.percentageUsed { return UInt8(max(0, 100 - Int(used))) }
        return nil
    }

    var primaryHealthText: String {
        guard let d = primaryDrive else { return "No drive detected" }
        if let p = primaryHealthPercent { return "\(p)%" }
        if d.smartSupported { return "Verified (no % counter reported)" }
        return "Unavailable"
    }

    var menuBarHealthText: String {
        if let p = primaryHealthPercent { return "\(p)%" }
        if primaryDrive?.smartSupported == true { return "OK" }
        return "--"
    }

    func setStartHiddenInMenuBar(_ v: Bool) {
        startHiddenInMenuBar = v
        UserDefaults.standard.set(v, forKey: "startHiddenInMenuBar")
    }
}

enum ProcessSortMode: String, CaseIterable, Identifiable {
    case totalWrites = "Total Writes"
    case writeRate = "Write Rate"
    case totalReads = "Total Reads"
    case name = "Name"
    case pid = "PID"
    case category = "Category"
    var id: String { rawValue }
}

enum Tab: String, CaseIterable, Identifiable {
    case overview = "Overview"
    case monitor = "Write Monitor"
    case applications = "Applications"
    case health = "SSD Health"
    case optimize = "Optimize"
    case insights = "Insights"
    case settings = "Settings"
    var id: String { rawValue }
    var icon: String {
        switch self {
        case .overview: return "gauge.with.dots.needle.33percent"
        case .monitor: return "waveform.path.ecg"
        case .applications: return "square.grid.2x2"
        case .health: return "internaldrive"
        case .optimize: return "sparkles"
        case .insights: return "chart.xyaxis.line"
        case .settings: return "gearshape"
        }
    }
}

struct EngineStatus: Codable {
    var abiVersion: UInt32 = 0
    var engineVersion: String = ""
    var isMonitoring: Bool = false
    var etwActive: Bool = false
    var monitoringMode: String = ""
    var droppedEvents: UInt64 = 0
    var totalEventsProcessed: UInt64 = 0
    var uptimeSeconds: UInt64 = 0
    var lastError: String? = nil
    static let placeholder = EngineStatus()
    enum CodingKeys: String, CodingKey {
        case abiVersion = "abi_version"; case engineVersion = "engine_version"; case isMonitoring = "is_monitoring"; case etwActive = "etw_active"
        case monitoringMode = "monitoring_mode"; case droppedEvents = "dropped_events"; case totalEventsProcessed = "total_events_processed"
        case uptimeSeconds = "uptime_seconds"; case lastError = "last_error"
    }
}

struct DriveInfo: Codable, Identifiable {
    var driveId: String; var physicalIndex: UInt32; var model: String; var manufacturer: String; var firmware: String
    var capacityBytes: UInt64; var busType: String; var mountPoints: [String]; var smartSupported: Bool
    var unavailableReason: String?; var percentageUsed: UInt8?; var healthRemainingPct: UInt8?; var availableSparePct: UInt8?
    var temperatureCelsius: Int32?; var criticalWarnings: UInt8?; var dataUnitsWritten: UInt64?; var hostBytesWritten: UInt64?
    var powerOnHours: UInt64?; var provenance: String
    var id: String { driveId }
    enum CodingKeys: String, CodingKey {
        case driveId = "drive_id"; case physicalIndex = "physical_index"; case model; case manufacturer; case firmware
        case capacityBytes = "capacity_bytes"; case busType = "bus_type"; case mountPoints = "mount_points"
        case smartSupported = "smart_supported"; case unavailableReason = "unavailable_reason"
        case percentageUsed = "percentage_used"; case healthRemainingPct = "health_remaining_pct"
        case availableSparePct = "available_spare_pct"; case temperatureCelsius = "temperature_celsius"
        case criticalWarnings = "critical_warnings"; case dataUnitsWritten = "data_units_written"
        case hostBytesWritten = "host_bytes_written"; case powerOnHours = "power_on_hours"; case provenance
    }
}

struct ProcessInfo: Codable, Identifiable {
    var pid: UInt32; var processName: String; var exePath: String?; var category: String
    var totalWriteBytes: UInt64; var totalReadBytes: UInt64; var writeRateBps: Double; var sampleCount: UInt64; var provenance: String
    var id: String { "\(pid)-\(processName)" }
    enum CodingKeys: String, CodingKey {
        case pid; case processName = "process_name"; case exePath = "exe_path"; case category
        case totalWriteBytes = "total_write_bytes"; case totalReadBytes = "total_read_bytes"
        case writeRateBps = "write_rate_bps"; case sampleCount = "sample_count"; case provenance
    }
}

struct SeriesPoint: Codable, Identifiable {
    var bucketStartMs: Int64; var writeBytes: UInt64; var readBytes: UInt64; var writeRateBps: Double
    var id: Int64 { bucketStartMs }
    enum CodingKeys: String, CodingKey { case bucketStartMs = "bucket_start_ms"; case writeBytes = "write_bytes"; case readBytes = "read_bytes"; case writeRateBps = "write_rate_bps" }
}

struct Recommendation: Codable, Identifiable {
    var id: String; var title: String; var description: String; var category: String; var confidence: String; var riskLevel: String
    var estimatedDailyWriteReductionBytes: UInt64; var requiresConfirmation: Bool; var requiresAdmin: Bool; var reversible: Bool; var isApplied: Bool; var evidence: [String]
    enum CodingKeys: String, CodingKey {
        case id; case title; case description; case category; case confidence
        case riskLevel = "risk_level"; case estimatedDailyWriteReductionBytes = "estimated_daily_write_reduction_bytes"
        case requiresConfirmation = "requires_confirmation"; case requiresAdmin = "requires_admin"; case reversible; case isApplied = "is_applied"; case evidence
    }
}

struct PatternInfo: Codable, Identifiable {
    var id: String { (patternId ?? patternType ?? UUID().uuidString) + (processName ?? "") }
    var patternId: String?; var patternType: String?; var processName: String?; var description: String?; var severity: String?; var confidence: String?; var evidence: [String]?
    enum CodingKeys: String, CodingKey { case patternId = "pattern_id"; case patternType = "pattern_type"; case processName = "process_name"; case description; case severity; case confidence; case evidence }
}

struct OptimizationResult: Codable {
    var recommendationId: String; var dryRun: Bool; var success: Bool; var message: String; var bytesReclaimedOrSaved: UInt64
    enum CodingKeys: String, CodingKey { case recommendationId = "recommendation_id"; case dryRun = "dry_run"; case success; case message; case bytesReclaimedOrSaved = "bytes_reclaimed_or_saved" }
}

struct ThrottleResult: Codable {
    var pid: UInt32; var processName: String?; var throttled: Bool; var mode: String?; var maxBytesPerSec: UInt64?; var message: String
    enum CodingKeys: String, CodingKey { case pid; case processName = "process_name"; case throttled; case mode; case maxBytesPerSec = "max_bytes_per_sec"; case message }
}
