#!/usr/bin/env python3
"""
Validation tests for Votex GitHub Pages landing site (docs/).
Checks organic-glass-bento-ui compliance, zero-emoji policy, and release links.
"""

import os
import re
import unittest

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
DOCS_DIR = os.path.join(REPO_ROOT, "docs")


class TestGitHubPagesSite(unittest.TestCase):
    def test_required_docs_files_exist(self):
        """Ensure docs/ landing page files and .nojekyll exist."""
        for name in ("index.html", "styles.css", "app.js", "favicon.svg", ".nojekyll"):
            path = os.path.join(DOCS_DIR, name)
            self.assertTrue(os.path.exists(path), f"Missing docs asset: {name}")

    def test_zero_unicode_emojis_in_docs(self):
        """HARD RULE: Ensure zero Unicode emojis exist anywhere in docs/."""
        emoji_pattern = re.compile(
            r"[\U0001F600-\U0001F64F"
            r"\U0001F300-\U0001F5FF"
            r"\U0001F680-\U0001F6FF"
            r"\U0001F1E0-\U0001F1FF"
            r"\U00002702-\U000027B0"
            r"\U0001F900-\U0001F9FF"
            r"\U0001FA00-\U0001FA6F"
            r"\U0001FA70-\U0001FAFF"
            r"]+",
            flags=re.UNICODE,
        )
        for root, _, files in os.walk(DOCS_DIR):
            for fname in files:
                fpath = os.path.join(root, fname)
                with open(fpath, "r", encoding="utf-8") as f:
                    content = f.read()
                matches = emoji_pattern.findall(content)
                self.assertEqual(len(matches), 0, f"Forbidden emojis in {fname}: {matches}")

    def test_design_system_and_release_links(self):
        """Verify organic-glass-bento-ui CSS tokens and valid download URLs."""
        with open(os.path.join(DOCS_DIR, "styles.css"), "r", encoding="utf-8") as f:
            css = f.read()
        for token in ("#06100c", "#4ade80", "#22c55e", "backdrop-filter", "background-size: 22px 22px"):
            self.assertIn(token, css.lower())

        with open(os.path.join(DOCS_DIR, "index.html"), "r", encoding="utf-8") as f:
            html = f.read()
        self.assertIn("https://github.com/Yabl1ch/Votex/releases/latest/download/votex.exe", html)
        self.assertIn("VLESS Reality Vision", html)
        self.assertIn("Hysteria 2", html)
        self.assertIn("SplitHTTP", html)
        self.assertIn("Shadowsocks-2022", html)


if __name__ == "__main__":
    unittest.main()
