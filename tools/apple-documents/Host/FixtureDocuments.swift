import Foundation

struct FixtureDocuments {
    let lab: URL
    let session: URL

    init(directory: URL, suffix: String = "") throws {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        lab = directory.appending(path: "ColdOpenProof\(suffix).lab")
        session = directory.appending(path: "WarmOpenProof\(suffix).kerolab")
        try "add v1 water 20mL\n".write(to: lab, atomically: true, encoding: .utf8)
        let saved = #"{"format":"kerotakis-session","version":1,"script":"add v1 water 35mL\nwait 10s","position":1,"register":"lv1","notes":[{"text":"Files session proof","createdAt":"2026-12-06T10:00:00Z"}],"layout":{"version":2,"placements":{},"apparatus":{}}}"#
        try saved.write(to: session, atomically: true, encoding: .utf8)
    }
}
