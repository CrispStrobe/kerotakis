import SwiftUI

@main
struct DocumentFixtures: App {
    @State private var failure: String?

    var body: some Scene {
        WindowGroup {
            Text(failure ?? "Kerotakis Fixtures")
                .padding()
                .onAppear {
                    #if os(iOS)
                    do {
                        let suffix = ProcessInfo.processInfo.environment["KEROTAKIS_FIXTURE_RUN"] ?? ""
                        _ = try FixtureDocuments(directory: URL.documentsDirectory, suffix: suffix)
                    } catch { failure = error.localizedDescription }
                    #endif
                }
        }
    }
}
