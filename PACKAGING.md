# Packaging: the PWA, the Mac app, the iPhone app

Current integration state and ordered next work: [STATUS](docs/STATUS.md).
Dated historical entries retain their original evidence scope.

One UI (`web/app`), three shipped products. The bench is the same Svelte
app in all three; only the transport under `EngineHost` differs, which is
the whole point of PROTOCOL.md:

| Product | Engine | Where it comes from |
|---|---|---|
| **PWA** | `kerotakis-wasm` + IPhreeqc in a module worker | `tools/build-web.sh`, served statically |
| **macOS app** | IPhreeqc linked natively, in-process | `tools/build-macos-appstore.sh` |
| **iOS app** | the same native engine | `tools/build-ios-appstore.sh` |

The UI cannot tell them apart. Neither should a reader of this file: a
behaviour that differs between two of them is a bug in one of them.

---

## The PWA

`tools/build-web.sh` produces the whole payload. Its layout matters, because
every URL in the manifest and the service worker is relative to where it
lands:

```
/                      the console page (index.html) + the engine payload
/app/                  the bench (web/app, content-hashed by Vite)
/manifest.webmanifest  ONE manifest, shared, scoped to the payload root
/sw.js                 ONE worker, scope "/", precaching both documents
/privacy.html          required by the App Store and by external TestFlight
```

Deployed at `crispstrobe.github.io/kerotakis/` — a **subpath**, which is why
`tools/test-pwa.mjs` serves it from one too. A payload served at the root
hides every relative-URL defect in the manifest.

Three things about it are easy to get wrong and were:

- **The bench must register the worker itself.** Only the console page ever
  did, so opening `/app/` — the URL the README advertises — installed
  nothing at all unless you happened to visit the console first.
  `web/app/src/lib/pwa.svelte.ts` is the bench's half; it resolves the
  worker through `resolvePayloadBase()`, the same function that finds the
  engine, so the two can never disagree about where the payload root is.
- **Vite will content-hash a private copy of anything the HTML links.** A
  `<link rel="manifest" href="../manifest.webmanifest">` left in
  `web/app/index.html` becomes `app/assets/manifest-<hash>.webmanifest`, and
  a manifest served from `app/assets/` scopes the installed app to
  `app/assets/`. `vite.config.ts` injects those tags after the asset pass
  instead.
- **A directory URL is not a cached URL.** `app/index.html` is precached;
  `app/` is not. Offline navigation to `/app/` only works because the worker
  falls back to the document that owns the path.

`node tools/test-pwa.mjs <payload>` asserts all of this against a real
headless Chrome over the DevTools protocol — scope, resolved `start_url`,
every icon's HTTP status, the precache contents, and three offline
navigations. It runs in CI's `demo` job. No dependencies: Node's global
`WebSocket` speaks CDP.

---

## Icons

One vector mark, four masters, because each destination masks it
differently. `tools/gen-icons.py` draws the masters; `tools/gen-app-icons.sh`
runs that, expands with `tauri icon`, and then fixes the two outputs Tauri
gets wrong for Apple:

| Master | For | Why it is its own file |
|---|---|---|
| `master-full-bleed.svg` | iOS, Android, the App Store marketing icon | the OS masks it; a rounded or inset source survives as a dark ring |
| `master-macos.svg` | the `.icns` | macOS applies **no** mask, so the squircle has to *be* the artwork, on a transparent margin |
| `master-maskable.svg` | the PWA `purpose: maskable` icon | Android may crop to a circle, so the mark fits the inner-80% safe zone |
| `master-rounded.svg` | favicon, PWA `purpose: any` | nothing masks these and a bare square would be the odd one out |

The squircle is a sampled superellipse, not an `rx` rounded rect: its corner
profile matches a real macOS system icon to within 1–2% at every depth,
where a circular-arc corner visibly does not.

Two channel rules pull in opposite directions and both are enforced in
`gen-icons.py`: `tauri::generate_context!` panics with *"icon … is not
RGBA"* on a channel-less PNG, and Apple **rejects** an alpha channel in the
1024 marketing icon. Hence `icons/icon.png` (RGBA, for Tauri) and
`icons/appstore-1024.png` (RGB, for upload) from the same master, and the
iOS asset set flattened after `tauri icon` writes it.

`python3 tools/gen-icons.py --check` proves the committed PNGs still match
their source.

---

## The desktop and mobile shell

`web/app/src-tauri` is deliberately outside the cargo workspace so a
kerotakis build never needs the platform webview toolchains. It carries its
own empty `[workspace]` table, which is what lets it build from a git
worktree under `.claude/worktrees/` — the root manifest's `exclude` is
relative to the root and does not match that path.

**The shell is a library with a thin binary on top**, and that is not
stylistic. iOS never links a Rust binary: cargo emits `libapp.a`, Xcode
does the final link, and the generated `main.mm` calls `ffi::start_app()`
— the extern `"C"` symbol `tauri::mobile_entry_point` writes from the
annotated `run()`. A crate with only a `main.rs` fails with *"no library
targets found"* at the "Build Rust Code" phase, long after everything else
has already succeeded. The library target must be named `app`, because the
generated project links `libapp.a` by that exact name.

**The shell bundles its own payload.** The bench fetches its lessons and the
codex from `resolvePayloadBase()`; on the web that is one directory up, and
in a Tauri shell there is no directory up, so `tools/build-shell-payload.sh`
assembles `web/app/public/engine/` and Vite copies it into `dist/`. It runs
from `beforeBuildCommand`, not as a step to remember, because forgetting it
ships an app with an empty lesson picker and no experiment catalog — which
looks like a design choice rather than a missing directory.

### macOS

```console
$ tools/build-macos-appstore.sh --no-upload     # build, sign, wrap, stop
$ ASC_APP_ID=<numeric app id> tools/build-macos-appstore.sh
```

Mac App Store submission has two artifacts and two identities, which is why
this is a script and not one `tauri build`:

- the **`.app`**, signed `Apple Distribution: …`, sandboxed, with the App
  Store provisioning profile embedded (`bundle.macOS.files`) so the identity
  entitlements it claims are ones it may claim;
- the **`.pkg`**, a `productbuild` wrapper signed with the separate
  `3rd Party Mac Developer Installer: …` identity. `altool --type macos`
  uploads the `.pkg`, never the `.app`.

Entitlements are split for the same reason: `entitlements.plist` is the
sandbox, the open/save panel and printing; `entitlements.appstore.plist`
adds `com.apple.application-identifier` and `com.apple.developer.team-identifier`,
which Xcode injects on its own and Tauri does not. A build signed with
anything but the matching profile is rejected for naming an identifier it
cannot claim, so those two keys must not be in the base file.

### 🚨 A sandboxed WKWebView renders nothing without `network.client`

The app makes no network requests, so the first cut of `entitlements.plist`
declared no network entitlement — and shipped **a black window**. It
launched, opened a window titled Kerotakis, kept a live
`com.apple.WebKit.WebContent` process, and answered Tauri's own
`asset_resolver` correctly for `/index.html`, the hashed JS and CSS, and
every lesson. It just never ran a line of the frontend: an IPC tripwire on
`engine_request` saw zero calls where an unsandboxed build saw `hello`,
`scene`, `species`, `grammar`.

macOS routes everything a WKWebView loads through WebKit's networking
process, **including a custom scheme served out of the binary**, and inside
the App Sandbox that process needs `com.apple.security.network.client` to
load anything at all. The entitlement is not about what the app talks to.
Nothing is logged when it is missing.

Two measurement mistakes made this take far longer than it should have, and
both are worth avoiding:

- Counting live `WebContent` processes to decide whether the webview works.
  There is one in every variant, including the broken ones — a live
  WebContent process is not a rendered page.
- Comparing a *bright-pixel* percentage against a guessed threshold. This
  is a dark UI: a fully rendered bench is only 2.5% above mid-brightness,
  so "2.49% painted" looked blank next to a threshold of 3%. Calibrate
  against a capture known to be good — the fixed build matches it exactly.

`tools/run-macos-local.sh` exists so this is caught before an upload rather
than after one.

The build is universal. An Apple-Silicon-only macOS build simply cannot be
installed on an Intel Mac and the store gives no warning about it.

> Comments in an entitlements file must not contain a literal `--` anywhere,
> not even mid-sentence. `codesign`'s AMFI parser enforces the XML rule that
> most tools ignore, and fails with a line number in a file it does not name.
> `plutil -lint` will not catch it.

### iOS

```console
$ tools/build-ios-appstore.sh --no-upload
$ ASC_APP_ID=<numeric app id> tools/build-ios-appstore.sh
```

Signing is **manual**, against the account's canonical Distribution
certificate and the `Kerotakis AppStore CI` profile. Automatic signing works
and is Tauri's documented recommendation, but on this account it is the
wrong trade twice: it manages iOS capability changes, and a capability change
invalidates *every* provisioning profile for the App ID; and it mints
certificates against a hard account-wide cap whose overflow Apple resolves by
revoking one that other apps depend on. Manual signing contacts Apple at
build time not at all.

Nothing in `tauri.conf.json` can express this. `bundle.iOS.developmentTeam`
does not reach the pbxproj, and the `IOS_CERTIFICATE` / `IOS_MOBILE_PROVISION`
environment variables only import a certificate into a temporary keychain.
A freshly generated project contains exactly one signing key
(`CODE_SIGN_IDENTITY = "iPhone Developer"`), so three of the four settings
have to be **inserted** — a sed-style replace matches nothing and reports
success. `tools/ios/patch-signing.py` does the insertion.

Order is enforced by the script and is not arbitrary:

```
tauri ios init
  -> patch-privacy.py + xcodegen generate     (regenerates the pbxproj)
  -> patch-signing.py                          (LAST; a regenerate discards it)
  -> tauri ios build --export-method app-store-connect
```

### `minimumSystemVersion` for iOS is 15.0, not lower

Anything below it earns **ITMS-90068** on upload:

> This app has a MinimumOSVersion of 14.0. Starting in Spring 2027, all iOS
> apps must have a MinimumOSVersion of 15.0 or later in order to be uploaded
> to App Store Connect or submitted for distribution.

It arrives as a *warning*, not an error — `altool` reports "No errors, 1
warnings" and the upload succeeds — so it is easy to ship past. Tauri's own
default is 13.0, which is below the floor, so this has to be set explicitly.

### The iOS webview does not fill the screen, and its insets are zero

Measured on an iPhone 16 Pro simulator by printing the values on screen and
photographing them, because reading a layout off a screenshot is guesswork:

```
inset T 0px   B 0px   L 0px   R 0px
innerH 778    clientH 778     visualViewport.h 778     screen.h 874
#app  h 778   top 0
```

Two things follow, and the first contradicts the obvious guess:

- **`env(safe-area-inset-*)` is 0 on every side.** The safe-area padding in
  `app.css` is therefore *inert* in the packaged iOS app — it is not being
  double-counted, and it is not the cause of anything. It stays because it
  is load-bearing for the installed PWA, where Safari does report real
  insets.
- **The webview is 778pt tall on an 874pt screen, anchored at y=0.** 874 −
  778 = 96pt, which is this device's top (62) plus bottom (34) safe area.
  So Tauri sizes the webview to the safe-area *height* but positions it at
  the top: content can sit under the status bar, and ~96pt at the bottom is
  outside the webview entirely. It reads as dead space below the tab bar,
  and is invisible in light mode only because the colour happens to match.

`IosConfig` exposes `template`, `frameworks`, `developmentTeam`,
`bundleVersion`, `minimumSystemVersion` and `infoPlist` — no layout knob —
so this is upstream behaviour, not something the app can configure away.
Worth revisiting on a Tauri upgrade; not worth a CSS hack that hardcodes
one device's inset.

---

`PrivacyInfo.xcprivacy` goes in `gen/apple/` **root**, not in
`gen/apple/<app>_iOS/`: that directory is scanned wholesale by the target's
`sources`, so a file placed there is emitted twice ("Multiple commands
produce …"). It must end up at the built bundle's root, and the script
asserts that it did.

---

## App Store Connect

`tools/asc/` drives everything Apple exposes. The `.p8` key is never in this
repository — `client.py` looks in `.appstoreconnect/`, then
`~/.appstoreconnect/private_keys/`, then `ASC_API_KEY_P8_BASE64`.

```console
$ python3 tools/asc/client.py GET '/v1/apps?limit=200'      # raw API
$ python3 tools/asc/fetch-profile.py "Kerotakis AppStore CI" out.mobileprovision
$ python3 tools/asc/testflight.py ios --internal-only       # internal, no review
$ python3 tools/asc/testflight.py ios                       # external + submit
$ python3 tools/asc/listing.py --dry-run                    # the store listing
$ python3 tools/asc/listing.py                              # both platforms
$ node tools/gen-appstore-screenshots.mjs <dir|url> shots/   # real renders
$ python3 tools/asc/screenshots.py shots/                    # upload them
```

`testflight.py` takes a build to beta; `listing.py` takes the APP to a
submittable state — description, keywords, URLs, promotional text,
copyright, categories, name/subtitle/privacy, review contact — from the
same `metadata.json`. Two things it knows that each cost a round trip to
learn: **categories live on `appInfos`**, not on the version, and only the
`appInfo` that is not yet live may be edited; and **a version localisation
is per PLATFORM**, so iOS and macOS need the same copy written twice.
Filling one and assuming the other is how a listing sits half-populated.

Screenshots do not need a Mac. `gen-appstore-screenshots.mjs` photographs
the deployed PWA in headless Chrome at Apple's exact sizes — the Tauri
app's UI *is* the web app, so they are real renders of the real solver
rather than mockups — and `screenshots.py` does Apple's four-step upload
(reserve → PUT to the presigned URL → PATCH with the MD5 → poll for
`UPLOAD_COMPLETE`). On Node 20 run the generator with
`--experimental-websocket`: the CDP client needs a global `WebSocket`, and
without it the browser-candidate loop reports the *next* candidate's error
instead of the real one.

All the store and beta copy lives in `tools/asc/metadata.json`, so it is
reviewable in a diff rather than typed into a web form once and forgotten.

`testflight.py` is idempotent and its order is forced by Apple:

1. **Export compliance.** A `VALID` build is *"not in an internally testable
   state"* until `usesNonExemptEncryption` is set. This is **not** an
   external-only requirement — adding a build to any group fails without it.
   `ITSAppUsesNonExemptEncryption=false` in `Info.plist` answers it at build
   time; the PATCH is the belt to that braces.
2. **Beta review contact.** PATCH-only, exists as soon as the app does, and
   rejects the entire request without `contactPhone`.
3. **Beta app localisation** — description, feedback email, and the privacy
   policy URL. Beta App Review reads these.
4. **What to test**, per build, per locale.
5. **Groups.** Internal needs no Apple review at all and is live within
   minutes. External needs Beta App Review (same-day-ish, unlike full App
   Store review) and gets a public join link for free, minted on creation.
6. **Submit** — and then **re-read the submission**, because a 201 is not
   proof: a build that fails Apple's re-validation has its submission
   silently rolled back, and `processingState: INVALID` has no reason
   exposed anywhere in the API. The cause is only in the email Apple sends
   the account holder and on the build row in TestFlight's web UI.

### The two steps no API key can do

Both need a browser, and an Admin-role key is refused for both. They are the
only manual steps in the whole pipeline.

**1. Create the app record.** `POST /v1/apps` answers, verbatim:

```
403 FORBIDDEN_ERROR
The resource 'apps' does not allow 'CREATE'.
Allowed operations are: GET_COLLECTION, GET_INSTANCE, UPDATE
```

At <https://appstoreconnect.apple.com/apps> → **+** → **New App**:

| Field | Value |
|---|---|
| Platforms | **macOS and iOS** (tick both; one record serves both) |
| Name | Kerotakis |
| Primary language | English (U.S.) |
| Bundle ID | `com.crispstrobe.kerotakis` — already registered |
| SKU | `KEROTAKIS-001` |
| User access | Full Access |

Everything after that is API-driven again.

**2. The App Privacy label.** App Store Connect → the app → **App Privacy**
→ *Data Not Collected*. One click, and it is the truthful answer: no
account, no analytics, no identifiers, no network.

---

## Continuous delivery

A version tag starts the release and App Store workflows. The release
workflow calls Android once. Manual dispatch builds artifacts for inspection,
even if the selected ref is a tag. Only pushing a release tag creates a
draft or uploads builds to App Store Connect.

| Workflow | Trigger | Produces |
|---|---|---|
| `ci.yml` | main push or PR | Required checks and the Pages deployment on main |
| `release.yml` | `v*` tag push or dispatch | Desktop builds. A tag push also collects Android and creates the draft |
| `appstore.yml` | `v*` tag push or dispatch | Signed `.pkg` and `.ipa`. Tag pushes upload them to Apple |
| `android.yml` | Called by Release or dispatched manually | APK and, when signed, AAB. Release requires signing |

The Android job verifies both signatures against the configured release
certificate and checks the APK version. `tools/stage_release.py` checks the
tag against the app version and requires the exact package list before
writing `SHA256SUMS`. Download the draft and run `sha256sum --check SHA256SUMS`
(or `shasum -a 256 -c SHA256SUMS`) before publishing. The seven downloads
are the universal DMG, AppImage, Debian package, Windows EXE and MSI,
and signed Android APK and AAB. App Store packages stay in the Apple run.

The Apple jobs use `tools/build-macos-appstore.sh` and
`tools/build-ios-appstore.sh`. After each upload, the job summary points
to the separate TestFlight and listing workflow. Confirm that Apple shows
VALID before assigning testers. A failed upload needs a status check
before retrying because Apple can consume the build number.

That default paid for itself on the first tag that ever ran `appstore.yml`
(2026-09-06 — every build before it was uploaded from a laptop). The dry
run passed on both platforms; the tag run then failed on the one step a
dry run does not reach:

```
Failed to load AuthKey file. (-43) The file 'AuthKey_XXX.p8' could not be
found in any of these locations: '~/private_keys', '~/.private_keys',
'~/.appstoreconnect/private_keys', …
```

`tools/asc/client.py` signs its own JWT and is happy with
`ASC_API_KEY_P8_BASE64`; **altool is not** — `--api-key` takes the key ID
and then hunts a FILE in four fixed directories. So the path worked on a
laptop, where the key sits in `~/.appstoreconnect/private_keys/`, and
could not work on a runner holding it only as a secret. `upload.py` now
writes it there for the duration and removes it in a `finally`. No build
number was consumed by the failure.

**Run the dispatch first on any repo whose tag path has never executed.**
The two are not the same code path, and only one of them can waste a build
number.

**No job is `continue-on-error`.** A mobile job carrying it reported green
for a month over a two-line link error (appstore.md). If a platform breaks,
these go red and name it.

`appstore.yml` also launches the built Mac app and checks it is not a blank
window, because a `.pkg` that renders nothing signs, validates and uploads
perfectly.

### Secrets

Nothing works from a fork: Actions secrets are not exposed to fork PRs,
which is the intended behaviour for a public repository.

| Secret | Used by | Where it comes from |
|---|---|---|
| `ASC_API_KEY_P8_BASE64` | appstore | `base64 -i AuthKey_<id>.p8` |
| `ASC_KEY_ID`, `ASC_ISSUER_ID`, `ASC_TEAM_ID` | appstore | account constants |
| `DIST_CERT_P12_BASE64`, `DIST_CERT_PASSWORD` | appstore | the canonical Distribution `.p12` — **never mint a new certificate**; Apple's cap is enforced by revoking one another app depends on |
| `IOS_PROFILE_BASE64` | appstore (iOS) | `profileContent` of `Kerotakis AppStore CI` |
| `MAC_PROFILE_BASE64` | appstore (macOS) | `profileContent` of `Kerotakis Mac App Store` |
| `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | android | `keytool -genkey -v -keystore kerotakis.jks -keyalg RSA -keysize 2048 -validity 10000 -alias kerotakis` |

The profiles are fetched from the API at build time when no secret is set,
so a machine with the `.p8` needs neither `*_PROFILE_BASE64`.

### What Android still needs

The workflow generates the project, cross-compiles IPhreeqc for all four
ABIs, asserts the manifest stays permissionless, and produces artifacts.
**Play upload is not automated**, and that is a decision rather than an
omission: the first release of an app has to be created in the Play Console
by hand, and automating later uploads needs a service-account JSON that
does not exist yet. Wiring it now would be a step that looks done.

## The screenshots go stale silently

`web/screenshot-wide.png` and `web/screenshot-narrow.png` feed Chrome's
install card, the README and the store listings. Nothing links them to the
UI they depict, so a redesign leaves them showing an app that can no
longer be opened — which is what happened between the first packaging pass
and I18N-2. Remake them from a built payload:

    ./tools/build-web.sh "$TMPDIR/site"
    mkdir -p "$TMPDIR/shots"
    node tools/gen-pwa-screenshots.mjs "$TMPDIR/site" web

The tool drives the real bench and refuses to write a frame where the
experiment did not run: it enters Sandbox (Story earns its reagents, so
`add AgNO3` is refused there and the beaker would be empty under a caption
about silver chloride), walks through the campus chooser, and fails if the
journal shows a refusal. Check the captions in the emitted manifest block
still describe what the images show — they are the part that quietly
becomes a lie.

## What a human still decides

Submitting for **full App Store review** is a product decision, not a build
step, and full review additionally wants screenshots (iPhone 6.9" and iPad
13"; the Simulator can produce real ones, no device needed). External
TestFlight needs neither.

## Check a published release

Run `python3 tools/release_dashboard.py v1.0.3 --out /tmp/kerotakis-delivery`
with Python 3.11 or newer and an authenticated GitHub CLI. Use the tag under
review and a fresh output directory. The read-only check writes an offline
`index.html` and `report.json`. A failed or unknown check returns a nonzero exit
status. Pages can follow a newer main while Vercel stays on the release.

The report compares GitHub’s package digests with the published checksum file.
Verify downloads locally with `shasum -a 256 -c SHA256SUMS`. The two Apple rows
check the actual upload steps in the tag run. Confirm processing separately in
App Store Connect before selecting builds for distribution.

### Verify the live bench offline

After deployment, run `node tools/test-live-offline.mjs` with Node 22 or
newer and Chromium. Set `CHROME_PATH` if needed. Pass `vercel` or `pages`
to check one site. By default the tool checks both in sequence, each in a
fresh profile. Save the JSON lines beside the delivery report to record the
cache version, WebAssembly size and SHA-256 for each successful check.

The browser connects through a temporary loopback proxy restricted to the
site. Once the service worker controls the page, the tool shuts the proxy
and its open connections, leaves the page and reopens `/app/`. It verifies
that the uncached REST client has become unreachable, validates the cached
module and creates a beaker in the offline bench. A failure returns a
nonzero exit code. This manual check leaves system network settings alone.
