import SwiftUI
#if os(macOS)
import AppKit
#endif

@main
struct DocumentFixtures: App {
    private static let lab = "add v1 water 20mL\n"
    private static let session = #"{"format":"kerotakis-session","version":1,"script":"add v1 water 35mL\nwait 10s","position":1,"register":"lv1","notes":[{"text":"Files session proof","createdAt":"2026-12-06T10:00:00Z"}],"layout":{"version":2,"placements":{},"apparatus":{}}}"#
    @State private var failure: String?
    private static let suffix = ProcessInfo.processInfo.environment["KEROTAKIS_FIXTURE_RUN"] ?? ""
    private static let labName = "ColdOpenProof\(suffix).lab"
    private static let sessionName = "WarmOpenProof\(suffix).kerolab"
    #if os(macOS)
    private static let directory = FileManager.default.temporaryDirectory.appending(path: "kerotakis-document-fixtures-\(ProcessInfo.processInfo.processIdentifier)")
    #else
    private static let directory = URL.documentsDirectory
    #endif

    var body: some Scene {
        WindowGroup {
            VStack {
                Text(failure ?? "Kerotakis Fixtures")
            }
            .padding()
            .onAppear {
                do {
                    try FileManager.default.createDirectory(at: Self.directory, withIntermediateDirectories: true)
                    try Self.lab.write(to: Self.directory.appending(path: Self.labName), atomically: true, encoding: .utf8)
                    try Self.session.write(to: Self.directory.appending(path: Self.sessionName), atomically: true, encoding: .utf8)
                    #if os(macOS)
                    if CommandLine.arguments.contains("--open-lab") { open(Self.labName) }
                    if CommandLine.arguments.contains("--open-session") { open(Self.sessionName) }
                    #endif
                } catch { failure = error.localizedDescription }
            }
        }
    }

    #if os(macOS)
    private func open(_ name: String) {
        guard let app = Bundle.main.object(forInfoDictionaryKey: "RegressionAppPath") as? String else {
            failure = "No Kerotakis application was supplied."
            return
        }
        NSWorkspace.shared.open([Self.directory.appending(path: name)],
                                withApplicationAt: URL(fileURLWithPath: app), configuration: .init()) { _, error in
            if let error { DispatchQueue.main.async { failure = error.localizedDescription } }
        }
    }
    #endif
}
