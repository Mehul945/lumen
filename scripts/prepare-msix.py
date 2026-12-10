#!/usr/bin/env python3
"""Stage the Windows desktop executable and a validated MSIX manifest."""
import argparse
from pathlib import Path
import re
import shutil
import tomllib
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
FOUNDATION = 'http://schemas.microsoft.com/appx/manifest/foundation/windows10'
UAP = 'http://schemas.microsoft.com/appx/manifest/uap/windows10'
RESCAP = 'http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities'


def stage(binary, output, publisher, identity):
    if not publisher.startswith('CN='):
        raise ValueError('Publisher must be a certificate subject starting with CN=')
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9.-]{2,49}', identity):
        raise ValueError('Identity must be 3–50 alphanumeric, dot or hyphen characters')
    with binary.open('rb') as handle:
        if handle.read(2) != b'MZ':
            raise ValueError('Expected a Windows PE executable')
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('MSIX packaging requires a numeric major.minor.patch version')
    parts = [int(p) for p in version.split('.')] + [0]
    if any(p > 65535 for p in parts):
        raise ValueError('MSIX version components must fit in 16 bits')
    output.mkdir(parents=True, exist_ok=False)
    shutil.copyfile(binary, output / 'lumen.exe')
    for name in ['LICENSE', 'THIRD_PARTY_NOTICES.txt', 'README.md', 'PACKAGING.md']:
        shutil.copyfile(ROOT / name, output / name)
    shutil.copytree(ROOT / 'packaging/assets', output / 'Assets')
    ET.register_namespace('', FOUNDATION)
    ET.register_namespace('uap', UAP)
    ET.register_namespace('rescap', RESCAP)
    def node(parent, name, attrs=None, text=None, namespace=FOUNDATION):
        element = ET.SubElement(parent, f'{{{namespace}}}{name}', attrs or {})
        element.text = text
        return element
    package = ET.Element(f'{{{FOUNDATION}}}Package', {'IgnorableNamespaces': 'uap rescap'})
    node(package, 'Identity', {'Name': identity, 'Publisher': publisher, 'Version': '.'.join(map(str, parts)), 'ProcessorArchitecture': 'x64'})
    properties = node(package, 'Properties')
    node(properties, 'DisplayName', text='Lumen')
    node(properties, 'PublisherDisplayName', text='Lumen contributors')
    node(properties, 'Description', text='Local file and application search')
    node(properties, 'Logo', text=r'Assets\StoreLogo.png')
    resources = node(package, 'Resources')
    node(resources, 'Resource', {'Language': 'en-us'})
    dependencies = node(package, 'Dependencies')
    node(dependencies, 'TargetDeviceFamily', {'Name': 'Windows.Desktop', 'MinVersion': '10.0.19041.0', 'MaxVersionTested': '10.0.26100.0'})
    applications = node(package, 'Applications')
    application = node(applications, 'Application', {'Id': 'Lumen', 'Executable': 'lumen.exe', 'EntryPoint': 'Windows.FullTrustApplication'})
    node(application, 'VisualElements', {'DisplayName': 'Lumen', 'Description': 'Local file and application search', 'Square150x150Logo': r'Assets\Square150x150Logo.png', 'Square44x44Logo': r'Assets\Square44x44Logo.png', 'BackgroundColor': 'transparent'}, namespace=UAP)
    capabilities = node(package, 'Capabilities')
    node(capabilities, 'Capability', {'Name': 'runFullTrust'}, namespace=RESCAP)
    ET.indent(package)
    ET.ElementTree(package).write(output / 'AppxManifest.xml', encoding='utf-8', xml_declaration=True)
    return version


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--publisher', default='CN=LumenDevelopment')
    parser.add_argument('--identity', default='Lumen.Search')
    args = parser.parse_args()
    print(stage(args.binary.resolve(), args.output.resolve(), args.publisher, args.identity))
