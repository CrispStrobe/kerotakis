import XCTest

final class FinderOpen: DocumentAssertions {
    private var packagedLab: XCUIApplication?
    override var lab: XCUIApplication { packagedLab ?? super.lab }

    func testLaunchServicesColdAndWarmOpen() throws {
        continueAfterFailure = false
        let path = try XCTUnwrap(Bundle(for: FinderOpen.self).object(forInfoDictionaryKey: "RegressionAppPath") as? String)
        packagedLab = XCUIApplication(url: URL(fileURLWithPath: path))
        let fixtures = XCUIApplication()
        lab.terminate()
        XCTAssertEqual(lab.state, .notRunning)
        fixtures.launchArguments = ["--open-lab"]
        fixtures.launch()
        resolveReplacement()
        requireOpened("ColdOpenProof.lab", saveCommand: "Save As…")
        fixtures.launchArguments = ["--open-session"]
        fixtures.launch()
        resolveReplacement(accept: false, required: true)
        requireOpened("ColdOpenProof.lab", saveCommand: "Save As…")
        fixtures.launchArguments = ["--open-session"]
        fixtures.launch()
        resolveReplacement(required: true)
        requireOpened("WarmOpenProof.kerolab", saveCommand: "Save Session…")
    }
}
