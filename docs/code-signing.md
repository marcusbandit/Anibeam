# Code signing on Windows

Windows releases are signed through [SignPath Foundation](https://signpath.org), which signs
open source projects for free (#1748). Unsigned installers get flagged by antivirus and
SmartScreen far more often.

SignPath Foundation signs only a project's own binaries, so the bundled
`qbittorrent-nox.exe` stays unsigned. It is the file antivirus most often quarantines; when
that happens, Downloads says so and tells the user how to restore it.

## What gets signed

`windows.yml` signs only when its caller passes `sign: true`, which `release.yml` does, and
only when the repository variable `SIGNPATH_ORGANIZATION_ID` is set. Nightly and pull request
builds stay unsigned, because every signing request waits for a person to approve it.

1. `bundle.sh` runs with `ANIBEAM_BUNDLE_STEP=folder` and builds `dist/Anibeam`.
2. `anibeam.exe` goes to SignPath (artifact configuration `exes`) and comes back signed into
   the folder. Its product name and version come from `apps/desktop/build.rs`, which SignPath
   checks before it signs.
3. `bundle.sh` runs with `ANIBEAM_BUNDLE_STEP=pack`, so the zip and the installer carry the
   signed `anibeam.exe`.
4. The installer goes to SignPath (artifact configuration `installer`) and replaces the
   unsigned one.

The artifact configurations are kept in
`apps/desktop/packaging/windows/signpath/` and have to match what is set up in SignPath.

## One-time setup

1. Apply at <https://signpath.org/apply> with this repository. The README's "Code signing
   policy" section is the policy the application asks for.
2. Once accepted, in SignPath: create the project `anibeam`, link it to the GitHub repository
   as a trusted build system, and add the artifact configurations `exes` and `installer`
   from the XML files above. The signing policy is `release-signing`.
3. Create a CI user in SignPath with submitter rights on the project and copy its API token.
4. In GitHub, add the secret `SIGNPATH_API_TOKEN` (the token) and the variable
   `SIGNPATH_ORGANIZATION_ID` (from SignPath's organization settings).
5. Run a release. The run stops at "Sign the exes" until the request is approved in SignPath,
   then again at "Sign the installer".

Until step 4 is done, releases build exactly as before, unsigned.
