import XCTest

/// Locks the phone while Frisk has something going on, and presses the button it shows there
/// (app/ios/Widgets). Photos to look at, and the time each was taken. Run by iphone.yml.
final class Locked: XCTestCase {
  private let screen = XCUIApplication(bundleIdentifier: "com.apple.springboard")
  private let told = ProcessInfo.processInfo.environment

  private var button: XCUIElement { screen.buttons["press"].firstMatch }

  func testLocked() throws {
    if told["KIND"] == "mode" { allowHealth() }
    lock() // off
    lock() // and on again
    if dark { lock() }
    let shows = button.waitForExistence(timeout: told["KIND"] == "first" ? 40 : 90)
    if told["KIND"] == "first" {
      print("FIRST shows: \(shows)")
      return XCUIDevice.shared.press(.home)
    }
    photo("locked")
    XCTAssertTrue(shows, "the locked phone shows nothing")
    if told["KIND"] == "mode" {
      // more than it is told of beforehand, without a touch
      for n in 1...4 {
        sleep(38)
        wake()
        photo("short\(n)")
      }
      // what a signal looks like, and that it goes away
      for n in 1...7 {
        photo("signal\(n)")
        sleep(1)
      }
      // it stands still when it is paused
      // (nothing is there while the screen is off)
      func paused() -> Bool { button.exists && button.label == "Go on" }
      for _ in 1...8 where !paused() {
        // it may be asked for more first, some times where a slow phone gave up drawing it
        press()
        // and a slow phone takes its time to draw it: another press would go on again
        for n in 1...15 where !paused() {
          sleep(1)
          if n % 5 == 0 { wake() }
        }
      }
      wake()
      photo("paused1")
      sleep(5)
      photo("paused2")
      // and is gone when it is stopped
      let stop = screen.buttons["other"].firstMatch
      XCTAssertTrue(stop.waitForExistence(timeout: 5), "nothing to stop it with")
      if stop.exists { stop.tap() }
      sleep(6)
      wake()
      photo("stopped")
      XCTAssertFalse(button.exists, "it was stopped, and still shows")
      return XCUIDevice.shared.press(.home)
    }
    if told["KIND"] == "strict" {
      // the phone takes no notice of the app, so it runs out of what it knew: then the button
      // asks for more, and mustn't pause what goes on
      sleep(100)
      wake()
      photo("lost")
      press()
      sleep(15)
      wake()
      photo("updated")
      XCTAssertEqual(button.label, "Pause", "it was paused, and not told more")
      return XCUIDevice.shared.press(.home)
    }
    sleep(40)
    wake()
    photo("later")
    // the set that was one's turn, or a pause, without the app being opened
    press()
    sleep(3)
    photo("tapped")
    // asked the first time only
    let allow = screen.buttons["Allow"].firstMatch
    if allow.waitForExistence(timeout: 2) { allow.tap() }
    sleep(3)
    wake()
    if told["KIND"] == "intervals" { press() }
    sleep(12)
    wake()
    photo("after")
    print(screen.debugDescription)
    XCUIDevice.shared.press(.home)
  }

  /// What iOS asks the first time its workout mode is wanted (Workout.swift). It lies over the app,
  /// and belongs to another part of iOS.
  private func allowHealth() {
    XCUIApplication(bundleIdentifier: "com.brallex.frisk").activate()
    // first the notifications, which are what sounds
    let sounds = screen.alerts.buttons["Allow"].firstMatch
    if sounds.waitForExistence(timeout: 15) { sounds.tap() }
    sleep(8)
    tapHealth("Turn On All", CGVector(dx: 0.2, dy: 0.517))
    sleep(2)
    tapHealth("Allow", CGVector(dx: 0.5, dy: 0.854))
    sleep(4)
    photo("allowed")
    XCUIDevice.shared.press(.home)
    sleep(2)
  }

  private func tapHealth(_ label: String, _ place: CGVector) {
    for id in ["com.brallex.frisk", "com.apple.HealthPrivacyService", "com.apple.springboard"] {
      let it = XCUIApplication(bundleIdentifier: id).descendants(matching: .any)
        .matching(NSPredicate(format: "label == %@", label)).firstMatch
      if it.exists, it.isHittable {
        print("PRESSED \(label) in \(id)")
        return it.tap()
      }
    }
    print("PRESSED \(label) where it is on an iPhone Pro")
    screen.coordinate(withNormalizedOffset: place).tap()
  }

  /// One button for all the moments: what it does is what shows.
  private func press() {
    guard button.waitForExistence(timeout: 5) else { return XCTFail("no button to press") }
    print("PRESSED \(button.label)")
    button.tap()
  }

  /// The button on the side turns the screen on, or off if it was on: without a screen that is
  /// always on it must be on for one to see or press anything.
  private func wake() {
    lock()
    if dark { lock() }
  }

  private var dark: Bool {
    guard let image = XCUIScreen.main.screenshot().image.cgImage else { return false }
    var dots = [UInt8](repeating: 0, count: 16 * 16 * 4)
    dots.withUnsafeMutableBytes { all in
      CGContext(
        data: all.baseAddress, width: 16, height: 16, bitsPerComponent: 8, bytesPerRow: 64,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
      )?.draw(image, in: CGRect(x: 0, y: 0, width: 16, height: 16))
    }
    return !dots.enumerated().contains { $0.offset % 4 < 3 && $0.element > 8 }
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
