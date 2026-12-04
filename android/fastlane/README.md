# Grace Ride Play uploads

Fastlane publishes a later Android App Bundle for `com.graceride`. The full write-up is [docs/ANDROID.md](../../docs/ANDROID.md) (section 4, “Play releases with Fastlane”).

Gradle signs the bundle. Fastlane does not keep a second keystore, does not change `versionCode` or `versionName`, and does not upload store listing text, changelogs, images, or screenshots.

Internal test v0.1.5 (versionCode 6) is on the internal track. Raise both numbers in `android/app/build.gradle.kts` before the next upload.

Requires Ruby 3.3. From `android/`:

```bash
bundle install
bundle exec fastlane test
bundle exec fastlane build
PLAY_SERVICE_ACCOUNT_JSON_PATH=/path/to/play-account.json bundle exec fastlane internal
PLAY_CONFIRM=upload PLAY_TRACK=alpha bundle exec fastlane upload
PLAY_TRACK=internal bundle exec fastlane validate
```

| Lane | What it does |
|---|---|
| `test` | `:app:testDebugUnitTest` |
| `build` | Signed `app-release.aab`. No upload. |
| `internal` | Upload to internal testing with status `completed`. |
| `upload` | Track from `track:` or `PLAY_TRACK` (default `internal`). `alpha`, `beta`, and `production` stop unless `PLAY_CONFIRM=upload`. |
| `validate` | Ask Google to validate. Nothing is published. |

`production` is stored as a `draft`. Promoting that draft is done in Play Console. This pipeline does not set a production rollout.

GitHub Actions runs this only from **Actions → Android Play → Run workflow** (`.github/workflows/android-play.yml`). A push to master does not upload an AAB.

Repository secrets: `ANDROID_KEYSTORE_BASE64`, `GR_STORE_PASSWORD`, `GR_KEY_ALIAS`, `GR_KEY_PASSWORD`, `PLAY_SERVICE_ACCOUNT_JSON`. Never commit the keystore, `keystore.properties`, or the service-account JSON.
