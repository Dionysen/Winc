# Building and releasing your own winc

This fork publishes its own builds and its own update channel. It does not touch the upstream
`winc.si` channel, and builds made here are not updated by upstream — the update signing key is
baked into every binary, so each install follows the channel of the build it came from.

Everything below is already wired up on this branch. It differs from upstream in five places:

| Place | Change |
| --- | --- |
| `.github/workflows/release-tag.yml` | Manual only (`workflow_dispatch`), any branch; the "official repository" guard is gone |
| `.github/workflows/release.yml` | The same guard is gone from the dispatch and prepare jobs |
| `release/common/config.mjs` | `channelBase` is this repository's Pages site, overridable with `WINC_CHANNEL_BASE`; bundle identifier is `com.dionysen.winc` |
| `xtask/src/dmg.rs` | `BUNDLE_ID` / `PROJECT_TYPE` match it, so this build installs beside the official app |
| `crates/winc-app/src/release_notes.rs` | Release notes come from this channel; "download" links point at this repository's releases |

`.github/workflows/appcast-pages.yml` is new: it publishes a release's assets to the `gh-pages`
branch, which is what the app reads.

## One-time setup

### 1. Enable Actions and Pages

- **Settings → Actions → General**: allow workflows (a fork has them disabled).
- **Settings → Pages**: source *Deploy from a branch*, branch **`gh-pages`**, folder **`/`**.
  The branch does not exist yet; the first publication creates it.
- If the repository is not named `Winc` under an account named `Dionysen`, either edit
  `CHANNEL_BASE` in `release/common/config.mjs` or set `WINC_CHANNEL_BASE` for the build (for
  example in `env:` of the three `release-*.yml` workflows). The Pages URL must match exactly, and
  the site must serve `<base>/appcast-<platform>.xml`.

### 2. Generate the update key

The key signs every appcast and every package. Keep it for the life of your channel: an installed
build only accepts updates signed by the public half that was compiled into it.

```bash
cargo xtask sparkle                                   # downloads Sparkle 2.10.1, prints its bin/
<bin>/generate_keys --account com.dionysen.winc
<bin>/generate_keys --account com.dionysen.winc -x my-seed.txt
```

Put the **contents of `my-seed.txt`** in a secret named `WINC_UPDATE_PRIVATE_KEY`. Do not commit it.

### 3. Add the secret

**Settings → Environments → `release` → Secrets** (the workflows declare this environment; GitHub
creates it on the first run, and you can add an approval rule to it):

| Secret | Required | Notes |
| --- | --- | --- |
| `WINC_UPDATE_PRIVATE_KEY` | yes | the exported Sparkle seed |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD` | no | without them the macOS build is ad-hoc signed: users have to right-click → *Open* the first time |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | no | without them the installers are unsigned and SmartScreen warns |

The `SIGN_AND_NOTARIZE_*` secrets are for upstream's external signing service; leave them unset.

Nothing else is needed. `WINC_UPDATE_CHANNELS` and `WINC_UPDATE_PUBLIC_KEY` are derived from the key
by `release/common/config.mjs`, and `WINC_REMOTE_SERVERS` is recorded from the built remote servers.

## Releasing

```bash
# 1. Pick a version and write it to the only place a version lives.
echo 0.2.992-mine.1 > VERSION
git commit -am "release: 0.2.992-mine.1"
git push

# 2. Actions → Release Tag → Run workflow (on the branch you just pushed).
#    It tags v0.2.992-mine.1 and starts Release.

# 3. Wait for Release: six platform builds, one draft GitHub Release.

# 4. Review the draft and publish it.

# 5. Publish update channel runs by itself when the release is published:
#    it copies the appcasts, packages and remote servers to gh-pages.
```

A version containing `-` goes to the **beta** channel (`<base>/beta`), a plain `X.Y.Z` to the stable
one (`<base>`). Keeping the `-mine.N` suffix is the safe default: it never collides with an upstream
version number and never sorts above upstream's releases.

Version limits that the packaging enforces: MSI `major ≤ 255`, `minor ≤ 255`, `patch ≤ 65535`, and
the prerelease number becomes the MSI revision (`0.2.992-mine.7` → `0.2.992.7`, at most 65535).

## Verifying a channel

```bash
version=0.2.992-mine.1
base=https://dionysen.github.io/Winc/beta

curl -fsS "$base/appcast-linux.xml" | head -20     # items with sparkle:edSignature
curl -fsSI "$base/Winc-$version-linux-x64.AppImage" | head -1
curl -fsS https://dionysen.github.io/Winc/notes/en.md | head -5
```

End to end: install a build from an earlier release, let the app check for updates, and confirm it
offers the new version. macOS offers it in the update window, Linux AppImage installs it, Windows
NSIS/MSI installers install it; `.deb`, `.rpm`, the Arch package and the portable zip only notify,
and their button opens this repository's releases page.

## What the channel site holds

```
gh-pages/
├── index.html                     landing page (lists the feeds)
├── notes/en.md, zh-cn.md          written from `git log` between the previous tag and this one
└── beta/  (stable releases: no subdirectory)
    ├── appcast-macos-arm64.xml, appcast-macos-x86_64.xml
    ├── appcast-linux.xml, appcast-linux-arm64.xml
    ├── appcast-windows.xml, appcast-windows-arm64.xml
    ├── Winc-<version>-*.dmg, *.AppImage, *-setup.exe, *.msi
    ├── SHA256SUMS
    └── winc-server-<version>-<system>   (every version, kept forever)
```

`.deb`, `.rpm`, the Arch package and the portable zip are downloadable from the GitHub Release only —
the appcasts never list them because they cannot update themselves.

Remote servers of every version stay on the site on purpose: an installed version downloads its own
servers the first time it connects to a new kind of SSH host. Packages of older versions are pruned
to the last `KEEP_VERSIONS` (5) to stay under the 1 GB Pages limit; raise it or drop the step if you
publish elsewhere.

## Notes and caveats

- **Two installs side by side.** The bundle identifier differs from upstream's, so the macOS app,
  its preferences and the "open with" entry do not collide. On Windows the MSI keeps upstream's
  `UpgradeCode`; if you want both products installed on one machine, give
  `release/windows/installer.wxs` your own UUID.
- **Signing.** `SIGNING_MODE=adhoc` is the default and is what you get without certificates. Adding
  a Developer ID later means re-signing new builds only; existing installs keep updating as long as
  the update key stays the same.
- **The Arch repository workflow stays inert**: `release-arch-repo.yml` still carries the
  `DEEIX-AI/Winc` guard, because an Arch repo needs a signing key and a host of its own.
- **Costs.** For a public repository, these runners are free. For a private one, the macOS runners
  bill at ten times the minute rate — release from `dev` only when you have something to ship.
- **Do not send these workflow edits upstream.** Removing the repository guards is correct only in
  your fork.
