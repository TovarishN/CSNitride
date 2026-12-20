"""Builds both extensions without training and looks inside them.

Needs npm, the .NET 11 SDK, and Rust's wasm32-wasip2 target.
"""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts'))
from build_extensions import platform  # noqa: E402


class ExtensionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory(prefix='C# extensions ')
        run = subprocess.run([sys.executable, ROOT / 'scripts/build_extensions.py', '--no-pgo', '--out', cls.folder.name],
                             stdout=subprocess.PIPE, text=True, check=True)
        cls.vsix, cls.zed = map(Path, run.stdout.splitlines()[-2:])
        cls.archive = zipfile.ZipFile(cls.vsix)
        cls.package = json.loads(cls.archive.read('extension/package.json'))
        cls.version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']

    @classmethod
    def tearDownClass(cls):
        cls.archive.close()
        cls.folder.cleanup()

    def test_one_server_for_this_platform(self):
        names = self.archive.namelist()
        program = 'csnitride.exe' if platform().startswith('win32') else 'csnitride'
        native = [n for n in names if n.startswith('extension/server/') and not n.startswith('extension/server/roslyn/')]
        self.assertEqual(native, [f'extension/server/{program}'])
        managed = [name for name in names if name.startswith('extension/server/roslyn/') and name.endswith('.dll')]
        self.assertEqual(managed, ['extension/server/roslyn/CSNitride.Roslyn.dll'])
        self.assertIn('extension/server/roslyn/CSNitride.targets', names)
        self.assertEqual([n for n in names if n.endswith('.wasm')], [])
        self.assertEqual(self.vsix.name, f'csnitride-{platform()}-{self.version}.vsix')

    def test_versions_and_file_types(self):
        self.assertEqual(self.package['version'], self.version)
        language, = self.package['contributes']['languages']
        self.assertEqual(language['id'], 'csharp')
        profiles = set(json.loads((ROOT / 'languages/csharp/provenance.json').read_text())['profiles'])
        self.assertEqual(len(profiles), 20)
        setting = self.package['contributes']['configuration']['properties']['csnitride.languageVersion']
        self.assertEqual(setting['default'], 'CSharp14')
        self.assertEqual(set(setting['enum']), profiles)
        self.assertEqual(set(language['extensions']), {'.cs', *('.' + p.lower() for p in profiles)})

    def test_the_zed_extension(self):
        manifest = tomllib.loads((self.zed / 'extension.toml').read_text())
        self.assertEqual(manifest['version'], self.version)
        self.assertEqual(manifest['language_servers']['csnitride']['languages'], ['C# (Nitride)', 'CSharp', 'Nitride Grammar', 'Nitride Project'])
        self.assertEqual(len(manifest['grammars']['c_sharp']['rev']), 40)
        language, = (self.zed / 'languages').iterdir()
        self.assertIn('cs', tomllib.loads((language / 'config.toml').read_text())['path_suffixes'])
        self.assertTrue((language / 'highlights.scm').is_file())
        self.assertIn('Apache License', (self.zed / 'LICENSE').read_text())


if __name__ == '__main__':
    unittest.main()
