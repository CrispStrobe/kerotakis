import AppKit
import XCTest

final class FinderOpen: DocumentAssertions {
    private var packagedLab: XCUIApplication?
    override var lab: XCUIApplication { packagedLab ?? super.lab }

    func testLaunchServicesColdAndWarmOpen() throws {
        continueAfterFailure = false
        let path = try XCTUnwrap(Bundle(for: FinderOpen.self).object(forInfoDictionaryKey: "RegressionAppPath") as? String)
        packagedLab = XCUIApplication(url: URL(fileURLWithPath: path))
        let fixtures = try FixtureDocuments(directory: FileManager.default.temporaryDirectory.appending(path: UUID().uuidString))
        try XCTSkipIf(!NSRunningApplication.runningApplications(withBundleIdentifier: "com.crispstrobe.kerotakis").isEmpty,
                      "Run the cold-open check with Kerotakis closed in the test login.")
        XCTAssertEqual(lab.state, .notRunning)
        try launchServicesOpen(fixtures.lab, application: path)
        if resolveReplacement(accept: false) {
            throw XCTSkip("The test login has an existing bench. The replacement was cancelled.")
        }
        requireOpened(fixtures.lab.lastPathComponent, saveCommand: "Save As…")
        try launchServicesOpen(fixtures.session, application: path)
        resolveReplacement(accept: false, required: true)
        requireOpened(fixtures.lab.lastPathComponent, saveCommand: "Save As…")
        try launchServicesOpen(fixtures.session, application: path)
        resolveReplacement(required: true)
        requireOpened(fixtures.session.lastPathComponent, saveCommand: "Save Session…")
    }

    private func launchServicesOpen(_ document: URL, application: String) throws {
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/usr/bin/open")
        task.arguments = ["-a", application, document.path]
        let error = Pipe()
        task.standardError = error
        try task.run()
        task.waitUntilExit()
        let stderr = String(decoding: error.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        XCTAssertEqual(task.terminationStatus, 0, stderr)
    }
}
