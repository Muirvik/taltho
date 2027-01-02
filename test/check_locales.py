"""Regression tests for the offline UI catalog. Run with python3 test/check_locales.py."""
import json
from pathlib import Path
import runpy
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
CHECK = ROOT / "locales/check.py"


class LocaleChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.check = runpy.run_path(str(CHECK))
        cls.labels = cls.check["scan"]()
        cls.catalog = json.loads((ROOT / "locales/catalog.json").read_text())

    def test_bad_catalog(self):
        for source, invalid in [
            ("Settings", None),
            ("Save", ["Speichern", "Enregistrer"]),
            ("Role", ["", "Rôle", "Rol"]),
            ("Every {0} minutes", ["Alle Minuten", "Toutes les {0} minutes", "Cada {0} minutos"]),
            ("Save sudo password", ["Passwort speichern", "Enregistrer le mot de passe sudo", "Guardar contraseña de sudo"]),
            (" day", ["Tag", " jour", " día"]),
            ("Agent", ["Agent", "&quot;", "Agente"]),
            ("Connect this AI first under Menu > AI accounts.", ["A > B", "A > B", "A B"]),
        ]:
            with self.subTest(source=source):
                data = self.catalog.copy()
                if invalid is None:
                    del data[source]
                else:
                    data[source] = invalid
                with self.assertRaisesRegex(SystemExit, "Missing translations|Invalid translations"):
                    self.check["render"](self.labels, data)

    def test_windows_path_at_runtime(self):
        path = r"%USERPROFILE%\.local\bin"
        key = next(x for x in self.labels["desktop"] if "%USERPROFILE%" in x)
        self.assertIn(path, key)
        for value in self.catalog[key]:
            self.assertIn(path, value)

    def test_hardcoded_labels(self):
        for filename, code in [
            ("ios/Smidvi/Views/Control.swift", 'Button("Untranslated")'),
            ("web/src/test.rs", '<span aria-label="Untranslated">'),
            ("web/static/settings/temp.js", "button('Untranslated')"),
        ]:
            with self.subTest(filename=filename), tempfile.TemporaryDirectory() as tmp:
                check = runpy.run_path(str(CHECK))["check_literals"]
                check.__globals__["root"] = Path(tmp)
                path = Path(tmp) / filename
                path.parent.mkdir(parents=True)
                path.write_text(code)
                with self.assertRaisesRegex(SystemExit, "Untranslated label"):
                    check()


if __name__ == "__main__":
    unittest.main()
