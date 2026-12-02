#!/usr/bin/env bash
# Run on a freshly installed, signed release with the emulator set to English or Chinese.
set -euo pipefail

app=com.graceride
adb shell am force-stop "$app"
adb shell am start -W -n "$app/org.pjstatecm.graceride.MainActivity"

for attempt in {1..30}; do
    if ! adb shell pidof "$app" >/dev/null; then
        adb logcat -b crash -d -t 80 >&2
        echo "Grace Ride exited during startup." >&2
        exit 1
    fi
    if adb shell timeout 6 uiautomator dump /data/local/tmp/grace-ride-ui.xml >/dev/null 2>&1 &&
       adb exec-out cat /data/local/tmp/grace-ride-ui.xml | grep -E 'text="(Sign in with passkey|使用通行密钥登录)"' >/dev/null; then
        break
    fi
    if [[ $attempt == 30 ]]; then
        echo "The release did not reach passkey sign-in." >&2
        exit 1
    fi
    sleep 1
done

for path in invite visit care; do
    if ! adb shell cmd package query-activities --brief -a android.intent.action.VIEW \
        -c android.intent.category.BROWSABLE -d "https://graceride.saliminn.my/$path/smoke" \
        -p "$app" | grep -F "$app/org.pjstatecm.graceride.MainActivity" >/dev/null; then
        echo "Android cannot route /$path/ links to Grace Ride." >&2
        exit 1
    fi
done
echo "Release sign-in and public link routing passed."
