import unittest, importlib.util
class TestStaging(unittest.TestCase):
    def test_take_cannot_escape_workspace(self):
        self.assertIsNotNone(importlib.util.find_spec('generate'), 'missing take writer')
        import generate
        for s in ('../live','a/b','C:/tmp','..'):
            with self.assertRaises(ValueError): generate.take_name(s)
        self.assertEqual(generate.take_name('P3.line.1-A'),'P3.line.1-A')
if __name__=='__main__': unittest.main()
