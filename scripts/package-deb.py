#!/usr/bin/env python3
"""Build an Ubuntu amd64 package from an already built native ELF executable."""
import argparse
import gzip
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/release/lumen')
    parser.add_argument('--output', type=Path, default=ROOT / 'dist')
    parser.add_argument('--shlibs-file', type=Path, help='Explicit dpkg-shlibdeps override for minimal build environments; omitted in CI')
    args = parser.parse_args()
    binary = args.binary.resolve()
    with binary.open('rb') as handle:
        header = handle.read(20)
    if header[:5] != b'\x7fELF\x02' or header[18:20] != b'\x3e\x00':
        parser.error('binary must be a Linux x86_64 ELF executable')
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='lumen-deb-') as temp:
        stage = Path(temp) / 'lumen'
        executable = stage / 'usr/bin/lumen'
        executable.parent.mkdir(parents=True)
        shutil.copyfile(binary, executable)
        executable.chmod(0o755)
        desktop = stage / 'usr/share/applications/lumen.desktop'
        desktop.parent.mkdir(parents=True)
        shutil.copyfile(ROOT / 'packaging/lumen.desktop', desktop)
        icon = stage / 'usr/share/icons/hicolor/256x256/apps/lumen.png'
        icon.parent.mkdir(parents=True)
        shutil.copyfile(ROOT / 'packaging/assets/Lumen256.png', icon)
        docs = stage / 'usr/share/doc/lumen'
        docs.mkdir(parents=True)
        for name in ['README.md', 'PACKAGING.md', 'LICENSE', 'THIRD_PARTY_NOTICES.txt']:
            shutil.copyfile(ROOT / name, docs / name)
        (docs / 'copyright').write_text('Lumen source: MIT. Dependencies: see THIRD_PARTY_NOTICES.txt.\n' + (ROOT / 'LICENSE').read_text())
        (docs / 'changelog.gz').write_bytes(gzip.compress(f'lumen ({version}) stable; urgency=medium\n\n  * Launcher repaint, dismissal and installer packaging fixes.\n'.encode(), mtime=0))
        control = stage / 'DEBIAN'
        control.mkdir()
        # Derive the complete native dependency list from this binary's ELF NEEDED
        # records and the builder's dpkg shlibs/symbols data, including minimum ABI
        # versions. Build on ubuntu-24.04 for the published Ubuntu 24.04+ package.
        source = Path(temp) / 'debian'
        source.mkdir()
        (source / 'control').write_text('Source: lumen\nSection: utils\nPriority: optional\nMaintainer: Lumen contributors <noreply@example.invalid>\n\nPackage: lumen\nArchitecture: amd64\nDescription: Local file and application search\n')
        command = ['dpkg-shlibdeps', '-O', str(executable)]
        if args.shlibs_file:
            command.append('-L' + str(args.shlibs_file.resolve()))
        result = subprocess.check_output(command, cwd=temp, text=True)
        depends = next(line.removeprefix('shlibs:Depends=') for line in result.splitlines() if line.startswith('shlibs:Depends='))
        # Winit/font loading and xdg-open also use dlopen/subprocesses. Those do
        # not appear in ELF NEEDED records, so declare desktop runtime support.
        # libglib2.0-bin provides the gio command used to launch applications.
        desktop_dependencies = 'libx11-6, libx11-xcb1, libxcb1, libxcb-render0, libxcb-shm0, libxfixes3, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libwayland-egl1, libfontconfig1, fonts-dejavu-core, hicolor-icon-theme, xdg-utils, libglib2.0-bin'
        depends += ', ' + desktop_dependencies
        size = sum(p.stat().st_size for p in stage.rglob('*') if p.is_file()) // 1024 + 1
        (control / 'control').write_text(f'Package: lumen\nVersion: {version}\nArchitecture: amd64\nMaintainer: Lumen contributors <noreply@example.invalid>\nSection: utils\nPriority: optional\nDepends: {depends}\nInstalled-Size: {size}\nDescription: Fast local file and application search\n Native Rust search palette with automatic filename indexing, application\n launching, calculator and on-demand text clipboard access.\n')
        package = output / f'lumen_{version}_amd64.deb'
        subprocess.run(['dpkg-deb', '--root-owner-group', '--build', str(stage), str(package)], check=True)
        print(package)


if __name__ == '__main__':
    main()
