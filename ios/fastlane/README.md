# Grace Ride iOS Fastlane

Run commands from the `ios/` directory using Bundler (`bundle install && bundle exec fastlane <lane>`).

## Lanes

- `bundle exec fastlane ios test` — Runs `swift test --package-path GraceRideKit` and unsigned `xcodebuild build-for-testing` for `GraceRide`, `GraceRideWidgetExtension`, and `GraceRideUITests`.
- `IOS_CONFIRM=upload bundle exec fastlane ios beta` — Archives `GraceRide.xcodeproj` (`Release`, `GraceRide` scheme) and uploads `GraceRide.ipa` to TestFlight via App Store Connect API key (`ASC_KEY_ID`, `ASC_ISSUER_ID`, and `ASC_KEY_FILEPATH` or `ASC_KEY_CONTENT`).

Never commit `.p8` API keys, provisioning profiles, or distribution certificates into git. See `docs/IOS.md` for full release steps.
