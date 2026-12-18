import SwiftUI

struct ContentView: View {
    @EnvironmentObject var model: GuardianViewModel

    var body: some View {
        ZStack {
            LiquidBackground()
            HStack(spacing: 0) {
                sidebar
                    .padding(.vertical, 14)
                    .padding(.leading, 14)
                main
                    .padding(14)
            }
        }
        .preferredColorScheme(.dark)
    }

    var sidebar: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(.white.opacity(0.08))
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .stroke(LinearGradient(colors: [.white.opacity(0.45), .white.opacity(0.05)], startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 1)
                    Image(systemName: "internaldrive.fill")
                        .font(.system(size: 20, weight: .semibold))
                        .foregroundStyle(.mint)
                }
                .frame(width: 44, height: 44)
                VStack(alignment: .leading, spacing: 2) {
                    Text("SSD Guardian").font(.system(size: 16, weight: .semibold))
                    Text("macOS preview").font(.caption).foregroundStyle(.secondary)
                }
            }
            .padding(.horizontal, 6)
            .padding(.top, 6)
            .padding(.bottom, 10)

            ForEach(Tab.allCases) { tab in
                Button { model.selectedTab = tab } label: {
                    HStack(spacing: 10) {
                        Image(systemName: tab.icon).frame(width: 18)
                        Text(tab.rawValue).font(.system(size: 13, weight: .medium))
                        Spacer()
                    }
                    .padding(.vertical, 10).padding(.horizontal, 12)
                    .foregroundStyle(model.selectedTab == tab ? Color.white : Color.white.opacity(0.78))
                    .background {
                        if model.selectedTab == tab {
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .fill(.white.opacity(0.14))
                                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(.white.opacity(0.18), lineWidth: 1))
                        }
                    }
                }
                .buttonStyle(.plain)
            }

            Spacer()
            GlassCard {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        Circle().fill(model.isMonitoring ? Color.green : Color.orange).frame(width: 8, height: 8)
                        Text(model.isMonitoring ? "Monitoring active" : "Monitoring stopped").font(.caption).foregroundStyle(.secondary)
                    }
                    Text(model.status.monitoringMode.isEmpty ? "Engine starting..." : model.status.monitoringMode)
                        .font(.caption2).foregroundStyle(.secondary).lineLimit(3)
                    Text("Uptime \(formatUptime(model.status.uptimeSeconds))")
                        .font(.caption2).foregroundStyle(.secondary)
                }
            }
        }
        .padding(16)
        .frame(width: 245)
        .glassPanel(cornerRadius: 28)
    }

    var main: some View {
        VStack(alignment: .leading, spacing: 14) {
            header
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    switch model.selectedTab {
                    case .overview: overview
                    case .monitor: monitor
                    case .applications: applications
                    case .health: health
                    case .optimize: optimize
                    case .insights: insights
                    case .settings: settings
                    }
                }
                .padding(.bottom, 8)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    var header: some View {
        HStack(alignment: .center) {
            VStack(alignment: .leading, spacing: 4) {
                Text(model.selectedTab.rawValue).font(.system(size: 30, weight: .bold, design: .rounded))
                Text("Real measurements only. No fabricated SMART values.")
                    .font(.subheadline).foregroundStyle(.secondary)
            }
            Spacer()
            HStack(spacing: 10) {
                GlassPill(text: model.isMonitoring ? "Live" : "Paused", color: model.isMonitoring ? .green : .orange)
                Button(action: { model.refresh() }) {
                    Label("Refresh", systemImage: "arrow.clockwise")
                        .padding(.horizontal, 4)
                }
                .buttonStyle(.borderedProminent)
                .tint(.mint)
            }
        }
        .padding(18)
        .glassPanel(cornerRadius: 24)
    }

    // MARK: Overview
    var overview: some View {
        VStack(alignment: .leading, spacing: 16) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 180), spacing: 14)], spacing: 14) {
                statCard("Overall Total Writes", formatBytes(model.totalSessionWrites), "arrow.down.doc.fill", tint: .mint)
                statCard("Overall Total Reads", formatBytes(model.totalSessionReads), "arrow.up.doc.fill", tint: .cyan)
                statCard("Current Write Rate", formatRate(model.currentWriteRate), "speedometer", tint: .orange)
                statCard("Peak Write Rate", formatRate(model.peakWriteRate), "chart.line.uptrend.xyaxis", tint: .pink)
                statCard("Events Processed", "\(model.status.totalEventsProcessed)", "number", tint: .blue)
                statCard("Dropped Events", "\(model.status.droppedEvents)", "exclamationmark.triangle", tint: .yellow)
            }

            GlassCard(title: "Live Write Activity", subtitle: "Recent sampled write rate (bytes/sec)") {
                chartView(points: model.timeseries.suffix(90).map { $0 })
            }

            HStack(alignment: .top, spacing: 16) {
                GlassCard(title: "Top Writing Processes", subtitle: "Sorted by total bytes written") {
                    processTable(rows: Array(model.filteredForOverview.prefix(8)), showCategory: true)
                }
                GlassCard(title: "SSD Health Snapshot", subtitle: "Discovered drives") {
                    if model.drives.isEmpty {
                        Text("No SSDs detected.").foregroundStyle(.secondary)
                    } else {
                        VStack(alignment: .leading, spacing: 10) {
                            ForEach(model.drives) { d in
                                VStack(alignment: .leading, spacing: 4) {
                                    HStack { Text(d.model).font(.system(size: 14, weight: .semibold)); Spacer(); Text(d.busType).font(.caption).foregroundStyle(.secondary) }
                                    Text("Capacity \(formatBytes(d.capacityBytes)) • SMART \(d.smartSupported ? "Supported" : "Unavailable")")
                                        .font(.caption).foregroundStyle(.secondary)
                                    if let hp = d.healthRemainingPct { Text("Health remaining: \(hp)%").font(.caption).foregroundStyle(.mint) }
                                    else if let u = d.unavailableReason { Text(u).font(.caption2).foregroundStyle(.secondary).lineLimit(2) }
                                }
                                if d.id != model.drives.last?.id { Divider().overlay(.white.opacity(0.08)) }
                            }
                        }
                    }
                }
                .frame(width: 340)
            }

            if let err = model.status.lastError, !err.isEmpty {
                GlassCard(title: "Status / Note") { Text(err).foregroundStyle(.orange).font(.callout) }
            }
        }
    }

    // MARK: Monitor
    var monitor: some View {
        VStack(alignment: .leading, spacing: 16) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 180), spacing: 14)], spacing: 14) {
                statCard("Total Session Writes", formatBytes(model.totalSessionWrites), "arrow.down.doc.fill", tint: .mint)
                statCard("Total Session Reads", formatBytes(model.totalSessionReads), "arrow.up.doc.fill", tint: .cyan)
                statCard("Live Write Rate", formatRate(model.currentWriteRate), "waveform.path.ecg", tint: .orange)
                statCard("Total (visible window)", formatBytes(model.visibleTotalWrites), "clock.arrow.circlepath", tint: .purple)
            }

            GlassCard(title: "Write Monitor", subtitle: "Search, filter and sort measured process I/O") {
                VStack(alignment: .leading, spacing: 12) {
                    HStack(spacing: 12) {
                        HStack {
                            Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                            TextField("Search process, PID, category, path...", text: $model.searchText)
                                .textFieldStyle(.plain)
                        }
                        .padding(10)
                        .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(.white.opacity(0.08), lineWidth: 1))

                        Picker("Sort", selection: $model.sortMode) {
                            ForEach(ProcessSortMode.allCases) { m in Text(m.rawValue).tag(m) }
                        }
                        .pickerStyle(.menu)
                        .frame(width: 180)

                        Picker("Category", selection: $model.selectedCategory) {
                            ForEach(model.categories, id: \.self) { c in Text(c).tag(c) }
                        }
                        .pickerStyle(.menu)
                        .frame(width: 200)
                    }

                    processTable(rows: model.filteredProcesses, showCategory: true, showPath: true)
                    HStack {
                        Text("Showing \(model.filteredProcesses.count) of \(model.processes.count) processes")
                        Spacer()
                        Text("Overall total writes: \(formatBytes(model.totalSessionWrites))")
                            .foregroundStyle(.mint)
                    }
                    .font(.caption).foregroundStyle(.secondary)
                    Text("Throttle is best-effort on macOS (background disk I/O policy). Exact bytes/sec caps are Windows-only.")
                        .font(.caption2).foregroundStyle(.secondary)
                }
            }
        }
    }

    // MARK: Applications
    var applications: some View {
        VStack(alignment: .leading, spacing: 16) {
            GlassCard(title: "Applications / Processes", subtitle: "Category filter and per-process details") {
                VStack(alignment: .leading, spacing: 12) {
                    HStack(spacing: 12) {
                        HStack {
                            Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                            TextField("Search...", text: $model.searchText).textFieldStyle(.plain)
                        }
                        .padding(10)
                        .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        Picker("Category", selection: $model.selectedCategory) {
                            ForEach(model.categories, id: \.self) { c in Text(c).tag(c) }
                        }.frame(width: 220)
                        Picker("Sort", selection: $model.sortMode) {
                            ForEach(ProcessSortMode.allCases) { m in Text(m.rawValue).tag(m) }
                        }.frame(width: 180)
                    }
                    processTable(rows: model.filteredProcesses, showCategory: true, showPath: true)
                }
            }

            GlassCard(title: "Category Breakdown (by total writes)", subtitle: "Measured process write totals grouped by category") {
                let maxV = max(model.categoryTotals.first?.1 ?? 1, 1)
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(model.categoryTotals, id: \.0) { cat, bytes in
                        HStack(spacing: 10) {
                            Text(cat).frame(width: 150, alignment: .leading).font(.callout)
                            GeometryReader { geo in
                                ZStack(alignment: .leading) {
                                    RoundedRectangle(cornerRadius: 6).fill(.white.opacity(0.06))
                                    RoundedRectangle(cornerRadius: 6)
                                        .fill(LinearGradient(colors: [.mint, .cyan.opacity(0.5)], startPoint: .leading, endPoint: .trailing))
                                        .frame(width: max(6, geo.size.width * CGFloat(Double(bytes) / Double(maxV))))
                                }
                            }
                            .frame(height: 10)
                            Text(formatBytes(bytes)).font(.caption).foregroundStyle(.secondary).frame(width: 90, alignment: .trailing)
                        }
                    }
                }
            }
        }
    }
    // MARK: Health
    var health: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Text("Drive telemetry is shown only when directly measured or reported by macOS/smartctl. Missing values are not fabricated.")
                    .font(.callout).foregroundStyle(.secondary)
                Spacer()
                Button("Refresh Drives") { model.refreshDrives() }.buttonStyle(.bordered)
            }
            .padding(14)
            .glassPanel(cornerRadius: 16)

            if model.drives.isEmpty {
                GlassCard(title: "No SSDs detected") {
                    Text("No solid-state drives were detected by diskutil.").foregroundStyle(.secondary)
                }
            } else {
                ForEach(model.drives) { d in
                    GlassCard(title: d.model, subtitle: d.driveId) {
                        VStack(alignment: .leading, spacing: 10) {
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 220), spacing: 10)], spacing: 10) {
                                infoTile("Bus", d.busType)
                                infoTile("Capacity", formatBytes(d.capacityBytes))
                                infoTile("Firmware", d.firmware)
                                infoTile("SMART", d.smartSupported ? "Supported" : "Unavailable")
                                infoTile("Health Remaining", d.healthRemainingPct.map { "\($0)%" } ?? "Unavailable")
                                infoTile("Available Spare", d.availableSparePct.map { "\($0)%" } ?? "Unavailable")
                                infoTile("Temperature", d.temperatureCelsius.map { "\($0) °C" } ?? "Unavailable")
                                infoTile("Host Bytes Written", d.hostBytesWritten.map { formatBytes($0) } ?? "Unavailable")
                                infoTile("Data Units Written", d.dataUnitsWritten.map { "\($0)" } ?? "Unavailable")
                                infoTile("Power-On Hours", d.powerOnHours.map { "\($0) h" } ?? "Unavailable")
                                infoTile("Provenance", d.provenance)
                                infoTile("Critical Warning", d.criticalWarnings.map { "\($0)" } ?? "Unavailable")
                            }
                            if let reason = d.unavailableReason, !reason.isEmpty {
                                Text(reason)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                    .padding(10)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(.white.opacity(0.05), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                            }
                            if !d.mountPoints.isEmpty {
                                Text("Mount points: \(d.mountPoints.joined(separator: ", "))").font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
        }
    }

    // MARK: Optimize
    var optimize: some View {
        VStack(alignment: .leading, spacing: 16) {
            if !model.lastMessage.isEmpty {
                GlassCard(title: "Last action") {
                    Text(model.lastMessage).font(.callout)
                }
            }
            GlassCard(title: "Safe Optimizations", subtitle: "macOS-safe cleanup actions only. Dry-run before apply. No system files touched.") {
                if model.recommendations.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("No recommendations available right now.").foregroundStyle(.secondary)
                        Text("This macOS preview supports safe, user-scope cleanup recommendations (cache/log/temp) when detected. Windows-only optimizations (registry, hibernation, WSearch, etc.) are not applied on macOS.")
                            .font(.caption).foregroundStyle(.secondary)
                    }
                } else {
                    VStack(alignment: .leading, spacing: 12) {
                        ForEach(model.recommendations) { rec in
                            VStack(alignment: .leading, spacing: 8) {
                                HStack {
                                    Text(rec.title).font(.system(size: 15, weight: .semibold))
                                    Spacer()
                                    if rec.isApplied { GlassPill(text: "Applied", color: .green) }
                                }
                                Text(rec.description).font(.callout).foregroundStyle(.secondary)
                                HStack(spacing: 8) {
                                    tag(rec.riskLevel)
                                    tag(rec.confidence)
                                    tag(rec.category)
                                    if rec.reversible { tag("Reversible") }
                                    if rec.requiresConfirmation { tag("Needs confirmation") }
                                }
                                if rec.estimatedDailyWriteReductionBytes > 0 {
                                    Text("Estimated daily write reduction: \(formatBytes(rec.estimatedDailyWriteReductionBytes))")
                                        .font(.caption).foregroundStyle(.mint)
                                }
                                if !rec.evidence.isEmpty {
                                    VStack(alignment: .leading, spacing: 2) {
                                        ForEach(rec.evidence.prefix(4), id: \.self) { e in
                                            Text("• \(e)").font(.caption2).foregroundStyle(.secondary)
                                        }
                                    }
                                }
                                HStack {
                                    Button("Dry run") { model.runOptimization(rec, dryRun: true) }.buttonStyle(.bordered)
                                    Button("Apply") { model.runOptimization(rec, dryRun: false) }.buttonStyle(.borderedProminent).tint(.mint)
                                }
                            }
                            .padding(12)
                            .background(.white.opacity(0.04), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(.white.opacity(0.07), lineWidth: 1))
                        }
                    }
                }
            }
        }
    }

    // MARK: Insights
    var insights: some View {
        VStack(alignment: .leading, spacing: 16) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 180), spacing: 14)], spacing: 14) {
                statCard("Overall Writes", formatBytes(model.totalSessionWrites), "arrow.down.doc.fill", tint: .mint)
                statCard("Overall Reads", formatBytes(model.totalSessionReads), "arrow.up.doc.fill", tint: .cyan)
                statCard("Samples", "\(model.timeseries.count)", "waveform", tint: .blue)
                statCard("Active Processes", "\(model.processes.count)", "list.bullet", tint: .purple)
            }

            GlassCard(title: "Detected Patterns / Insights", subtitle: "Rule-based patterns from measured activity") {
                if model.patterns.isEmpty {
                    Text("No patterns detected yet. Keep monitoring running to collect evidence.").foregroundStyle(.secondary)
                } else {
                    VStack(alignment: .leading, spacing: 10) {
                        ForEach(model.patterns) { p in
                            VStack(alignment: .leading, spacing: 4) {
                                HStack {
                                    Text(p.patternType ?? "Pattern").font(.system(size: 14, weight: .semibold))
                                    Spacer()
                                    if let sev = p.severity { tag(sev) }
                                    if let conf = p.confidence { tag(conf) }
                                }
                                if let desc = p.description { Text(desc).font(.callout).foregroundStyle(.secondary) }
                                if let proc = p.processName, !proc.isEmpty { Text("Process: \(proc)").font(.caption).foregroundStyle(.mint) }
                            }
                            .padding(10)
                            .background(.white.opacity(0.04), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                    }
                }
            }

            GlassCard(title: "Write Totals by Category", subtitle: "Measured per-process totals grouped by workload category") {
                let maxV = max(model.categoryTotals.first?.1 ?? 1, 1)
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(model.categoryTotals, id: \.0) { cat, bytes in
                        HStack(spacing: 10) {
                            Text(cat).frame(width: 150, alignment: .leading).font(.callout)
                            GeometryReader { geo in
                                ZStack(alignment: .leading) {
                                    RoundedRectangle(cornerRadius: 6).fill(.white.opacity(0.06))
                                    RoundedRectangle(cornerRadius: 6)
                                        .fill(LinearGradient(colors: [.orange, .pink.opacity(0.6)], startPoint: .leading, endPoint: .trailing))
                                        .frame(width: max(6, geo.size.width * CGFloat(Double(bytes) / Double(maxV))))
                                }
                            }.frame(height: 10)
                            Text(formatBytes(bytes)).font(.caption).foregroundStyle(.secondary).frame(width: 90, alignment: .trailing)
                        }
                    }
                }
            }
        }
    }

    // MARK: Settings
    var settings: some View {
        VStack(alignment: .leading, spacing: 16) {
            GlassCard(title: "Engine", subtitle: "Local monitoring engine status") {
                VStack(alignment: .leading, spacing: 8) {
                    infoRow("Engine version", model.status.engineVersion)
                    infoRow("ABI version", "\(model.status.abiVersion)")
                    infoRow("Monitoring mode", model.status.monitoringMode.isEmpty ? "Unknown" : model.status.monitoringMode)
                    infoRow("Monitoring active", model.isMonitoring ? "Yes" : "No")
                    infoRow("Events processed", "\(model.status.totalEventsProcessed)")
                    infoRow("Dropped events", "\(model.status.droppedEvents)")
                    infoRow("Uptime", formatUptime(model.status.uptimeSeconds))
                }
            }
            GlassCard(title: "macOS Controls", subtitle: "Features available in the macOS preview") {
                VStack(alignment: .leading, spacing: 12) {
                    Toggle(isOn: Binding(
                        get: { model.launchAtLogin },
                        set: { model.setLaunchAtLogin($0) }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Start SSD Guardian at login")
                            Text("Uses macOS Login Items (SMAppService).").font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)

                    if !model.launchAtLoginMessage.isEmpty {
                        Text(model.launchAtLoginMessage).font(.caption).foregroundStyle(.secondary)
                    }

                    Divider().overlay(.white.opacity(0.08))
                    Label("Menu bar mode is enabled (live write rate shown in menu bar).", systemImage: "menubar.rectangle")
                        .font(.callout).foregroundStyle(.secondary)
                    Label("Process I/O throttling is best-effort on macOS (disk I/O priority policy), not an exact bytes/sec cap like Windows Job Objects.", systemImage: "speedometer")
                        .font(.callout).foregroundStyle(.secondary)
                }
            }

            GlassCard(title: "Privacy & Safety") {
                VStack(alignment: .leading, spacing: 10) {
                    Label("All monitoring is local. No telemetry is uploaded.", systemImage: "lock.shield")
                    Label("No fabricated metrics. Unsupported SMART values are marked unavailable.", systemImage: "checkmark.seal")
                    Label("Optimizations require explicit confirmation and are scoped to user paths.", systemImage: "hand.raised")
                    Label("macOS SMART detail requires smartctl for full counters; status may still be shown when reported by macOS.", systemImage: "info.circle")
                }.font(.callout).foregroundStyle(.secondary)
            }
            GlassCard(title: "About this macOS preview") {
                Text("This is a native SwiftUI macOS preview built on the SSD Guardian Rust engine. It includes real per-process disk I/O monitoring, drive discovery, recommendations/insights, safe user-scope cleanup actions, menu-bar status, launch-at-login control, and best-effort process I/O throttling on macOS. Some Windows-only features (ETW/kernel session, registry policy optimizations, exact Job Object byte caps) remain Windows-specific.")
                    .font(.callout).foregroundStyle(.secondary)
            }
        }
    }

    // MARK: Components
    func processTable(rows: [ProcessInfo], showCategory: Bool, showPath: Bool = false) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Text("Process").frame(maxWidth: .infinity, alignment: .leading)
                if showCategory { Text("Category").frame(width: 130, alignment: .leading) }
                Text("PID").frame(width: 55, alignment: .trailing)
                Text("Total Writes").frame(width: 100, alignment: .trailing)
                Text("Write Rate").frame(width: 100, alignment: .trailing)
                Text("Reads").frame(width: 90, alignment: .trailing)
                Text("I/O Control").frame(width: 110, alignment: .trailing)
            }
            .font(.caption).foregroundStyle(.secondary).padding(.vertical, 8)
            Divider().overlay(.white.opacity(0.08))
            if rows.isEmpty {
                Text("No process data yet.").foregroundStyle(.secondary).padding(.vertical, 16)
            } else {
                ForEach(rows) { p in
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 10) {
                            Text(p.processName).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                            if showCategory { Text(p.category).lineLimit(1).font(.caption).foregroundStyle(.secondary).frame(width: 130, alignment: .leading) }
                            Text("\(p.pid)").frame(width: 55, alignment: .trailing).foregroundStyle(.secondary)
                            Text(formatBytes(p.totalWriteBytes)).frame(width: 100, alignment: .trailing)
                            Text(formatRate(p.writeRateBps)).frame(width: 100, alignment: .trailing).foregroundStyle(.mint)
                            Text(formatBytes(p.totalReadBytes)).frame(width: 90, alignment: .trailing).foregroundStyle(.secondary)
                            let throttled = model.throttledPids.contains(p.pid)
                            Button(throttled ? "Restore" : "Throttle") { model.toggleThrottle(for: p) }
                                .buttonStyle(.bordered)
                                .controlSize(.small)
                                .tint(throttled ? .gray : .orange)
                                .frame(width: 110, alignment: .trailing)
                        }
                        if showPath, let path = p.exePath, !path.isEmpty {
                            Text(path).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                        }
                    }
                    .font(.callout)
                    .padding(.vertical, 7)
                    Divider().overlay(.white.opacity(0.05))
                }
            }
        }
    }

    func chartView(points: [SeriesPoint]) -> some View {
        Group {
            if points.isEmpty {
                Text("No samples yet. Monitoring will populate this chart.").foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, minHeight: 160, alignment: .leading)
            } else {
                let maxV = max(points.map { $0.writeRateBps }.max() ?? 1, 1)
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .bottom, spacing: 4) {
                        ForEach(points) { p in
                            RoundedRectangle(cornerRadius: 4, style: .continuous)
                                .fill(LinearGradient(colors: [.mint.opacity(0.95), .cyan.opacity(0.35)], startPoint: .top, endPoint: .bottom))
                                .frame(height: max(4, CGFloat(p.writeRateBps / maxV) * 150))
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .frame(height: 160)
                    HStack {
                        Text("0 B/s").font(.caption2).foregroundStyle(.secondary)
                        Spacer()
                        Text("Peak \(formatRate(maxV))").font(.caption2).foregroundStyle(.secondary)
                    }
                }
            }
        }
    }

    func statCard(_ title: String, _ value: String, _ icon: String, tint: Color) -> some View {
        GlassCard {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Image(systemName: icon).foregroundStyle(tint)
                    Spacer()
                }
                Text(value).font(.system(size: 24, weight: .bold, design: .rounded))
                Text(title).font(.caption).foregroundStyle(.secondary)
            }
        }
    }

    func infoRow(_ k: String, _ v: String) -> some View {
        HStack { Text(k).foregroundStyle(.secondary); Spacer(); Text(v).multilineTextAlignment(.trailing) }.font(.callout)
    }

    func infoTile(_ k: String, _ v: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(k).font(.caption).foregroundStyle(.secondary)
            Text(v).font(.callout).lineLimit(2)
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.white.opacity(0.05), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }

    func tag(_ s: String) -> some View {
        Text(s)
            .font(.caption2)
            .padding(.horizontal, 8).padding(.vertical, 4)
            .background(.white.opacity(0.10), in: Capsule())
            .overlay(Capsule().stroke(.white.opacity(0.10), lineWidth: 1))
    }
}

extension GuardianViewModel {
    var filteredForOverview: [ProcessInfo] {
        let q = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return processes.filter { q.isEmpty || $0.processName.lowercased().contains(q) }
            .sorted { $0.totalWriteBytes > $1.totalWriteBytes }
    }
}

// MARK: - Liquid Glass

struct LiquidBackground: View {
    var body: some View {
        ZStack {
            LinearGradient(colors: [Color(red:0.05, green:0.08, blue:0.14), Color(red:0.08, green:0.11, blue:0.20), Color(red:0.06, green:0.10, blue:0.17)], startPoint: .topLeading, endPoint: .bottomTrailing)
                .ignoresSafeArea()
            Circle().fill(Color.mint.opacity(0.20)).frame(width: 420).blur(radius: 90).offset(x: -420, y: -260)
            Circle().fill(Color.cyan.opacity(0.16)).frame(width: 360).blur(radius: 90).offset(x: 420, y: -200)
            Circle().fill(Color.blue.opacity(0.18)).frame(width: 420).blur(radius: 110).offset(x: 380, y: 280)
            Circle().fill(Color.purple.opacity(0.10)).frame(width: 320).blur(radius: 100).offset(x: -300, y: 300)
            Rectangle().fill(.ultraThinMaterial).opacity(0.15).ignoresSafeArea()
        }
    }
}

struct GlassCard<Content: View>: View {
    var title: String? = nil
    var subtitle: String? = nil
    @ViewBuilder let content: Content

    init(title: String? = nil, subtitle: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.subtitle = subtitle
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let title {
                VStack(alignment: .leading, spacing: 3) {
                    Text(title).font(.system(size: 16, weight: .semibold))
                    if let subtitle { Text(subtitle).font(.caption).foregroundStyle(.secondary) }
                }
            }
            content
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .glassPanel(cornerRadius: 22)
    }
}

struct GlassPill: View {
    let text: String
    let color: Color
    var body: some View {
        HStack(spacing: 6) {
            Circle().fill(color).frame(width: 7, height: 7)
            Text(text).font(.caption).foregroundStyle(.secondary)
        }
        .padding(.horizontal, 10).padding(.vertical, 6)
        .background(.white.opacity(0.08), in: Capsule())
        .overlay(Capsule().stroke(.white.opacity(0.12), lineWidth: 1))
    }
}

extension View {
    func glassPanel(cornerRadius: CGFloat) -> some View {
        self
            .background {
                ZStack {
                    RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                        .fill(.ultraThinMaterial)
                    RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                        .fill(LinearGradient(colors: [.white.opacity(0.18), .white.opacity(0.04), .clear], startPoint: .topLeading, endPoint: .bottomTrailing))
                    RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                        .stroke(LinearGradient(colors: [.white.opacity(0.40), .white.opacity(0.08), .white.opacity(0.18)], startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 1)
                }
            }
            .shadow(color: .black.opacity(0.18), radius: 18, x: 0, y: 10)
    }
}

func formatBytes(_ bytes: UInt64) -> String {
    let b = Double(bytes)
    if b >= 1_099_511_627_776 { return String(format: "%.2f TB", b/1_099_511_627_776) }
    if b >= 1_073_741_824 { return String(format: "%.2f GB", b/1_073_741_824) }
    if b >= 1_048_576 { return String(format: "%.1f MB", b/1_048_576) }
    if b >= 1024 { return String(format: "%.1f KB", b/1024) }
    return "\(bytes) B"
}
func formatRate(_ bps: Double) -> String { formatBytes(UInt64(max(0,bps))) + "/s" }
func formatUptime(_ s: UInt64) -> String {
    let d = s / 86400
    let h = (s % 86400) / 3600
    let m = (s % 3600) / 60
    if d > 0 { return "\(d)d \(h)h" }
    if h > 0 { return "\(h)h \(m)m" }
    return "\(m)m"
}
