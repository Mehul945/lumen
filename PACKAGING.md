# Windows MSIX and Ubuntu packages

`.github/workflows/packages.yml` builds packages on pushes to main, version tags,
pull requests and manual Actions runs. Download the two artifacts from the run's
summary. It uploads build artifacts, without publishing a GitHub release.

The repository root must contain Cargo.toml and .github (upload the **contents**
of the source archive's lumen folder into your GitHub repository).

## Ubuntu 24.04 and newer, amd64

The workflow builds on Ubuntu 24.04, derives versioned shared-library dependencies
using dpkg-shlibdeps, builds the .deb and installs it on the runner as a smoke test.
The package installs /usr/bin/lumen, its desktop entry and icon, docs and notices.
No startup service or background autostart is installed.

```sh
cargo build --locked --release
python3 scripts/package-deb.py
sudo apt install ./dist/lumen_*_amd64.deb
```

The packaging script needs Python 3.11+, dpkg-dev and dpkg-deb. Build on the oldest
Ubuntu release you intend to support; an executable built on a newer distribution
may need newer libc/libstdc++ versions. The dependency list records those limits.

## Windows 10 version 2004 or newer, x64

The Windows runner builds natively with MSVC and a static C runtime, stages the
manifest and artwork, and runs Windows SDK MakeAppx with semantic validation.
The manifest uses full-trust desktop execution for local file/app access.

Without signing configuration, the artifact name ends in **-unsigned.msix**.
That is a package for signing; Windows will not normally install it until it has
been signed with a matching, trusted certificate. Developer Mode alone does not
make arbitrary unsigned desktop MSIX packages installable.

For signed packages, configure these repository settings:

| Setting | Value |
| --- | --- |
| Variable MSIX_PUBLISHER | Exact signing certificate subject, such as CN=YourPublisher |
| Variable MSIX_IDENTITY | Optional stable package name; defaults to Lumen.Search |
| Secret MSIX_CERTIFICATE_BASE64 | Base64-encoded signing PFX |
| Secret MSIX_CERTIFICATE_PASSWORD | PFX password |

The identity/publisher must stay stable for upgrades. The default unsigned
publisher is CN=LumenDevelopment; it does not represent a production identity.
Signing secrets are unavailable in fork pull requests, which build unsigned.
The workflow deletes its temporary PFX even on packaging failure. No certificate
or private key is included in build artifacts. Production distribution should use
your certificate/signing service and timestamp policy; the supplied script does
not add a timestamp. A self-signed certificate requires explicit trust on each
test machine. Do not install untrusted certificates merely to open a download.

Local packaging with the Windows SDK installed:

```powershell
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --locked --release
./scripts/package-msix.ps1
# With your signing certificate (publisher must match its subject):
./scripts/package-msix.ps1 -Publisher 'CN=YourPublisher' -CertificatePath ./signing.pfx -CertificatePassword $env:PFX_PASSWORD
Add-AppxPackage ./dist/lumen-0.3.3-x64.msix
```

Python staging and manifest/asset tests run on both platforms. MakeAppx and actual
MSIX installation require Windows; a Linux staging test does not validate Windows
deployment. This development environment cannot run GitHub-hosted jobs without a
linked destination repository. The workflow is included for your repository.


The Windows `cargo test` run also enumerates its actual registered app catalog and
checks icon extraction from a sample, without launching an app. That test is
Windows-only; successful cross-compilation on Linux cannot substitute for it.
