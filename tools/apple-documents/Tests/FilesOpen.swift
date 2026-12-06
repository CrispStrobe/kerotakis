import XCTest

final class FilesOpen: DocumentAssertions {
    let files = XCUIApplication(bundleIdentifier: "com.apple.DocumentsApp")

    func testColdAndWarmOpenFromFiles() {
        continueAfterFailure = false
        let fixtures = XCUIApplication()
        let suffix = "-" + String(UUID().uuidString.prefix(6))
        let cold = "ColdOpenProof\(suffix)"
        let warm = "WarmOpenProof\(suffix)"
        fixtures.launchEnvironment["KEROTAKIS_FIXTURE_RUN"] = String(suffix)
        fixtures.launch()
        XCTAssertTrue(fixtures.staticTexts["Kerotakis Fixtures"].waitForExistence(timeout: 20))
        lab.launch()
        XCTAssertTrue(lab.buttons["File"].waitForExistence(timeout: 90), lab.debugDescription)
        lab.terminate()
        XCTAssertEqual(lab.state, .notRunning)
        files.launch()
        if !fileElement(cold).exists {
            let browse = files.buttons["Browse"].firstMatch
            if browse.exists && browse.isHittable { browse.tap() }
            tapFileElement("On My iPad")
            tapFileElement("Kerotakis Fixtures")
        }
        tapFileElement(cold)
        XCTAssertTrue(lab.wait(for: .runningForeground, timeout: 30), files.debugDescription)
        resolveReplacement()
        requireOpened("\(cold).lab", saveCommand: "Save As…")
        files.activate()
        tapFileElement(warm)
        XCTAssertTrue(lab.wait(for: .runningForeground, timeout: 30), files.debugDescription)
        resolveReplacement(accept: false, required: true)
        requireOpened("\(cold).lab", saveCommand: "Save As…")
        files.activate()
        tapFileElement(warm)
        resolveReplacement(required: true)
        requireOpened("\(warm).kerolab", saveCommand: "Save Session…")
    }

    private func fileElement(_ label: String) -> XCUIElement {
        files.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH[c] %@", label)).firstMatch
    }

    private func tapFileElement(_ label: String) {
        let element = fileElement(label)
        XCTAssertTrue(element.waitForExistence(timeout: 20), files.debugDescription)
        element.tap()
    }


}
