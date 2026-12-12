import unittest,os,tempfile
from unittest.mock import patch
from pathlib import Path
class Mode(unittest.TestCase):
 def test_resume_restores_reserve(self):
  import ram_mode as m
  with tempfile.TemporaryDirectory() as d,patch.object(m,'PAUSE',Path(d)/'paused'),patch.dict(os.environ,SHOWDOWN_QWEN_PAUSED='1'),patch.object(m,'active',return_value=False) as active:
   self.assertEqual(m.reserve(12),12)
   m.PAUSE.touch();self.assertEqual(m.reserve(12),0)
   active.return_value=True;self.assertEqual(m.reserve(12),12)
   active.return_value=False;os.environ.pop('SHOWDOWN_QWEN_PAUSED');self.assertEqual(m.reserve(12),12)
