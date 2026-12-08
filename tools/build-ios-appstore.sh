#!/usr/bin/env bash
# Build, sign and upload the iOS app for TestFlight / the App Store.
#
# Signing is MANUAL against the account's canonical Distribution
# certificate and the "Kerotakis AppStore CI" profile. Automatic signing
# would let Xcode mint certificates against a hard account-wide cap whose
# overflow is resolved by revoking one that other apps depend on, and would
# manage capabilities — which invalidates every profile for the App ID.
# See tools/ios/patch-signing.py.
#
# Order matters and is enforced below:
#   init -> privacy manifest (regenerates the pbxproj)
#        -> signing patch (must be last; a regenerate discards it)
#        -> build
#
# Usage: tools/build-ios-appstore.sh [--no-upload]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TAURI="$ROOT/web/app/src-tauri"
GEN="$TAURI/gen/apple"

TEAM_ID="${ASC_TEAM_ID:-N9XSJ4M3GT}"
BUNDLE_ID="${BUNDLE_ID:-com.crispstrobe.kerotakis}"
KEY_ID="${ASC_KEY_ID:-9RMU3C7422}"
ISSUER_ID="${ASC_ISSUER_ID:-5f618ba3-98ef-42ad-835c-fbbef6c76cf5}"
PROFILE_NAME="${IOS_PROFILE_NAME:-Kerotakis AppStore CI}"

UPLOAD=1
[ "${1:-}" = "--no-upload" ] && UPLOAD=0

VERSION="$(python3 -c "import json; print(json.load(open('$TAURI/tauri.conf.json', encoding='utf-8'))['version'])")"
echo "== Kerotakis $VERSION -> iOS App Store"

echo "== the signing identity is present"
security find-identity -v -p codesigning \
    | grep -F "Apple Distribution: Christian Ströbele ($TEAM_ID)" >/dev/null \
    || { echo "missing the canonical Apple Distribution identity; import the .p12"; exit 1; }

echo "== the provisioning profile, where Xcode looks for it"
PROF="$TAURI/ios.mobileprovision"
if [ -n "${ASC_PROFILE_BASE64:-}" ]; then
    printf %s "$ASC_PROFILE_BASE64" | base64 -d > "$PROF"
else
    python3 "$ROOT/tools/asc/fetch-profile.py" "$PROFILE_NAME" "$PROF"
fi
security cms -D -i "$PROF" > /tmp/kero-ios-profile.plist
UUID="$(plutil -extract UUID raw -o - /tmp/kero-ios-profile.plist)"
PROFDIR="$HOME/Library/MobileDevice/Provisioning Profiles"
mkdir -p "$PROFDIR"
cp "$PROF" "$PROFDIR/$UUID.mobileprovision"
echo "   installed $UUID.mobileprovision"

# Xcode 27's SwiftPM internalizes the @_cdecl exports of Tauri's Swift
# package; swift-rs promotes them back to global with rustup's
# llvm-objcopy, and without it only emits a build-script warning cargo
# hides. The failure then surfaces ten minutes later as "Undefined symbols:
# _log_stdout, _on_webview_created, _run_plugin_command". Say it here.
XCODE_MAJOR="$(xcodebuild -version | sed -n 's/^Xcode \([0-9]*\).*/\1/p')"
if [ "${XCODE_MAJOR:-0}" -ge 27 ]; then
    OBJCOPY="$(rustc --print sysroot)/lib/rustlib/$(uname -m | sed 's/arm64/aarch64/')-apple-darwin/bin/llvm-objcopy"
    [ -x "$OBJCOPY" ] || { echo "Xcode $XCODE_MAJOR needs llvm-objcopy: rustup component add llvm-tools"; exit 1; }
fi

# xcodegen is not preinstalled on a clean macOS runner; `tauri ios init`
# brew-installs it silently, which is a dependency worth making explicit.
command -v xcodegen >/dev/null || brew install xcodegen

cd "$ROOT/web/app"

# Clear the previous run's leavings BEFORE the project is generated, which
# is the only moment it helps:
#
#   Externals/  holds the staticlib per architecture AND configuration, and
#               xcodegen SCANS that directory, emitting one copy command per
#               file it finds. A `debug` libapp.a left by a simulator build
#               is therefore baked into the project alongside the release
#               one, and the build refuses:
#                 error: Multiple commands produce ... Kerotakis.app/libapp.a
#               Deleting the file after generation does not remove the
#               reference; it has to be gone before xcodegen looks.
#   build/      holds the archive, and must not survive a failed build, or
#               the export step would ship the PREVIOUS binary.
#   project.yml the generated project, and `tauri ios init` does NOT rewrite
#               one that already exists — it "respects" it. So a change to
#               bundle.iOS.minimumSystemVersion (or developmentTeam, or the
#               frameworks list) silently does not apply, and the build
#               keeps whatever the first init wrote. That is how an .ipa
#               came out at MinimumOSVersion 14.0 with 15.0 in the config.
#               The .xcodeproj goes with it, since it is generated from the
#               .yml. patch-privacy.py re-inserts its entry afterwards.
rm -rf "$GEN/Externals" "$GEN/build" "$GEN/project.yml" "$GEN"/*.xcodeproj

echo "== tauri ios init"
npx tauri ios init

echo "== our app icon into the asset catalogue"
# `tauri ios init` fills AppIcon.appiconset with Tauri's stock artwork, and
# gen/ is not tracked, so without this copy every build ships the generic
# Tauri icon (0.1.8 (8) did, while the build checks only that SOME icon existed). The file names are the ones `tauri icon`
# writes, which are the names the generated Contents.json references.
APPICON="$GEN/Assets.xcassets/AppIcon.appiconset"
[ -d "$APPICON" ] || { echo "no $APPICON after tauri ios init"; exit 1; }
for f in "$TAURI"/icons/ios/AppIcon-*.png; do
    name="$(basename "$f")"
    grep -q "\"$name\"" "$APPICON/Contents.json" \
        || { echo "Contents.json does not reference $name"; exit 1; }
    cp "$f" "$APPICON/$name"
done
for name in $(python3 -c 'import json,sys; print("\n".join(i["filename"] for i in json.load(open(sys.argv[1], encoding="utf-8"))["images"] if "filename" in i))' "$APPICON/Contents.json"); do
    cmp -s "$APPICON/$name" "$TAURI/icons/ios/$name" \
        || { echo "$name in the catalogue is not our committed icon"; exit 1; }
done
echo "   $(ls "$TAURI"/icons/ios/AppIcon-*.png | wc -l | tr -d ' ') icons copied and verified"

echo "== the privacy manifest"
python3 "$ROOT/tools/ios/patch-privacy.py"
(cd "$GEN" && xcodegen generate >/dev/null)

echo "== manual signing (last: a regenerate would discard this)"
python3 "$ROOT/tools/ios/patch-signing.py" "$TEAM_ID" "$PROFILE_NAME"

# xcodebuild creates its workspace arena under Xcode's DerivedData
# location, and if that location is unwritable the build fails before
# compiling anything ("Couldn't create workspace arena folder"). A
# `-derivedDataPath` passthrough does not help: `tauri ios build` drops it,
# exactly as it drops the `-authenticationKey*` flags. The one lever that
# does reach xcodebuild is Xcode's own preference, so borrow it and give it
# back. Only when the default really is broken — this is a workaround, not
# a policy.
DD="$HOME/Library/Developer/Xcode/DerivedData"
if ! ( : > "$DD/.kero-write-test" ) 2>/dev/null; then
    DERIVED="${IOS_DERIVED_DATA:-$GEN/DerivedData}"
    mkdir -p "$DERIVED"
    PREV="$(defaults read com.apple.dt.Xcode IDECustomDerivedDataLocation 2>/dev/null || echo __unset__)"
    restore_derived_data() {
        if [ "$PREV" = "__unset__" ]; then
            defaults delete com.apple.dt.Xcode IDECustomDerivedDataLocation 2>/dev/null || true
        else
            defaults write com.apple.dt.Xcode IDECustomDerivedDataLocation -string "$PREV"
        fi
    }
    trap restore_derived_data EXIT
    defaults write com.apple.dt.Xcode IDECustomDerivedDataLocation -string "$DERIVED"
    echo "== $DD is not writable; building into $DERIVED instead"
    echo "   (Xcode's DerivedData preference is restored when this exits)"
else
    rm -f "$DD/.kero-write-test"
fi

echo "== tauri ios build"
# Its own export step is expected to fail here, and that is not a problem
# worth working around any harder: Tauri generates an ExportOptions.plist
# without a `provisioningProfiles` mapping, which automatic signing does
# not need and manual signing cannot do without —
#   error: exportArchive "Kerotakis.app" requires a provisioning profile.
# The archive it produces first is perfectly good, so take that and export
# it below with options that name the profile. Same split the Xcode-project
# recipes use: archive and export are separate calls.
set +e
npx tauri ios build --export-method app-store-connect
set -e

ARCHIVE="$(find "$GEN/build" -maxdepth 1 -name '*.xcarchive' | head -1)"
[ -n "$ARCHIVE" ] || { echo "no .xcarchive under $GEN/build — the build itself failed"; exit 1; }
# An archive with no app inside is what a half-failed build leaves behind,
# and exporting it produces "Found no compatible export methods" three
# minutes later instead of saying so here.
[ -d "$ARCHIVE/Products/Applications" ] \
    || { echo "the archive has no Products/Applications — the build failed"; exit 1; }
echo "== archive: $ARCHIVE"

echo "== export (manual signing, profile named explicitly)"
EXPORT_DIR="$GEN/build/export"
rm -rf "$EXPORT_DIR"
cat > "$GEN/build/ExportOptions.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>method</key><string>app-store-connect</string>
    <key>destination</key><string>export</string>
    <key>teamID</key><string>$TEAM_ID</string>
    <key>signingStyle</key><string>manual</string>
    <key>signingCertificate</key><string>Apple Distribution</string>
    <key>provisioningProfiles</key>
    <dict>
        <key>$BUNDLE_ID</key><string>$PROFILE_NAME</string>
    </dict>
    <key>uploadSymbols</key><true/>
</dict>
</plist>
PLIST
# /usr/bin first, for rsync. `-exportArchive` shells out to it, and a
# Homebrew rsync ahead of Apple's openrsync makes the export die with a
# bare "error: exportArchive Copy failed" that reads exactly like a signing
# problem and is not one.
PATH="/usr/bin:$PATH" xcodebuild -exportArchive \
    -archivePath "$ARCHIVE" \
    -exportPath "$EXPORT_DIR" \
    -exportOptionsPlist "$GEN/build/ExportOptions.plist" \
    | tail -5

IPA="$(find "$EXPORT_DIR" -name '*.ipa' | head -1)"
[ -n "$IPA" ] || { echo "no .ipa produced under $EXPORT_DIR"; exit 1; }
echo "== produced $IPA ($(du -h "$IPA" | cut -f1))"

echo "== what got signed"
WORK="$(mktemp -d)"
unzip -q "$IPA" -d "$WORK"
APP="$(find "$WORK/Payload" -maxdepth 1 -name '*.app' | head -1)"
codesign --verify --deep --strict --verbose=2 "$APP"
codesign -dv --verbose=4 "$APP" 2>&1 | grep -E "Authority|Identifier|TeamIdentifier"
# "does not satisfy its designated Requirement" here means the upload will
# be rejected; stop rather than spend an altool round trip finding out.
codesign --verify -R="anchor apple generic" --verbose "$APP" 2>&1 | tail -2
[ -f "$APP/PrivacyInfo.xcprivacy" ] \
    || { echo "PrivacyInfo.xcprivacy is missing from the bundle ROOT"; exit 1; }
[ -f "$APP/embedded.mobileprovision" ] \
    || { echo "embedded.mobileprovision is missing"; exit 1; }
/usr/libexec/PlistBuddy -c "Print :ITSAppUsesNonExemptEncryption" "$APP/Info.plist"
/usr/libexec/PlistBuddy -c "Print :UIRequiredDeviceCapabilities" "$APP/Info.plist"
# iPadOS 27 traps at launch without the UIScene lifecycle (0.1.7 (7) was
# rejected for it). tao only adopts scenes when this key is true.
[ "$(/usr/libexec/PlistBuddy -c "Print :UIApplicationSceneManifest:UIApplicationSupportsMultipleScenes" "$APP/Info.plist" 2>/dev/null)" = "true" ] \
    || { echo "Info.plist has no UIApplicationSceneManifest with multiple scenes — tao stays on the legacy lifecycle and iPadOS 27 crashes on launch"; exit 1; }
PLIST_VERSION="$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APP/Info.plist")"
[ "$PLIST_VERSION" = "$VERSION" ] \
    || { echo "Info.plist says $PLIST_VERSION, tauri.conf.json says $VERSION"; exit 1; }
# THE ICON. This script asserted four Info.plist keys and nothing about
# the artwork, so a bundle with no icon — or with Xcode's placeholder —
# uploaded cleanly and only showed itself in the store, where it cannot
# be fixed without another build and another review.
#
# Two facts, because they fail differently. `CFBundleIcons` missing means
# the asset catalogue was never wired into the target; the catalogue
# present but empty means `actool` ran and found nothing to compile.
/usr/libexec/PlistBuddy -c "Print :CFBundleIcons:CFBundlePrimaryIcon:CFBundleIconName" \
    "$APP/Info.plist" >/dev/null 2>&1 \
    || { echo "Info.plist names no app icon — the asset catalogue is not in the target"; exit 1; }
[ -f "$APP/Assets.car" ] \
    || { echo "Assets.car is missing — actool compiled no asset catalogue"; exit 1; }
# `actool` also writes the loose PNGs the springboard falls back to, and
# their absence is the shape a wrong-icon report actually takes.
ls "$APP"/AppIcon*.png >/dev/null 2>&1 \
    || { echo "no AppIcon*.png in the bundle — the icon set did not compile"; exit 1; }
echo "   icon: $(/usr/libexec/PlistBuddy -c "Print :CFBundleIcons:CFBundlePrimaryIcon:CFBundleIconName" "$APP/Info.plist"), $(ls "$APP"/AppIcon*.png | wc -l | tr -d ' ') loose PNG(s), Assets.car $(stat -f%z "$APP/Assets.car" 2>/dev/null || stat -c%s "$APP/Assets.car") bytes"

# ITMS-90068 is a WARNING on upload, so a build below the floor ships
# silently. Assert it here, where it is an error.
MIN_OS="$(/usr/libexec/PlistBuddy -c "Print :MinimumOSVersion" "$APP/Info.plist")"
echo "   MinimumOSVersion $MIN_OS"
[ "${MIN_OS%%.*}" -ge 15 ] \
    || { echo "MinimumOSVersion $MIN_OS is below 15.0 — Apple's ITMS-90068 floor"; exit 1; }
rm -rf "$WORK"

if [ "$UPLOAD" = 0 ]; then
    echo
    echo "OK (not uploaded): $IPA"
    exit 0
fi

# Everything altool needs is read back out of the artifact by upload.py —
# passing a version the bundle does not carry is a 409, and altool exits 0
# when an upload fails, so the exit code alone cannot be trusted.
python3 "$ROOT/tools/asc/upload.py" "$IPA"
