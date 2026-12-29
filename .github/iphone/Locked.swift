import XCTest

/// Locks the phone while Frisk has something going on, and presses the button it shows there
/// (app/ios/Widgets). Photos to look at, and the time each was taken. Run by iphone.yml.
final class Locked: XCTestCase {
  private let screen = XCUIApplication(bundleIdentifier: "com.apple.springboard")
  private let told = ProcessInfo.processInfo.environment

  func testLocked() throws {
    lock() // off
    lock() // and on again
    photo("locked")
    sleep(40)
    lock()
    photo("later")
    // the set that was one's turn, or a pause, without the app being opened
    press(["Done", "Klart", "Pause", "Pausa"])
    sleep(3)
    photo("tapped")
    // asked the first time only
    let allow = screen.buttons["Allow"].firstMatch
    if allow.waitForExistence(timeout: 2) { allow.tap() }
    sleep(3)
    lock()
    sleep(1)
    if told["KIND"] == "intervals" { press(["Resume", "Fortsätt", "Go on"]) }
    sleep(12)
    lock()
    photo("after")
    print(screen.debugDescription)
    XCUIDevice.shared.press(.home)
  }

  private func press(_ words: [String]) {
    for word in words {
      let button = screen.buttons[word].firstMatch
      if button.exists {
        print("PRESSED \(word)")
        return button.tap()
      }
    }
    print("PRESSED where it is on an iPhone Pro: none of \(words) found")
    screen.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: told["KIND"] == "rest" ? 0.593 : 0.69)).tap()
  }

  /// The button on the side, which only Apple's own tests may press by name.
  private func lock() {
    XCUIDevice.shared.perform(NSSelectorFromString("pressLockButton"))
    sleep(2)
  }

  private func photo(_ name: String) {
    let file = "\(told["PHOTOS"] ?? "/tmp")/ios-\(told["KIND"] ?? "")-\(name).png"
    let png = XCUIScreen.main.screenshot().pngRepresentation
    do { try png.write(to: URL(fileURLWithPath: file)) } catch { print("no photo: \(error)") }
    print("PHOTOGRAPHED \(name) \(Date())")
  }
}
