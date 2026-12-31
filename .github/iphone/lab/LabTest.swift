import XCTest

/// Starts it, closes the app altogether, and pulls down what the locked phone shows.
final class LabTest: XCTestCase {
  func testLab() throws {
    let told = ProcessInfo.processInfo.environment
    let app = XCUIApplication(bundleIdentifier: "com.brallex.frisk.lab")
    for key in ["WORK", "REST", "ROUNDS", "DARK", "N", "SIZES", "SOUND"] { app.launchEnvironment[key] = told[key] }
    app.launch()
    if told["SOUND"] != nil {
      let screen = XCUIApplication(bundleIdentifier: "com.apple.springboard")
      let allow = screen.alerts.buttons["Allow"].firstMatch
      if allow.waitForExistence(timeout: 15) { allow.tap() }
      sleep(2)
      XCUIDevice.shared.press(.home)
      XCUIDevice.shared.perform(NSSelectorFromString("pressLockButton"))
      sleep(75)
      return
    }
    if let sizes = told["SIZES"], !sizes.isEmpty {
      sleep(UInt32(22 * sizes.split(separator: " ").count + 4))
      return
    }
    // drawn first, as when one puts the app away
    sleep(6)
    if told["KEEP"] == "1" { XCUIDevice.shared.press(.home) } else { app.terminate() }
    let screen = XCUIApplication(bundleIdentifier: "com.apple.springboard")
    let top = screen.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0))
    top.press(forDuration: 0.1, thenDragTo: screen.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.9)))
    let allow = screen.buttons["Allow"].firstMatch
    if allow.waitForExistence(timeout: 8) { allow.tap() }
    print("LAB seen \(Int(Date().timeIntervalSince1970))")
    sleep(UInt32(told["LONG"] ?? "") ?? 40)
    print("LAB press: \(screen.buttons["press"].exists)")
  }
}
