// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI

@main
struct PocketCheckApp: App {
    var body: some Scene {
        WindowGroup { ChecklistView() }
    }
}

struct ChecklistView: View {
    @State private var list: Checklist?
    @State private var draft = ""
    @State private var problem: String?
    @FocusState private var writing: Bool

    var body: some View {
        NavigationStack {
            if let current = list {
                List {
                    Section {
                        VStack(alignment: .leading, spacing: 10) {
                            Label("On this iPhone", systemImage: "iphone")
                                .font(.subheadline).foregroundStyle(.secondary)
                            Text("\(current.completed) of \(current.items.count) complete")
                                .font(.title2.weight(.semibold)).accessibilityIdentifier("summary")
                            ProgressView(value: Double(current.completed),
                                         total: Double(max(1, current.items.count)))
                                .tint(.teal).accessibilityHidden(true)
                        }.padding(.vertical, 8)
                    }
                    Section {
                        HStack {
                            TextField("New task", text: $draft)
                                .focused($writing).submitLabel(.done).onSubmit(add)
                                .accessibilityIdentifier("title")
                            Button("Add", action: add)
                                .buttonStyle(.borderedProminent)
                                .disabled(Checklist.clean(draft) == nil)
                                .accessibilityIdentifier("add")
                        }
                        if !draft.isEmpty && Checklist.clean(draft) == nil {
                            Text("Enter one line of up to 80 characters.")
                                .font(.footnote).foregroundStyle(.secondary)
                        }
                    }
                    Section("My tasks") {
                        if current.items.isEmpty {
                            Text("Add a task to get started.").foregroundStyle(.secondary)
                        }
                        ForEach(current.items) { item in
                            HStack {
                                Button {
                                    edit { try $0.toggle(item.id) }
                                } label: {
                                    HStack {
                                        Image(systemName: item.done ? "checkmark.circle.fill" : "circle")
                                            .foregroundStyle(.teal)
                                        Text(item.title).strikethrough(item.done).multilineTextAlignment(.leading)
                                    }.frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .accessibilityLabel(item.title)
                                .accessibilityValue(item.done ? "Complete" : "Open")
                                .accessibilityIdentifier("task-" + item.title)
                                Button(role: .destructive) {
                                    edit { try $0.remove(item.id) }
                                } label: {
                                    Image(systemName: "trash").frame(width: 44, height: 44)
                                }
                                .buttonStyle(.borderless)
                                .accessibilityLabel("Delete " + item.title)
                                .accessibilityIdentifier("delete-" + item.title)
                            }
                        }
                    }
                }
                .navigationTitle("Pocket Check")
                .scrollDismissesKeyboard(.interactively)
            } else {
                ContentUnavailableView("Can’t open your list", systemImage: "exclamationmark.triangle",
                    description: Text("The saved file was left untouched."))
            }
        }
        .tint(.teal)
        .onAppear(perform: load)
        .alert("Couldn’t save", isPresented: Binding(
            get: { problem != nil }, set: { if !$0 { problem = nil } }
        )) { Button("OK") { problem = nil } } message: { Text(problem ?? "") }
    }

    private func load() {
        guard list == nil else { return }
        let args = ProcessInfo.processInfo.arguments
        let testID = args.firstIndex(of: "-PocketCheckTest").flatMap {
            args.dropFirst($0 + 1).first.flatMap { UUID(uuidString: $0) }
        }
        let file = testID.map { "test-\($0.uuidString).json" } ?? "tasks.json"
        list = try? Checklist(at: URL.documentsDirectory.appendingPathComponent(file))
    }

    private func add() {
        guard Checklist.clean(draft) != nil else { return }
        if edit({ try $0.add(draft) }) {
            draft = ""
            writing = false
        }
    }

    @discardableResult
    private func edit(_ change: (inout Checklist) throws -> Void) -> Bool {
        guard var next = list else { return false }
        do {
            try change(&next)
            list = next
            return true
        } catch Checklist.Problem.full {
            problem = "The list holds 100 tasks. Remove one before adding another."
        } catch {
            problem = "Your list hasn’t changed. Check device storage and try again."
        }
        return false
    }
}
