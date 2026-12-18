import SwiftUI

struct ContentView: View {
    @EnvironmentObject var model: GuardianViewModel

    var body: some View {
        ZStack {
            LinearGradient(colors: [Color(red:0.07,green:0.10,blue:0.16), Color(red:0.10,green:0.14,blue:0.22)], startPoint: .topLeading, endPoint: .bottomTrailing)
                .ignoresSafeArea()
            HStack(spacing: 0) {
                sidebar
                Divider().overlay(Color.white.opacity(0.08))
                main
            }
        }
        .preferredColorScheme(.dark)
    }

    var sidebar: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                Image(systemName: "internaldrive.fill")
                    .font(.system(size: 22, weight: .semibold))
                    .foregroundStyle(.mint)
                    .padding(10)
                    .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                VStack(alignment: .leading, spacing: 2) {
                    Text("SSD Guardian").font(.headline)
                    Text("macOS").font(.caption).foregroundStyle(.secondary)
                }
            }
            .padding(.bottom, 8)

            ForEach(Tab.allCases) { tab in
                Button {
                    model.selectedTab = tab
                } label: {
                    HStack(spacing: 10) {
                        Image(systemName: tab.icon).frame(width: 18)
                        Text(tab.rawValue)
                        Spacer()
                    }
                    .padding(.vertical, 10).padding(.horizontal, 12)
                    .background(model.selectedTab == tab ? Color.white.opacity(0.12) : Color.clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                }
                .buttonStyle(.plain)
            }
            Spacer()
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 6) {
                    Circle().fill(model.isMonitoring ? Color.green : Color.orange).frame(width: 8, height: 8)
                    Text(model.isMonitoring ? "Monitoring" : "Stopped").font(.caption).foregroundStyle(.secondary)
                }
                Text(model.status.monitoringMode).font(.caption2).foregroundStyle(.secondary).lineLimit(2)
                Text("Overall writes: \(formatBytes(model.totalSessionWrites))")
                    .font(.caption2).foregroundStyle(.mint).lineLimit(1)
            }
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .padding(18)
        .frame(width: 230)
        .background(Color.black.opacity(0.18))
    }

    @ViewBuilder
    var main: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                header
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
            .padding(24)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    var header: some View {
        HStack {
            VStack(alignment: .leading, spacing: 4) {
                Text(model.selectedTab.rawValue).font(.system(size: 28, weight: .bold))
                Text("Real measurements only. No fabricated SMART values.")
                    .font(.subheadline).foregroundStyle(.secondary)
            }
            Spacer()
            Button(action: { model.refresh() }) {
                Label("Refresh", systemImage: "arrow.clockwise")
            }
            .buttonStyle(.borderedProminent)
            .tint(.mint)
        }
    }

    var overview: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 16) {
                statCard("Overall Writes", formatBytes(model.totalSessionWrites), "arrow.down.doc.fill")
                statCard("Overall Reads", formatBytes(model.totalSessionReads), "arrow.up.doc.fill")
                statCard("Write Rate", formatRate(model.currentWriteRate), "speedometer")
                statCard("Peak Rate", formatRate(model.peakWriteRate), "chart.line.uptrend.xyaxis")
            }
            HStack(spacing: 16) {
                healthCard
                statCard("Events", "\(model.status.totalEventsProcessed)", "chart.bar")
                statCard("Dropped", "\(model.status.droppedEvents)", "exclamationmark.triangle")
                statCard("Uptime", formatUptime(model.status.uptimeSeconds), "clock")
            }
            glassPanel("Recent Write Rate") {
                if model.timeseries.isEmpty {
                    Text("No samples yet. Monitoring will populate this chart.").foregroundStyle(.secondary)
                } else {
                    let maxV = max(model.timeseries.map { $0.writeRateBps }.max() ?? 1, 1)
                    HStack(alignment: .bottom, spacing: 4) {
                        ForEach(model.timeseries.suffix(60)) { p in
                            RoundedRectangle(cornerRadius: 3, style: .continuous)
                                .fill(LinearGradient(colors: [.mint, .cyan.opacity(0.5)], startPoint: .top, endPoint: .bottom))
                                .frame(height: max(4, CGFloat(p.writeRateBps / maxV) * 140))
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
            glassPanel("Top Writing Processes") { processTable(limit: 8, showControls: false) }
            if let err = model.status.lastError, !err.isEmpty {
                glassPanel("Status Note") { Text(err).foregroundStyle(.orange).font(.callout) }
            }
        }
    }

    var monitor: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 16) {
                statCard("Total Writes", formatBytes(model.totalSessionWrites), "arrow.down.doc.fill")
                statCard("Total Reads", formatBytes(model.totalSessionReads), "arrow.up.doc.fill")
                statCard("Live Rate", formatRate(model.currentWriteRate), "waveform.path.ecg")
                statCard("Window Total", formatBytes(model.visibleTotalWrites), "clock.arrow.circlepath")
            }
            glassPanel("Write Monitor") {
                VStack(alignment: .leading, spacing: 12) {
                    monitorControls
                    processTable(limit: nil, showControls: true)
                    HStack {
                        Text("Showing \(model.filteredProcesses.count) of \(model.processes.count) processes")
                        Spacer()
                        Text("Overall total writes: \(formatBytes(model.totalSessionWrites))").foregroundStyle(.mint)
                    }.font(.caption).foregroundStyle(.secondary)
                    Text("Throttle is best-effort on macOS (disk I/O policy). Exact bytes/sec caps are Windows-only.")
                        .font(.caption2).foregroundStyle(.secondary)
                }
            }
        }
    }

    var applications: some View {
        VStack(alignment: .leading, spacing: 18) {
            glassPanel("Applications / Processes") {
                VStack(alignment: .leading, spacing: 12) {
                    monitorControls
                    processTable(limit: nil, showControls: true)
                }
            }
            glassPanel("Category Breakdown (by total writes)") {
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

    var monitorControls: some View {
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
            .frame(width: 170)

            Picker("Category", selection: $model.selectedCategory) {
                ForEach(model.categories, id: \.self) { c in Text(c).tag(c) }
            }
            .pickerStyle(.menu)
            .frame(width: 190)
        }
    }

    var health: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack {
                Text("Drive telemetry is shown only when directly measured/reported. Missing values are not fabricated.")
                    .font(.callout).foregroundStyle(.secondary)
                Spacer()
                Button("Refresh Drives") { model.refreshDrives() }.buttonStyle(.bordered)
            }
            if model.drives.isEmpty {
                glassPanel("Drives") { Text("No SSDs detected or discovery unavailable.").foregroundStyle(.secondary) }
            } else {
                ForEach(model.drives) { d in
                    glassPanel(d.model) {
                        VStack(alignment: .leading, spacing: 10) {
                            infoRow("Device", d.driveId)
                            infoRow("Bus", d.busType)
                            infoRow("Capacity", formatBytes(d.capacityBytes))
                            infoRow("Firmware", d.firmware)
                            infoRow("SMART supported", d.smartSupported ? "Yes" : "No")
                            infoRow("Health remaining", d.healthRemainingPct.map { "\($0)%" } ?? "Unavailable")
                            infoRow("Available spare", d.availableSparePct.map { "\($0)%" } ?? "Unavailable")
                            infoRow("Temperature", d.temperatureCelsius.map { "\($0) °C" } ?? "Unavailable")
                            infoRow("Host bytes written", d.hostBytesWritten.map { formatBytes($0) } ?? "Unavailable")
                            infoRow("Data units written", d.dataUnitsWritten.map { "\($0)" } ?? "Unavailable")
                            infoRow("Power-on hours", d.powerOnHours.map { "\($0) h" } ?? "Unavailable")
                            infoRow("Provenance", d.provenance)
                            if let reason = d.unavailableReason, !reason.isEmpty {
                                Text(reason).font(.callout).foregroundStyle(.secondary).padding(.top, 4)
                            }
                        }
                    }
                }
            }
        }
    }

    var optimize: some View {
        VStack(alignment: .leading, spacing: 18) {
            if !model.lastMessage.isEmpty {
                glassPanel("Last action") { Text(model.lastMessage).font(.callout) }
            }
            if model.recommendations.isEmpty {
                glassPanel("Recommendations") {
                    Text("No recommendations yet. macOS-safe cleanup suggestions appear when supported.").foregroundStyle(.secondary)
                    Text("Note: this macOS build only supports safe user-scope cleanup actions (dry-run + confirmation). No system modifications.")
                        .font(.caption).foregroundStyle(.secondary).padding(.top, 6)
                }
            } else {
                ForEach(model.recommendations) { rec in
                    glassPanel(rec.title) {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(rec.description).foregroundStyle(.secondary)
                            HStack(spacing: 10) {
                                tag(rec.riskLevel); tag(rec.confidence); tag(rec.category); if rec.reversible { tag("Reversible") }
                            }
                            if rec.estimatedDailyWriteReductionBytes > 0 {
                                Text("Estimated daily write reduction: \(formatBytes(rec.estimatedDailyWriteReductionBytes))")
                                    .font(.caption).foregroundStyle(.mint)
                            }
                            HStack {
                                Button("Dry run") { model.runOptimization(rec, dryRun: true) }.buttonStyle(.bordered)
                                Button("Apply") { model.runOptimization(rec, dryRun: false) }.buttonStyle(.borderedProminent).tint(.mint)
                            }.padding(.top, 4)
                        }
                    }
                }
            }
        }
    }

    var insights: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 16) {
                statCard("Overall Writes", formatBytes(model.totalSessionWrites), "arrow.down.doc.fill")
                statCard("Overall Reads", formatBytes(model.totalSessionReads), "arrow.up.doc.fill")
                statCard("Processes", "\(model.processes.count)", "list.bullet")
                statCard("Samples", "\(model.timeseries.count)", "waveform")
            }
            glassPanel("Detected Patterns") {
                if model.patterns.isEmpty {
                    Text("No patterns detected yet. Keep monitoring running to collect evidence.").foregroundStyle(.secondary)
                } else {
                    VStack(alignment: .leading, spacing: 10) {
                        ForEach(model.patterns) { p in
                            VStack(alignment: .leading, spacing: 4) {
                                HStack {
                                    Text(p.patternType ?? "Pattern").font(.headline)
                                    Spacer()
                                    if let sev = p.severity { tag(sev) }
                                    if let conf = p.confidence { tag(conf) }
                                }
                                if let desc = p.description { Text(desc).foregroundStyle(.secondary).font(.callout) }
                                if let proc = p.processName, !proc.isEmpty { Text("Process: \(proc)").font(.caption).foregroundStyle(.mint) }
                            }
                            .padding(.vertical, 4)
                            Divider().overlay(Color.white.opacity(0.05))
                        }
                    }
                }
            }
        }
    }

    var settings: some View {
        VStack(alignment: .leading, spacing: 18) {
            glassPanel("Engine") {
                VStack(alignment: .leading, spacing: 8) {
                    infoRow("Engine version", model.status.engineVersion)
                    infoRow("ABI", "\(model.status.abiVersion)")
                    infoRow("Mode", model.status.monitoringMode)
                    infoRow("Monitoring active", model.isMonitoring ? "Yes" : "No")
                    infoRow("Events processed", "\(model.status.totalEventsProcessed)")
                    infoRow("Dropped events", "\(model.status.droppedEvents)")
                    infoRow("Uptime", formatUptime(model.status.uptimeSeconds))
                }
            }
            glassPanel("macOS Controls") {
                VStack(alignment: .leading, spacing: 12) {
                    Toggle(isOn: Binding(get: { model.launchAtLogin }, set: { model.setLaunchAtLogin($0) })) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Start SSD Guardian at login")
                            Text("Uses macOS Login Items (SMAppService).").font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)
                    if !model.launchAtLoginMessage.isEmpty {
                        Text(model.launchAtLoginMessage).font(.caption).foregroundStyle(.secondary)
                    }

                    Toggle(isOn: Binding(get: { model.startHiddenInMenuBar }, set: { model.setStartHiddenInMenuBar($0) })) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Open in background at startup (menu bar only)")
                            Text("When enabled, the dashboard window hides after launch; monitoring keeps running in the menu bar.").font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)

                    Divider().overlay(.white.opacity(0.08))
                    Label("Menu bar shows SSD health % and live write rate. Closing the window keeps the app running in the menu bar (Quit from menu bar to exit).", systemImage: "menubar.rectangle")
                        .font(.callout).foregroundStyle(.secondary)
                    Label("Process I/O throttling is best-effort on macOS (disk I/O policy), not an exact bytes/sec cap like Windows Job Objects.", systemImage: "speedometer")
                        .font(.callout).foregroundStyle(.secondary)
                }
            }
            glassPanel("Privacy & Safety") {
                VStack(alignment: .leading, spacing: 6) {
                    Label("No telemetry uploaded", systemImage: "lock.shield")
                    Label("No fabricated metrics", systemImage: "checkmark.seal")
                    Label("Destructive actions require confirmation", systemImage: "hand.raised")
                }.foregroundStyle(.secondary)
            }
        }
    }

    func processTable(limit: Int?, showControls: Bool) -> some View {
        let rows = limit.map { Array(model.filteredProcesses.prefix($0)) } ?? model.filteredProcesses
        return VStack(spacing: 0) {
            HStack {
                Text("Process").frame(maxWidth: .infinity, alignment: .leading)
                Text("Category").frame(width: 130, alignment: .leading)
                Text("PID").frame(width: 60, alignment: .trailing)
                Text("Writes").frame(width: 100, alignment: .trailing)
                Text("Rate").frame(width: 100, alignment: .trailing)
                Text("Reads").frame(width: 90, alignment: .trailing)
                if showControls { Text("I/O").frame(width: 90, alignment: .trailing) }
            }.font(.caption).foregroundStyle(.secondary).padding(.vertical, 6)
            Divider().overlay(Color.white.opacity(0.08))
            ForEach(rows) { p in
                VStack(alignment: .leading, spacing: 2) {
                    HStack {
                        Text(p.processName).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                        Text(p.category).lineLimit(1).font(.caption).foregroundStyle(.secondary).frame(width: 130, alignment: .leading)
                        Text("\(p.pid)").frame(width: 60, alignment: .trailing).foregroundStyle(.secondary)
                        Text(formatBytes(p.totalWriteBytes)).frame(width: 100, alignment: .trailing)
                        Text(formatRate(p.writeRateBps)).frame(width: 100, alignment: .trailing).foregroundStyle(.mint)
                        Text(formatBytes(p.totalReadBytes)).frame(width: 90, alignment: .trailing).foregroundStyle(.secondary)
                        if showControls {
                            let throttled = model.throttledPids.contains(p.pid)
                            Button(throttled ? "Restore" : "Throttle") { model.toggleThrottle(for: p) }
                                .buttonStyle(.bordered)
                                .controlSize(.small)
                                .tint(throttled ? .gray : .orange)
                                .frame(width: 90, alignment: .trailing)
                        }
                    }
                    if let path = p.exePath, !path.isEmpty, showControls {
                        Text(path).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                    }
                }
                .font(.callout)
                .padding(.vertical, 6)
                Divider().overlay(Color.white.opacity(0.05))
            }
        }
    }

    var healthCard: some View {
        let drive = model.primaryDrive
        let title = "SSD Health"
        let value = model.primaryHealthText
        let subtitle: String = {
            if let d = drive {
                if let pct = model.primaryHealthPercent {
                    return d.model
                }
                if d.smartSupported { return "\(d.model) • SMART verified" }
                return d.model
            }
            return "No SSD detected"
        }()
        return VStack(alignment: .leading, spacing: 10) {
            HStack { Image(systemName: "heart.text.square.fill").foregroundStyle(.mint); Spacer() }
            let healthColor: Color = {
                if model.primaryHealthPercent != nil { return .primary }
                if drive?.smartSupported == true { return .green }
                return .secondary
            }()
            Text(value)
                .font(.system(size: 24, weight: .bold))
                .foregroundStyle(healthColor)
            Text(title).font(.caption).foregroundStyle(.secondary)
            Text(subtitle).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(Color.white.opacity(0.10)))
    }

    func statCard(_ title: String, _ value: String, _ icon: String) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack { Image(systemName: icon).foregroundStyle(.mint); Spacer() }
            Text(value).font(.system(size: 24, weight: .bold))
            Text(title).font(.caption).foregroundStyle(.secondary)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(Color.white.opacity(0.10)))
    }

    func glassPanel<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title).font(.headline)
            content()
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).stroke(Color.white.opacity(0.10)))
        .shadow(color: .black.opacity(0.15), radius: 20, y: 10)
    }

    func infoRow(_ k: String, _ v: String) -> some View {
        HStack { Text(k).foregroundStyle(.secondary); Spacer(); Text(v) }.font(.callout)
    }

    func tag(_ s: String) -> some View {
        Text(s).font(.caption2).padding(.horizontal, 8).padding(.vertical, 4)
            .background(Color.white.opacity(0.10), in: Capsule())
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
