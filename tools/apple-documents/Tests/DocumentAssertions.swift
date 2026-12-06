import XCTest

class DocumentAssertions: XCTestCase {
    private lazy var installedLab = XCUIApplication(bundleIdentifier: "com.crispstrobe.kerotakis")
    var lab: XCUIApplication { installedLab }

    private func button(_ command: String) -> XCUIElement {
        let localizations = [
            "Bench menu": ["Labormenü", "Menu du laboratoire"],
            "File": ["Datei", "Fichier"],
            "Open…": ["Öffnen…", "Ouvrir…"],
            "cancel": ["abbrechen", "annuler"],
            "Save As…": ["Speichern unter …", "Enregistrer sous…"],
            "Save Session…": ["Sitzung speichern…", "Enregistrer la session…"],
        ]
        let labels = [command] + (localizations[command] ?? [])
        let matches = labels.map { name in
            #if os(macOS)
            NSPredicate(format: "label ==[c] %@ OR title ==[c] %@", name, name)
            #else
            NSPredicate(format: "label ==[c] %@", name)
            #endif
        }
        return lab.buttons.matching(NSCompoundPredicate(orPredicateWithSubpredicates: matches)).firstMatch
    }

    func waitForBenchMenu() {
        let expectation = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            self.button("Bench menu").exists || self.button("File").exists
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [expectation], timeout: 90), .completed, lab.debugDescription)
    }

    @discardableResult
    func resolveReplacement(accept: Bool = true, required: Bool = false) -> Bool {
        XCTAssertTrue(lab.wait(for: .runningForeground, timeout: 30))
        let cancel = button("cancel")
        let present = cancel.waitForExistence(timeout: required ? 25 : 16)
        if required { XCTAssertTrue(present, lab.debugDescription) }
        if present {
            if accept { button("Open…").tap() }
            else { cancel.tap() }
        }
        return present
    }

    func requireOpened(_ filename: String, saveCommand: String) {
        XCTAssertTrue(lab.wait(for: .runningForeground, timeout: 30), lab.debugDescription)
        let save = button(saveCommand)
        if !save.exists {
            let menu = button("Bench menu")
            if menu.exists { menu.tap() }
            else { button("File").tap() }
        }
        XCTAssertTrue(save.waitForExistence(timeout: 40), lab.debugDescription)
        let enabled = XCTNSPredicateExpectation(predicate: NSPredicate(format: "enabled == true"), object: save)
        XCTAssertEqual(XCTWaiter.wait(for: [enabled], timeout: 35), .completed, lab.debugDescription)
        save.tap()
        let name = lab.textFields.firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 12), lab.debugDescription)
        XCTAssertEqual(name.value as? String, filename)
        button("cancel").tap()
    }

}
