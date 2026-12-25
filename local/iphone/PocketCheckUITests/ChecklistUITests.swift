// SPDX-License-Identifier: AGPL-3.0-only
import XCTest

final class ChecklistUITests: XCTestCase {
    @MainActor
    func testChecklistSurvivesRelaunch() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-PocketCheckTest", UUID().uuidString]
        app.launch()
        let title = app.textFields["title"]
        let add = app.buttons["add"]
        XCTAssertTrue(title.waitForExistence(timeout: 12))
        XCTAssertFalse(add.isEnabled)
        title.tap()
        title.typeText("Check map")
        add.tap()
        let task = app.buttons["task-Check map"]
        XCTAssertTrue(task.waitForExistence(timeout: 5))
        XCTAssertEqual(task.value as? String, "Open")
        task.tap()
        let summary = app.staticTexts["summary"]
        XCTAssertEqual(summary.label, "1 of 1 complete")
        app.terminate()
        app.launch()
        XCTAssertTrue(task.waitForExistence(timeout: 12))
        XCTAssertEqual(task.value as? String, "Complete")
        XCTAssertEqual(summary.label, "1 of 1 complete")
        let snapshot = XCTAttachment(data: app.screenshot().pngRepresentation, uniformTypeIdentifier: "public.png")
        snapshot.name = "Saved checklist.png"
        snapshot.lifetime = .keepAlways
        self.add(snapshot)
        app.buttons["delete-Check map"].tap()
        XCTAssertEqual(summary.label, "0 of 0 complete")
        app.terminate()
        app.launch()
        XCTAssertTrue(summary.waitForExistence(timeout: 12))
        XCTAssertEqual(summary.label, "0 of 0 complete")
        XCTAssertFalse(task.exists)
    }
}
