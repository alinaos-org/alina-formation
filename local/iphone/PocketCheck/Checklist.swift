// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

struct Checklist {
    struct Item: Codable, Identifiable, Equatable {
        let id: UUID
        let title: String
        var done: Bool
    }

    enum Problem: Error { case invalidTitle, full, missing, damaged }

    private struct Snapshot: Codable {
        let version: Int
        let items: [Item]
    }

    private let url: URL
    private(set) var items: [Item]
    var completed: Int { items.filter(\.done).count }

    init(at url: URL) throws {
        self.url = url
        let data: Data
        do {
            data = try Data(contentsOf: url)
        } catch CocoaError.fileReadNoSuchFile {
            items = []
            return
        }
        guard data.count < 1_048_576 else { throw Problem.damaged }
        let saved = try JSONDecoder().decode(Snapshot.self, from: data)
        guard saved.version == 1, saved.items.count <= 100,
              Set(saved.items.map(\.id)).count == saved.items.count,
              saved.items.allSatisfy({ Self.clean($0.title) == $0.title })
        else { throw Problem.damaged }
        items = saved.items
    }

    static func clean(_ input: String) -> String? {
        let title = input.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty, title.count <= 80, title.utf8.count <= 512,
              title.rangeOfCharacter(from: .controlCharacters) == nil else { return nil }
        return title
    }

    mutating func add(_ input: String) throws {
        guard let title = Self.clean(input) else { throw Problem.invalidTitle }
        guard items.count < 100 else { throw Problem.full }
        try save(items + [Item(id: UUID(), title: title, done: false)])
    }

    mutating func toggle(_ id: UUID) throws {
        guard let index = items.firstIndex(where: { $0.id == id }) else { throw Problem.missing }
        var next = items
        next[index].done.toggle()
        try save(next)
    }

    mutating func remove(_ id: UUID) throws {
        guard items.contains(where: { $0.id == id }) else { throw Problem.missing }
        try save(items.filter { $0.id != id })
    }

    private mutating func save(_ next: [Item]) throws {
        let data = try JSONEncoder().encode(Snapshot(version: 1, items: next))
        try data.write(to: url, options: .atomic)
        items = next
    }
}
