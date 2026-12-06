import XCTest

class DocumentAssertions: XCTestCase {
    private lazy var installedLab = XCUIApplication(bundleIdentifier: "com.crispstrobe.kerotakis")
    var lab: XCUIApplication { installedLab }

    func resolveReplacement(accept: Bool = true, required: Bool = false) {
        XCTAssertTrue(lab.wait(for: .runningForeground, timeout: 30))
        let cancel = lab.buttons.matching(NSPredicate(format: "label ==[c] %@", "cancel")).firstMatch
        let present = cancel.waitForExistence(timeout: required ? 25 : 16)
        if required { XCTAssertTrue(present, lab.debugDescription) }
        if present {
            if accept { lab.buttons["Open…"].firstMatch.tap() }
            else { cancel.tap() }
        }
    }

    func requireOpened(_ filename: String, saveCommand: String) {
        XCTAssertTrue(lab.wait(for: .runningForeground, timeout: 30), lab.debugDescription)
        let save = lab.buttons[saveCommand].firstMatch
        if !save.exists { lab.buttons["File"].tap() }
        XCTAssertTrue(save.waitForExistence(timeout: 40), lab.debugDescription)
        let enabled = XCTNSPredicateExpectation(predicate: NSPredicate(format: "enabled == true"), object: save)
        XCTAssertEqual(XCTWaiter.wait(for: [enabled], timeout: 35), .completed, lab.debugDescription)
        save.tap()
        let name = lab.textFields.firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 12), lab.debugDescription)
        XCTAssertEqual(name.value as? String, filename)
        lab.buttons.matching(NSPredicate(format: "label ==[c] %@", "cancel")).firstMatch.tap()
    }

}
