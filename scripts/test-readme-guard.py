#!/usr/bin/env python3
"""Tests for the README marker parser, including arbitrary user content."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("guard", Path(__file__).with_name("check-readme-notes.py"))
guard = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guard)


class GuardTests(unittest.TestCase):
    def test_exact_bytes(self):
        region = guard.BEGIN + b"\n\n  user note\r\n\t\n" + guard.END
        self.assertEqual(guard.block(b"# Title\n" + region + b"\nother text"), region)
        self.assertNotEqual(guard.block(region), guard.block(region.replace(b"user note", b"user notes")))

    def test_invalid_markers(self):
        for data in (b"", guard.BEGIN, guard.END + guard.BEGIN, guard.BEGIN * 2 + guard.END):
            with self.assertRaises(ValueError):
                guard.block(data)


if __name__ == "__main__":
    unittest.main()
