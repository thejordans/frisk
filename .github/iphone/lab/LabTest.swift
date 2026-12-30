import XCTest

/// Starts it, closes the app altogether, and pulls down what the locked phone shows.
final class LabTest: XCTestCase {
  func testLab() throws {
    let told = ProcessInfo.processInfo.environment
    let app = XCUIApplication(bundleIdentifier: "com.brallex.frisk.lab")
    for key in ["WORK", "REST", "ROUNDS", "DARK", "N"] { app.launchEnvironment[key] = told[key] }
    app.launch()
    // drawn first, as when one puts the app away
    sleep(6)
    app.terminate()
    let screen = XCUIApplication(bundleIdentifier: "com.apple.springboard")
    let top = screen.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0))
    top.press(forDuration: 0.1, thenDragTo: screen.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.9)))
    let allow = screen.buttons["Allow"].firstMatch
    if allow.waitForExistence(timeout: 2) { allow.tap() }
    sleep(UInt32(told["LONG"] ?? "") ?? 40)
    print("LAB press: \(screen.buttons["press"].exists)")
    XCUIDevice.shared.press(.home)
  }
}
