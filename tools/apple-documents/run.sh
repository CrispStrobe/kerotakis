#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 3 || ($1 != ios && $1 != macos) || ! -d $2 ]]; then
  echo 'Usage: tools/apple-documents/run.sh ios|macos /absolute/Kerotakis.app simulator-UDID|macOS' >&2
  exit 2
fi
platform=$1
app=$(cd "$2" && pwd)
target=$3
source_dir=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/kerotakis-document-tests.XXXXXX")
cp -R "$source_dir/Host" "$source_dir/Tests" "$source_dir/project.yml" "$work/"
(cd "$work" && xcodegen generate)
if [[ $platform == ios ]]; then
  xcrun simctl bootstatus "$target" -b
  xcrun simctl install "$target" "$app"
  destination="platform=iOS Simulator,id=$target"
  scheme=DocumentFixtures
else
  destination='platform=macOS'
  scheme=MacDocumentFixtures
  # The host opens the exact application supplied here through Launch Services.
  /usr/libexec/PlistBuddy -c "Add :RegressionAppPath string $app" "$work/MacFixtureInfo.plist"
  /usr/libexec/PlistBuddy -c "Set :RegressionAppPath $app" "$work/MacTestInfo.plist"
fi
printf 'XCTest results: %s/Documents.xcresult\n' "$work"
xcodebuild -project "$work/KerotakisFilesValidation.xcodeproj" -scheme "$scheme" \
  -destination "$destination" -parallel-testing-enabled NO -jobs 2 \
  -derivedDataPath "$work/DerivedData" -resultBundlePath "$work/Documents.xcresult" \
  CODE_SIGNING_ALLOWED=NO test
