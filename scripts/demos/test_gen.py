import ast
import pathlib
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gen  # noqa: E402


class GenTest(unittest.TestCase):
    def test_gen_does_not_import_the_xml_package(self):
        # gen.py only writes SVG text and never parses XML. Importing from
        # `xml` earns a security finding (XXE) for code that cannot parse.
        tree = ast.parse((HERE / "gen.py").read_text())
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                modules = [alias.name for alias in node.names]
            elif isinstance(node, ast.ImportFrom):
                modules = [node.module or ""]
            else:
                continue
            for module in modules:
                self.assertNotEqual(module.split(".")[0], "xml", module)

    def test_escape_covers_what_svg_text_needs(self):
        self.assertEqual(
            gen.escape("a & b <c> \"q\" 'x'"), "a &amp; b &lt;c&gt; \"q\" 'x'"
        )

    def test_escape_does_the_ampersand_first(self):
        self.assertEqual(gen.escape("&lt;"), "&amp;lt;")
