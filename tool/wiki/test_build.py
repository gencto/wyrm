#!/usr/bin/env python3
"""Tests of the wiki generator against a small fixture repository.

    python3 -m unittest tool/wiki/test_build.py

Each test writes a git repository with a few guides, spec parts, ADRs, an
excluded ADR that names a security finding, an excluded directory and a
figure, points the site generator at it and builds the wiki into a temporary
directory. Standard library only.
"""

from __future__ import annotations

import io
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build as wiki  # noqa: E402

COMMIT = "0123456789abcdef0123456789abcdef01234567"

FILES = {
    "README.md": """# WYRM

[![CI](https://github.com/gencto/wyrm/actions/workflows/ci.yml/badge.svg)](https://github.com/gencto/wyrm/actions)

WYRM is a broker with a node tree on top of Zenoh.

> Status: before 1.0.

![The overview](docs/img/overview.svg)

Read [Modbus](docs/modbus.md#data-types), the [docs](docs/), the
[decisions](docs/adr/), the [backlog](docs/backlog.md) and the
[client](crates/wyrm-client/src/lib.rs).

## WYRM Studio

Studio is the app.
""",
    "SECURITY.md": "# Security policy\n\nReport it privately.\n",
    "crates/wyrm-client/src/lib.rs": "// client\n",
    "links/official.json": """{"links": [
  {"id": "modbus", "title": "Modbus", "category": "Fieldbus",
   "summary": "Modbus TCP and RTU", "forms": {"builtin": {}, "wasm": {}}}
]}
""",
    "docs/README.md": """# WYRM documentation

The [broker](broker.md) and [Modbus](modbus.md).
""",
    "docs/broker.md": """# Broker reference

The broker.

## Gateway

The gateway. See [ADR 0004](adr/0004-driver-framework.md).
""",
    "docs/alarm.md": "# Alarms\n\nThe alarm link.\n",
    "docs/links.md": """# Links: install, run and package them

## 13. Trust and security

Who installs a link.
""",
    "docs/modbus.md": """# Modbus

The Modbus link, see the [broker](broker.md#gateway) and
[the threats](security/threats.md).

## Data types

![How a key is made](img/overview.svg)

*The caption of the figure.*

| Type | Words |
|---|---|
| `u16` | 1 |

The fix came from the security review X-1 last month.
Keys are in [spec 02](../spec/02-meta.md#keys) and the
[driver framework](adr/0004-driver-framework.md).

```text
[not a link](nowhere.md)
```
""",
    "docs/backlog.md": "# Backlog\n\nWork list.\n",
    "docs/rust-rules.md": "# Rust code rules\n\nRules.\n",
    "docs/security/threats.md": "# Threats\n\nPrivate.\n",
    "docs/superpowers/plans/plan.md": "# A plan\n\nPrivate.\n",
    "docs/img/overview.svg": "<svg xmlns='http://www.w3.org/2000/svg'/>\n",
    "docs/adr/0004-driver-framework.md": """# ADR 0004 — Driver framework

Status: accepted 2026-10-20

The framework. The keys are in [spec 02](../../spec/02-meta.md#keys);
the guide is [Modbus](../modbus.md).
""",
    "docs/adr/0037-studio.md": """# ADR 0037 — Studio

Status: proposed 2026-11-05

Studio.
""",
    "docs/adr/0031-security-review-2026-10-31.md": """# ADR 0031 — Security review

Status: accepted

| ID | Finding |
|---|---|
| X-1 | a weakness |
""",
    "spec/README.md": "# WYRM spec v0.2\n\nThe [key-space](01-keyspace.md).\n",
    "spec/01-keyspace.md": "# 01 — Key-space\n\nKeys.\n",
    "spec/02-meta.md": "# 02 — `~meta`\n\n## Keys\n\nThe keys of `~meta`.\n",
    "spec/04-attachment.md": "# 04 — Attachment\n\n## ptok v1\n\nThe token.\n",
    "spec/CHANGELOG.md": "# spec changelog\n\n- 0.2.1 — keys of `~meta`.\n- 0.2.0 — names.\n",
}


def git(repo: Path, *args: str) -> None:
    subprocess.run(["git", *args], cwd=repo, check=True, capture_output=True)


class WikiTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="wiki-test-"))
        self.repo = self.tmp / "repo"
        self.out = self.tmp / "wiki"
        for path, text in FILES.items():
            f = self.repo / path
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text(text, encoding="utf-8")
        git(self.repo, "init", "-q")
        git(self.repo, "add", "-A")
        patches = [mock.patch.object(wiki.site, "REPO", self.repo),
                   mock.patch.object(wiki.site, "DENIED", [])]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def build(self) -> int:
        with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()) as err:
            code = wiki.build(self.out, commit=COMMIT)
        self.stderr = err.getvalue()
        return code

    def page(self, name: str) -> str:
        return (self.out / f"{name}.md").read_text(encoding="utf-8")

    def names(self) -> set[str]:
        return {p.stem for p in self.out.glob("*.md")}

    def check(self) -> list[str]:
        return wiki.check_dir(self.out)

    # ------------------------------------------------------------------

    def test_every_published_doc_becomes_a_page(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        expected = {
            "Home", "_Sidebar", "_Footer",
            "Overview", "Documentation-map",
            "Broker-reference", "Alarms", "Links", "Modbus",
            "WYRM-Studio", "Security",
            "Specification", "Spec-01-keyspace", "Spec-02-meta",
            "Spec-04-attachment", "Spec-changelog",
            "Decisions", "ADR-0004-driver-framework", "ADR-0037-studio",
        }
        self.assertEqual(self.names(), expected)
        self.assertIn("The Modbus link", self.page("Modbus"))
        self.assertEqual(self.check(), [])

    def test_excluded_sources_never_become_pages(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        everything = "\n".join(p.read_text(encoding="utf-8")
                               for p in self.out.rglob("*") if p.is_file())
        for leaked in ("Backlog", "Rust code rules", "Threats", "A plan",
                       "Security review", "0031", "superpowers", "security/threats"):
            self.assertNotIn(leaked, everything)
        self.assertNotIn("](security", self.page("Modbus"))
        self.assertNotIn("backlog.md", self.page("Overview"))

    def test_a_deny_list_word_leaves_a_page_out(self) -> None:
        with mock.patch.object(wiki.site, "DENIED", [re.compile(r"\balarm link\b", re.I)]):
            self.assertEqual(self.build(), 0, self.stderr)
        self.assertNotIn("Alarms", self.names())

    def test_finding_ids_are_scrubbed(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        text = self.page("Modbus")
        self.assertNotIn("X-1", text)
        site_scrub, n = wiki.site.Scrubber({"X-1"}).scrub(
            "The fix came from the security review X-1 last month.")
        self.assertEqual(n, 1)
        self.assertIn(site_scrub, text)
        self.assertEqual(self.check(), [])

    def test_links_between_pages_become_wiki_links(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        modbus = self.page("Modbus")
        self.assertIn("[broker](Broker-reference#gateway)", modbus)
        self.assertIn("[spec 02](Spec-02-meta#keys)", modbus)
        self.assertIn("[driver framework](ADR-0004-driver-framework)", modbus)
        adr = self.page("ADR-0004-driver-framework")
        self.assertIn("[spec 02](Spec-02-meta#keys)", adr)
        self.assertIn("[Modbus](Modbus)", adr)
        overview = self.page("Overview")
        self.assertIn("[Modbus](Modbus#data-types)", overview)
        self.assertIn("[docs](Documentation-map)", overview)
        self.assertIn("[decisions](Decisions)", overview)
        # a link inside a code block stays as it is
        self.assertIn("[not a link](nowhere.md)", modbus)

    def test_links_to_other_files_become_blob_urls(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        self.assertIn("[client](https://github.com/gencto/wyrm/blob/main/"
                      "crates/wyrm-client/src/lib.rs)", self.page("Overview"))

    def test_links_to_left_out_pages_become_text(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        overview = " ".join(self.page("Overview").split())
        modbus = " ".join(self.page("Modbus").split())
        self.assertIn("the backlog and", overview)
        self.assertNotIn("[backlog]", overview)
        self.assertIn("the threats.", modbus)
        self.assertNotIn("[the threats]", modbus)

    def test_images_are_copied_and_linked(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        self.assertTrue((self.out / "img/overview.svg").is_file())
        self.assertIn("![How a key is made](img/overview.svg)", self.page("Modbus"))
        self.assertIn("![The overview](img/overview.svg)", self.page("Overview"))
        self.assertIn("img/overview.svg", (self.out / "_generated.txt").read_text())

    def test_the_output_is_plain_markdown(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        for p in self.out.glob("*.md"):
            text = p.read_text(encoding="utf-8")
            for site_only in ("<figure", "<figcaption", "wy-", "{{#", "<span", "<p class"):
                self.assertNotIn(site_only, text, p.name)
        modbus = self.page("Modbus")
        self.assertIn("*The caption of the figure.*", modbus)
        self.assertIn("| `u16` | 1 |", modbus)
        # a badge line is dropped, as on the site
        self.assertNotIn("badge.svg", self.page("Overview"))

    def test_a_page_whose_source_is_gone_is_removed_and_a_hand_page_stays(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        self.assertIn("Alarms", self.names())
        (self.out / "Notes.md").write_text("# Notes\n\nWritten by hand.\n")
        (self.out / ".git").mkdir()
        (self.out / ".git/HEAD").write_text("ref: refs/heads/master\n")
        git(self.repo, "rm", "-q", "-f", "docs/alarm.md")
        self.assertEqual(self.build(), 0, self.stderr)
        self.assertNotIn("Alarms", self.names())
        self.assertNotIn("Alarms.md", (self.out / "_generated.txt").read_text())
        self.assertTrue((self.out / "Notes.md").is_file())
        self.assertTrue((self.out / ".git/HEAD").is_file())
        self.assertNotIn("Notes", (self.out / "_generated.txt").read_text())

    def test_the_generated_pages_replace_a_hand_home(self) -> None:
        self.out.mkdir()
        (self.out / "Home.md").write_text("Welcome to the wyrm wiki!\n")
        self.assertEqual(self.build(), 0, self.stderr)
        self.assertNotIn("Welcome to the wyrm wiki", self.page("Home"))
        self.assertIn("WYRM is a broker", self.page("Home"))

    def test_the_sidebar_follows_the_sites_sections(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        sidebar = self.page("_Sidebar")
        shown = re.findall(r"^\*\*(\d\d) ([^*]+)\*\*$", sidebar, re.M)
        # the fixture has no guide of Dataflow and Operations: the site skips
        # an empty section and numbers the rest in order
        names = [n for n, _ in wiki.site.SECTION_GUIDES
                 if n not in ("Dataflow", "Operations")]
        self.assertEqual(shown, [(f"{i:02d}", n) for i, n in enumerate(names, 1)])
        self.assertIn("[Modbus](Modbus)", sidebar)
        self.assertIn("[All decisions](Decisions)", sidebar)
        self.assertLess(sidebar.index("(Broker-reference)"), sidebar.index("(Alarms)"))
        self.assertLess(sidebar.index("(Links)"), sidebar.index("(Modbus)"))
        self.assertIn("(Home)", sidebar)

    def test_every_page_has_the_generated_footer(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        for p in self.out.glob("*.md"):
            if p.name in ("_Sidebar.md", "_Footer.md"):
                continue
            self.assertIn(COMMIT[:7], p.read_text(encoding="utf-8"), p.name)
            self.assertRegex(p.read_text(encoding="utf-8"), wiki.FOOTER_SOURCES, p.name)
        modbus = self.page("Modbus")
        self.assertIn(f"https://github.com/gencto/wyrm/blob/{COMMIT}/docs/modbus.md", modbus)
        self.assertIn("change the source in the repository", modbus)
        self.assertIn("https://wyrm.gencto.uk/docs/", self.page("_Footer"))

    def test_the_decisions_page_lists_the_published_adrs(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        decisions = self.page("Decisions")
        self.assertIn("[Driver framework](ADR-0004-driver-framework)", decisions)
        self.assertIn("accepted · 2026-10-20", decisions)
        self.assertNotIn("0031", decisions)
        home = self.page("Home")
        self.assertIn("[Modbus](Modbus)", home)
        self.assertIn("0.2.1", home)

    # ---------------------------------------------------------------- check

    def test_check_finds_a_dead_link_and_a_missing_anchor(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        page = self.out / "Alarms.md"
        page.write_text(page.read_text() + "\n[gone](Nowhere) [anchor](Modbus#no-such)"
                        " [img](img/none.svg) [self](#nope)\n")
        problems = "\n".join(self.check())
        for bad in ("Nowhere", "Modbus#no-such", "img/none.svg", "#nope"):
            self.assertIn(bad, problems)

    def test_check_finds_a_leak(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        page = self.out / "Alarms.md"
        page.write_text(page.read_text() + "\nThe security review X-1 again."
                        "\n\n<figure class=\"wy-figure\"></figure>\n")
        problems = "\n".join(self.check())
        self.assertIn("X-1", problems)
        self.assertIn("<figure", problems)

    def test_check_skips_a_hand_page(self) -> None:
        self.assertEqual(self.build(), 0, self.stderr)
        (self.out / "Notes.md").write_text("[dead](Nowhere)\n")
        self.assertEqual(self.check(), [])

    def test_a_broken_source_link_fails_the_build(self) -> None:
        f = self.repo / "docs/alarm.md"
        f.write_text("# Alarms\n\n[gone](missing.md)\n")
        self.assertEqual(self.build(), 1)
        self.assertIn("missing.md", self.stderr)


class SlugTest(unittest.TestCase):
    def test_github_anchors(self) -> None:
        self.assertEqual(wiki.anchors("# 13. Trust and security\n"), {"13-trust-and-security"})
        self.assertEqual(wiki.anchors("## 02 — `~meta`\n"), {"02--meta"})
        self.assertEqual(wiki.anchors("## A\n## A\n## A\n"), {"a", "a-1", "a-2"})
        self.assertEqual(wiki.anchors("```\n# not a heading\n```\n"), set())
        self.assertEqual(wiki.anchors('<a id="here"></a>\n'), {"here"})
        self.assertEqual(wiki.anchors("## [Link](x.md) and *em*\n"), {"link-and-em"})
        # the text of a code span is literal: no tag, emphasis or link removed
        self.assertEqual(wiki.anchors("# 06 — `dataflows/<id>/~def`\n"),
                         {"06--dataflowsiddef"})
        self.assertEqual(wiki.anchors("## `__init__` and _em_\n"), {"__init__-and-em"})
        self.assertEqual(wiki.anchors("## [`x_y`](a.md) #\n"), {"x_y"})


if __name__ == "__main__":
    unittest.main()
