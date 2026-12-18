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
                case .health: health
                case .optimize: optimize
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
                statCard("Total Events", "\(model.status.totalEventsProcessed)", "chart.bar")
                statCard("Dropped", "\(model.status.droppedEvents)", "exclamationmark.triangle")
                statCard("Uptime", formatUptime(model.status.uptimeSeconds), "clock")
                statCard("Drives", "\(model.drives.count)", "internaldrive")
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
                }
            }
            glassPanel("Top Writing Processes") { processTable(limit: 8) }
            if let err = model.status.lastError, !err.isEmpty {
                glassPanel("Status Note") { Text(err).foregroundStyle(.orange).font(.callout) }
            }
        }
    }

    var monitor: some View {
        VStack(alignment: .leading, spacing: 18) {
            glassPanel("Live Process Write Activity (directly measured)") { processTable(limit: 20) }
        }
    }

    var health: some View {
        VStack(alignment: .leading, spacing: 18) {
            if model.drives.isEmpty {
                glassPanel("Drives") { Text("No SSDs detected or discovery unavailable.").foregroundStyle(.secondary) }
            } else {
                ForEach(model.drives) { d in
                    glassPanel(d.model) {
                        VStack(alignment: .leading, spacing: 10) {
                            infoRow("Device", d.driveId)
                            infoRow("Bus", d.busType)
                            infoRow("Capacity", formatBytes(d.capacityBytes))
                            infoRow("SMART supported", d.smartSupported ? "Yes" : "No")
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
                                tag(rec.riskLevel); tag(rec.confidence); if rec.reversible { tag("Reversible") }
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

    var settings: some View {
        VStack(alignment: .leading, spacing: 18) {
            glassPanel("About") {
                VStack(alignment: .leading, spacing: 8) {
                    infoRow("Engine version", model.status.engineVersion)
                    infoRow("ABI", "\(model.status.abiVersion)")
                    infoRow("Mode", model.status.monitoringMode)
                    Text("SSD Guardian macOS runs locally. It measures per-process disk I/O via macOS kernel counters and does not fabricate SMART telemetry.")
                        .font(.callout).foregroundStyle(.secondary).padding(.top, 4)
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

    func processTable(limit: Int) -> some View {
        VStack(spacing: 0) {
            HStack {
                Text("Process").frame(maxWidth: .infinity, alignment: .leading)
                Text("PID").frame(width: 60, alignment: .trailing)
                Text("Writes").frame(width: 100, alignment: .trailing)
                Text("Rate").frame(width: 100, alignment: .trailing)
            }.font(.caption).foregroundStyle(.secondary).padding(.vertical, 6)
            Divider().overlay(Color.white.opacity(0.08))
            ForEach(model.processes.prefix(limit)) { p in
                HStack {
                    Text(p.processName).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                    Text("\(p.pid)").frame(width: 60, alignment: .trailing).foregroundStyle(.secondary)
                    Text(formatBytes(p.totalWriteBytes)).frame(width: 100, alignment: .trailing)
                    Text(formatRate(p.writeRateBps)).frame(width: 100, alignment: .trailing).foregroundStyle(.mint)
                }
                .font(.callout)
                .padding(.vertical, 6)
                Divider().overlay(Color.white.opacity(0.05))
            }
        }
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
    if b >= 1_073_741_824 { return String(format: "%.1f GB", b/1_073_741_824) }
    if b >= 1_048_576 { return String(format: "%.1f MB", b/1_048_576) }
    if b >= 1024 { return String(format: "%.1f KB", b/1024) }
    return "\(bytes) B"
}
func formatRate(_ bps: Double) -> String { formatBytes(UInt64(max(0,bps))) + "/s" }
func formatUptime(_ s: UInt64) -> String { let h=s/3600; let m=(s%3600)/60; return h>0 ? "\(h)h \(m)m" : "\(m)m" }
