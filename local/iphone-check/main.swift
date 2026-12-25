// SPDX-License-Identifier: AGPL-3.0-only
// Same source as the app. No SwiftUI or mock Apple frameworks on Linux.
import Foundation

struct Unexpected: Error { let operation: String }

func require(_ condition: @autoclosure () throws -> Bool, _ operation: String) throws {
    guard try condition() else { throw Unexpected(operation: operation) }
}

func mustFail(_ operation: String, _ run: () throws -> Void) throws {
    do { try run() } catch { return }
    throw Unexpected(operation: operation)
}

let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let file = directory.appendingPathComponent("items.json")
var list = try Checklist(at: file)
switch CommandLine.arguments[2] {
case "create":
    try require(list.items.isEmpty && list.completed == 0, "initial state")
    for invalid in ["  \n", "a\nb", String(repeating: "a", count: 81),
                    "a" + String(repeating: "\u{0308}", count: 400)] {
        try mustFail("reject invalid title") { try list.add(invalid) }
    }
    try require(!FileManager.default.fileExists(atPath: file.path), "no invalid writes")
    try list.add("  Check map  ")
    try list.add("Check map")
    try list.add("Café ✈️")
    try require(list.items[0].title == list.items[1].title, "trim spaces")
    try require(list.items[0].id != list.items[1].id, "stable identities")
    try list.toggle(list.items[0].id)
    try require(list.completed == 1 && !list.items[1].done, "independent duplicates")
    try mustFail("stale toggle") { try list.toggle(UUID()) }
    try mustFail("stale deletion") { try list.remove(UUID()) }
    print("PASS add, validation, duplicate titles, completion and stale identifiers")
case "reload":
    try require(list.items.count == 3 && list.completed == 1, "restart")
    try require(list.items[0].done && list.items[2].title == "Café ✈️", "UTF-8 and order")
    try list.toggle(list.items[0].id)
    try require(list.completed == 0, "undo completion")
    for item in list.items { try list.remove(item.id) }
    print("PASS fresh process reload, Unicode, undo and deletion")
case "recovery":
    try require(list.items.isEmpty, "deletion persisted")
    for index in 0..<100 { try list.add("Task \(index)") }
    try mustFail("bounded list") { try list.add("Too many") }
    try require(list.items.count == 100, "limit retained")
    let good = try Data(contentsOf: file)
    var altered = try JSONSerialization.jsonObject(with: good) as! [String: Any]
    let rows = altered["items"] as! [[String: Any]]
    altered["items"] = [rows[0], rows[0]]
    for bad in [Data(), Data("{".utf8), Data(#"{"version":2,"items":[]}"#.utf8),
                try JSONSerialization.data(withJSONObject: altered), Data(repeating: 0, count: 1_048_576)] {
        try bad.write(to: file)
        try mustFail("ignore malformed data") { _ = try Checklist(at: file) }
        try require(Data(contentsOf: file) == bad, "preserve unreadable file")
    }
    let before = list.items
    // Replace the synthetic file with a directory to guarantee an atomic write error.
    try FileManager.default.removeItem(at: file)
    try FileManager.default.createDirectory(at: file, withIntermediateDirectories: false)
    try mustFail("write error") { try list.toggle(before[0].id) }
    try require(list.items == before, "no change after failed save")
    print("PASS restart after deletion, capacity, malformed saves and failed-write rollback")
default:
    throw Unexpected(operation: "test mode")
}
