import XCTest

final class GraceRideUITests: XCTestCase {
    override func setUpWithError() throws {
        continueAfterFailure = false
    }

    @MainActor
    func testAppLaunchesAndShowsPrimarySurface() throws {
        let app = XCUIApplication()
        app.launchArguments.append("-UITesting")
        app.launch()

        // Signed-out cold launch lands on either Login (Passkey / Email Sign In) or Splash -> Login.
        let signInExists = app.buttons.firstMatch.waitForExistence(timeout: 10)
            || app.staticTexts.firstMatch.waitForExistence(timeout: 5)
        XCTAssertTrue(signInExists, "Expected GraceRide initial UI surface to appear after launch")
    }
}
