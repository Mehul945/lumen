"""Manifest/staging checks independent of the Windows SDK."""
import importlib.util
from pathlib import Path
import struct
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location('prepare_msix', ROOT / 'scripts/prepare-msix.py')
MSIX = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MSIX)


class MsixStagingTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.binary = self.root / 'lumen.exe'
        self.binary.write_bytes(b'MZ' + bytes(64))

    def tearDown(self):
        self.temp.cleanup()

    def test_manifest_matches_staged_files_and_escapes_subject(self):
        output = self.root / 'stage'
        subject = 'CN=Lumen & Test'
        version = MSIX.stage(self.binary, output, subject, 'Lumen.Search')
        tree = ET.parse(output / 'AppxManifest.xml')
        ns = {'f': MSIX.FOUNDATION, 'uap': MSIX.UAP, 'r': MSIX.RESCAP}
        identity = tree.find('f:Identity', ns)
        self.assertEqual(identity.attrib['Publisher'], subject)
        self.assertEqual(identity.attrib['Version'], version + '.0')
        self.assertEqual(identity.attrib['ProcessorArchitecture'], 'x64')
        app = tree.find('f:Applications/f:Application', ns)
        self.assertEqual(app.attrib['EntryPoint'], 'Windows.FullTrustApplication')
        self.assertEqual((output / app.attrib['Executable']).read_bytes(), self.binary.read_bytes())
        visual = app.find('uap:VisualElements', ns)
        for field, size in [('Square44x44Logo', 44), ('Square150x150Logo', 150)]:
            logo = output / visual.attrib[field].replace('\\', '/')
            data = logo.read_bytes()
            self.assertEqual(data[:8], b'\x89PNG\r\n\x1a\n')
            self.assertEqual(struct.unpack('>II', data[16:24]), (size, size))
        store = tree.find('f:Properties/f:Logo', ns).text
        self.assertTrue((output / store.replace('\\', '/')).is_file())
        self.assertEqual(tree.find('f:Capabilities/r:Capability', ns).attrib['Name'], 'runFullTrust')
        self.assertTrue((output / 'THIRD_PARTY_NOTICES.txt').is_file())
        self.assertFalse(any(p.suffix.lower() in ['.pfx', '.pem', '.key'] for p in output.rglob('*')))

    def test_staging_refuses_to_overwrite_an_existing_directory(self):
        output = self.root / 'stage'
        output.mkdir()
        (output / 'keep.txt').write_text('keep')
        with self.assertRaises(FileExistsError):
            MSIX.stage(self.binary, output, 'CN=Test', 'Lumen.Search')
        self.assertEqual((output / 'keep.txt').read_text(), 'keep')

    def test_invalid_inputs_fail_before_staging(self):
        for publisher, identity in [('invalid', 'Lumen.Search'), ('CN=Test', '../bad')]:
            with self.assertRaises(ValueError):
                MSIX.stage(self.binary, self.root / 'stage', publisher, identity)
        self.binary.write_bytes(b'ELF')
        with self.assertRaises(ValueError):
            MSIX.stage(self.binary, self.root / 'stage', 'CN=Test', 'Lumen.Search')
        self.assertFalse((self.root / 'stage').exists())


if __name__ == '__main__':
    unittest.main()
