#!/usr/bin/env python3
"""Build the GitHub wiki of WYRM from the repository.

    python3 tool/wiki/build.py --out <dir>     # write the wiki pages into <dir>
    python3 tool/wiki/build.py --check <dir>   # check the links of a built wiki

The wiki holds the same documentation as https://wyrm.gencto.uk/docs/: the
root README, the guides of `docs/`, the spec and the ADRs. The site generator
`tool/site/build.py` owns the rules: which files are left out, the sections
and their order, the order of the spec parts, the reading lists of the
sections without a guide, the security finding-ID scrub and the local
deny-list. This script imports them from that module and never copies them,
so the site and the wiki publish the same set of pages.

The output is plain GitHub-flavoured Markdown, in flat page names: `Home`,
one page per guide named by its short title (`Modbus`, `Broker-reference`),
`Spec-01-keyspace`, `ADR-0004-driver-framework`, `Decisions` (the list of
ADRs), `_Sidebar.md` (the site's numbered sections), `_Footer.md`, and the
figures under `img/`. Every page ends with a line that names its source file
and commit. `_generated.txt` lists what the generator wrote: a page in it
whose source is gone is removed by the next run; a page that is not in it was
written by hand and is left alone.

`--out` may be a checkout of the wiki repository (`.git` is never touched).
`--check` reads every generated page and fails on a link to a missing page,
anchor or image, on a security finding ID, on a deny-list word, on a page
whose source is left out of the site and on HTML that only the site uses.
Python 3.10+, standard library only.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import posixpath
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def _load_site():
    """The site generator, imported as the module `site_build` (the name
    `site` is the standard library's)."""
    path = HERE.parent / "site" / "build.py"
    spec = importlib.util.spec_from_file_location("site_build", path)
    if spec is None or spec.loader is None:
        raise ImportError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules["site_build"] = module
    spec.loader.exec_module(module)
    return module


site = _load_site()

SITE_DOCS = f"{site.ORIGIN}/docs/"
MANIFEST = "_generated.txt"
HOME, SIDEBAR, FOOTER, DECISIONS = "Home", "_Sidebar", "_Footer", "Decisions"
# Names a guide can never take.
RESERVED = {HOME, SIDEBAR, FOOTER, DECISIONS, "Overview", "Documentation-map",
            "Specification"}
# The names the site's menu gives the pages whose own title says less.
SPEC_TITLES = {"README": "Specification overview", "CHANGELOG": "Changelog"}
SPEC_NAMES = {"README": "Specification", "CHANGELOG": "Spec-changelog"}
# The line every page ends with; `--check` reads the sources from it.
FOOTER_SOURCES = re.compile(r"^\*Generated from (.+?) at commit ", re.M)
# HTML and mdBook syntax that only the site has. The wiki is plain GFM.
SITE_ONLY = ("<figure", "<figcaption", 'class="wy-', "{{#")


class WikiError(Exception):
    pass


# ------------------------------------------------------------------- names

def page_name(text: str) -> str:
    """A wiki page name: ASCII letters, digits and dashes (a dash shows as a
    space in the wiki's page list)."""
    return re.sub(r"[^A-Za-z0-9]+", "-", text).strip("-")


def guide_name(title: str, stem: str) -> str:
    """The short title of a guide: its first heading up to a colon, a dash or
    a bracket (`Links: install, run…` → `Links`)."""
    short = re.split(r":| [—–] | \(", title, maxsplit=1)[0].replace("`", "")
    return page_name(short) or page_name(stem.capitalize())


# -------------------------------------------------------------- the sources

def sources(tracked: list[str]):
    """The pages of the site's docs: (repo path -> text), the files left out
    with the reason, and the warnings. The same selection as the site's
    `build()`: the root README, `docs/*.md`, the ADRs and `spec/*.md`, minus
    the excluded files and the pages with a deny-list word; a badge line is
    dropped, as on the site."""
    candidates = ["README.md"]
    for p in tracked:
        if not p.endswith(".md"):
            continue
        if (re.fullmatch(r"docs/[^/]+\.md", p)
                or re.fullmatch(r"docs/adr/\d{4}-[^/]+\.md", p)
                or re.fullmatch(r"spec/[^/]+\.md", p)
                or p.startswith(tuple(site.EXCLUDED_DIRS))):
            candidates.append(p)
    texts: dict[str, str] = {}
    excluded: list[tuple[str, str]] = []
    warnings: list[str] = []
    for p in candidates:
        reason = site.excluded_reason(p)
        if reason:
            excluded.append((p, reason))
            continue
        text = site.BADGE.sub("", (site.REPO / p).read_text(encoding="utf-8"))
        if site.denied_word(text):
            excluded.append((p, "holds a word of the local deny-list"))
            warnings.append(f"{p}: excluded, it holds a word of the local deny-list")
            continue
        texts[p] = text
    return texts, excluded, warnings


class Wiki:
    """The pages of the wiki and their places in the site's sections."""

    def __init__(self, texts: dict[str, str], warnings: list[str]):
        self.texts = texts
        self.names: dict[str, str] = {}  # repo path -> page name
        taken = set(RESERVED)

        def title_of(p: str) -> str:
            return site.first_heading(texts[p], posixpath.basename(p))

        self.title_of = title_of
        self.names["README.md"] = "Overview"
        if "docs/README.md" in texts:
            self.names["docs/README.md"] = "Documentation-map"
        self.adrs: list[tuple[str, str, str, str]] = []
        self.spec: dict[str, str] = {}
        for p in texts:
            m = re.fullmatch(r"docs/adr/(\d{4})-[^/]+\.md", p)
            if m:
                self.names[p] = "ADR-" + page_name(posixpath.basename(p)[:-3])
                self.adrs.append((m.group(1), p, title_of(p), site.adr_status(texts[p])))
            elif p.startswith("spec/"):
                stem = posixpath.basename(p)[:-3]
                self.names[p] = SPEC_NAMES.get(stem) or "Spec-" + page_name(stem)
                self.spec[stem] = p
        self.adrs.sort()
        taken.update(self.names.values())

        # the topic pages the site writes for a section without a guide
        self.topics: dict[str, str] = {}  # section -> page name
        for section, topic in site.TOPICS.items():
            name = page_name(topic["title"])
            if name in taken:
                raise WikiError(f"topic {topic['title']!r}: the page {name} is taken")
            self.topics[section] = name
            taken.add(name)

        # the guides, in the site's sections; an unlisted one goes to the
        # site's fallback section, as on the site
        self.docs = {posixpath.basename(p)[:-3]: p for p in texts
                     if re.fullmatch(r"docs/[^/]+\.md", p) and p != "docs/README.md"}
        known = {n for _, names in site.SECTION_GUIDES for n in names}
        self.extra = sorted(n for n in self.docs if n not in known)
        for n in self.extra:
            warnings.append(f"docs/{n}.md: in no section list, put in"
                            f" {site.FALLBACK_SECTION}")
        for section, guides in site.SECTION_GUIDES:
            for n in self.guides_of(section, guides):
                p = self.docs[n]
                name = guide_name(title_of(p), n)
                if name in taken:
                    name = page_name(section) + "-" + name
                if name in taken:
                    raise WikiError(f"{p}: the page name {name} is taken")
                self.names[p] = name
                taken.add(name)

        # the sections: (name, [(page name, title in the menu, kind)])
        self.sections: list[tuple[str, list[tuple[str, str, str]]]] = []
        spec_order = site.SPEC_ORDER + sorted(n for n in self.spec
                                              if n not in site.SPEC_ORDER)
        for section, guides in site.SECTION_GUIDES:
            entries: list[tuple[str, str, str]] = []
            if section == "Overview":
                entries.append(("Overview", "Overview", "guide"))
                if "docs/README.md" in texts:
                    entries.append(("Documentation-map", "Documentation map", "guide"))
            if section in self.topics:
                entries.append((self.topics[section], site.TOPICS[section]["title"],
                                "topic"))
            entries += [(self.names[self.docs[n]], title_of(self.docs[n]), "guide")
                        for n in self.guides_of(section, guides)]
            if section == "Specification":
                entries += [(self.names[self.spec[n]],
                             SPEC_TITLES.get(n) or title_of(self.spec[n]), "spec")
                            for n in spec_order if n in self.spec]
            if section == "Decisions":
                entries.append((DECISIONS, "All decisions", "topic"))
                entries += [(self.names[p], t, "adr") for _, p, t, _ in self.adrs]
            if entries:
                self.sections.append((section, entries))

    def guides_of(self, section: str, guides: list[str]) -> list[str]:
        extra = self.extra if section == site.FALLBACK_SECTION else []
        return [n for n in guides + extra if n in self.docs]


# ------------------------------------------------------------------ writing

def footer(sources: list[str], commit: str) -> str:
    def link(src: str) -> str:
        kind = "tree" if src.endswith("/") else "blob"
        return f"[`{src}`]({site.GITHUB}/{kind}/{commit}/{src.rstrip('/')})"
    return ("\n\n---\n\n"
            f"*Generated from {', '.join(link(s) for s in sources)} at commit"
            f" [`{commit[:7]}`]({site.GITHUB}/commit/{commit})."
            " Do not edit this page in the wiki: change the source in the repository."
            " The next sync replaces any edit made here.*\n")


def short_adr_title(title: str) -> str:
    return re.sub(r"^ADR\s+\d+\s*[—–:-]\s*", "", title)


def decisions_page(wiki: Wiki) -> str:
    rows = ["# Architecture decisions", "",
            "One file per decision, in the order they were made. The status"
            " says whether a decision is proposed or accepted, and when.", "",
            "| ADR | Title | Status |", "|---|---|---|"]
    for number, p, title, status in wiki.adrs:
        rows.append(f"| {number} | [{site.md_cell(short_adr_title(title))}]"
                    f"({wiki.names[p]}) | {site.md_cell(status)} |")
    return "\n".join(rows) + "\n"


def home_page(wiki: Wiki, linker, official: dict) -> str:
    intro, status = site.readme_intro(wiki.texts["README.md"])
    intro = linker.rewrite_text(intro, "README.md", HOME)
    status = linker.rewrite_text(status, "README.md", HOME)
    lines = ["# WYRM documentation", "", intro, ""]
    if status:
        lines += [status, ""]
    lines += [f"This wiki holds the documentation of [{SITE_DOCS}]({SITE_DOCS}),"
              " built from the same files of the repository after every change"
              " on `main`.", "",
              "## Sections", "", "| | Section | Pages |", "|---|---|---|"]
    for i, (section, entries) in enumerate(wiki.sections, 1):
        shown = [e for e in entries if e[2] != "adr"]
        cells = " · ".join(f"[{site.md_cell(site.summary_title(t))}]({n})"
                           for n, t, _ in shown)
        rest = len(entries) - len(shown)
        if rest:
            cells += f" · {rest} decisions"
        lines.append(f"| {i:02d} | [{section}]({entries[0][0]}) | {cells} |")
    lines += ["", "## Official links", "",
              "Links connect devices and services to the broker. This table comes from"
              f" [`links/official.json`]({site.BLOB}links/official.json).", "",
              "| Link | Category | Summary | Forms |", "|---|---|---|---|"]
    for link in official.get("links", []):
        title = site.md_cell(link.get("title", link.get("id", "")))
        guide = site.link_guide(link, wiki.names)
        if guide:
            title = f"[{title}]({guide})"
        forms = ", ".join(sorted(link.get("forms", {})))
        lines.append(f"| {title} | {site.md_cell(link.get('category', ''))} |"
                     f" {site.md_cell(link.get('summary', ''))} | {site.md_cell(forms)} |")
    lines += ["", "## Latest architecture decisions", "",
              "| ADR | Title | Status |", "|---|---|---|"]
    for number, p, title, status_line in sorted(wiki.adrs, reverse=True)[:site.LATEST_ADRS]:
        lines.append(f"| {number} | [{site.md_cell(short_adr_title(title))}]"
                     f"({wiki.names[p]}) | {site.md_cell(status_line)} |")
    lines += ["", f"All decisions: [architecture decisions]({DECISIONS}).", ""]
    if "spec/CHANGELOG.md" in wiki.texts:
        lines += ["## Latest specification changes", ""]
        for _, entry in site.changelog_entries(wiki.texts["spec/CHANGELOG.md"])[
                :site.LATEST_CHANGES]:
            lines.append("- " + linker.rewrite_text(entry, "spec/CHANGELOG.md", HOME))
        lines += ["", "All changes: [specification changelog]"
                  f"({wiki.names['spec/CHANGELOG.md']}).", ""]
    lines += ["## Where things are", "",
              f"- Documentation site: [{SITE_DOCS}]({SITE_DOCS})",
              f"- Source code: [github.com/gencto/wyrm]({site.GITHUB})",
              f"- Releases: [github.com/gencto/wyrm/releases]({site.GITHUB}/releases)",
              ""]
    return "\n".join(lines)


def sidebar_page(wiki: Wiki) -> str:
    lines = [f"**[Home]({HOME})**", ""]
    for i, (section, entries) in enumerate(wiki.sections, 1):
        lines += [f"**{i:02d} {section}**", ""]
        lines += [f"- [{site.summary_title(t)}]({n})" for n, t, kind in entries
                  if kind != "adr"]
        lines.append("")
    return "\n".join(lines)


def footer_page() -> str:
    return (f"WYRM documentation: [{SITE_DOCS}]({SITE_DOCS}) · Source:"
            f" [github.com/gencto/wyrm]({site.GITHUB}) · This wiki is generated"
            " from the repository; an edit made here is replaced by the next sync.\n")


def head_commit() -> str:
    out = subprocess.run(["git", "rev-parse", "HEAD"], cwd=site.REPO,
                         capture_output=True, text=True)
    if out.returncode != 0:
        raise WikiError("no commit to name: pass --commit")
    return out.stdout.strip()


def safe_relative(rel: str) -> bool:
    parts = rel.split("/")
    return (bool(rel) and not rel.startswith("/") and "\\" not in rel
            and ".." not in parts and parts[0] != ".git")


def write_out(out: Path, files: dict[str, bytes]) -> list[str]:
    """Write the generated files; remove those of the last run that are gone.
    A file the last run did not write is never touched."""
    out.mkdir(parents=True, exist_ok=True)
    manifest = out / MANIFEST
    old = (manifest.read_text(encoding="utf-8").splitlines()
           if manifest.is_file() else [])
    removed = []
    for rel in old:
        rel = rel.strip()
        if rel and rel not in files and safe_relative(rel):
            f = out / rel
            if f.is_file():
                f.unlink()
                removed.append(rel)
    for rel, data in files.items():
        f = out / rel
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(data)
    manifest.write_text("".join(f"{rel}\n" for rel in sorted(files)), encoding="utf-8")
    return removed


def build(out: Path, commit: str | None = None) -> int:
    try:
        return _build(out, commit)
    except (WikiError, site.BuildError) as e:
        print(f"wiki: error: {e}", file=sys.stderr)
        return 1


def _build(out: Path, commit: str | None) -> int:
    commit = commit or os.environ.get("GITHUB_SHA") or head_commit()
    tracked = site.tracked_files()
    texts, excluded, warnings = sources(tracked)
    if "README.md" not in texts:
        raise WikiError("README.md is left out: the wiki has no Overview")
    wiki = Wiki(texts, warnings)

    linker = site.Linker(tracked, wiki.names, {p for p, _ in excluded})
    # a link to the folder of the ADRs lands on the list of decisions
    linker.dir_pages["docs/adr"] = DECISIONS

    pages: dict[str, str] = {}  # page name -> Markdown
    for p, name in wiki.names.items():
        pages[name] = linker.rewrite_text(texts[p], p, name) + footer([p], commit)
    adr_numbers = [(n, p, t, s) for n, p, t, s in wiki.adrs]
    for section, name in wiki.topics.items():
        topic = dict(site.TOPICS[section], page=name)
        text = site.topic_page(topic, linker, adr_numbers, wiki.names)
        pages[name] = text + footer(["tool/site/build.py"], commit)
    pages[DECISIONS] = decisions_page(wiki) + footer(["docs/adr/"], commit)
    official_path = site.REPO / "links/official.json"
    official = (json.loads(official_path.read_text(encoding="utf-8"))
                if official_path.is_file() else {})
    home_sources = ["README.md", "docs/adr/", "links/official.json"]
    if "spec/CHANGELOG.md" in texts:
        home_sources.insert(2, "spec/CHANGELOG.md")
    home = home_page(wiki, linker, official)
    if site.denied_word(home):
        raise WikiError("the Home page holds a word of the local deny-list")
    pages[HOME] = home + footer(home_sources, commit)
    pages[SIDEBAR] = sidebar_page(wiki)
    pages[FOOTER] = footer_page()

    files = {f"{name}.md": text.encode("utf-8") for name, text in pages.items()}
    for p, place in linker.images.items():
        files[place] = (site.REPO / p).read_bytes()

    if linker.broken:
        for page, target in linker.broken:
            print(f"wiki: broken link in {page}: {target}", file=sys.stderr)
        for w in warnings:
            print(f"wiki: warning: {w}", file=sys.stderr)
        print(f"wiki: {len(linker.broken)} broken link(s); nothing written",
              file=sys.stderr)
        return 1

    removed = write_out(out, files)
    print(f"wiki: {len(pages)} pages and {len(linker.images)} images in {out}"
          f" ({len(wiki.adrs)} ADRs, {linker.to_github} links to GitHub,"
          f" {linker.unlinked} links to excluded files made plain text)")
    print(f"wiki: removed {linker.ids_removed} security finding IDs"
          f" ({len(linker.scrubber.ids)} known) from {len(linker.id_pages)} pages")
    for rel in removed:
        print(f"wiki: removed {rel}: its source is gone")
    for p, reason in excluded:
        print(f"wiki: excluded {p}: {reason}")
    for w in warnings:
        print(f"wiki: warning: {w}", file=sys.stderr)
    return 0


# -------------------------------------------------------------------- check

HEADING = re.compile(r"^ {0,3}(#{1,6})[ \t]+(.*?)[ \t]*$")
HTML_ID = re.compile(r"""<[^>]*\b(?:id|name)\s*=\s*["']([^"']+)["']""")


def heading_text(raw: str) -> str:
    """The text GitHub renders for a heading: without the closing hashes,
    links, HTML tags and emphasis marks. The text of a code span is literal:
    it is set aside first and put back without its backticks."""
    spans: list[str] = []

    def keep(m: re.Match) -> str:
        ticks = len(m.group(1))
        body = m.group(0)[ticks:-ticks]
        if body.startswith(" ") and body.endswith(" ") and body.strip():
            body = body[1:-1]
        spans.append(body)
        return f"\0{len(spans) - 1}\0"

    t = re.sub(r"[ \t]+#+$", "", raw)
    t = site.CODE_SPAN.sub(keep, t)
    t = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", t)
    t = re.sub(r"<[^>]+>", "", t)
    t = re.sub(r"\*+|(?<!\w)_+|_+(?!\w)", "", t)
    return re.sub("\0(\\d+)\0", lambda m: spans[int(m.group(1))], t).strip()


def anchors(text: str) -> set[str]:
    """The anchors GitHub gives a Markdown page: one per heading (the text
    without its formatting, lower case, without punctuation, a dash for each
    space, `-1`, `-2` for a repeated one), and the `id`/`name` of HTML tags."""
    found: set[str] = set()
    seen: dict[str, int] = {}
    for line, code in site.fenced(text):
        if code:
            continue
        found.update(HTML_ID.findall(line))
        m = HEADING.match(line)
        if not m:
            continue
        slug = re.sub(r"[^\w\- ]", "", heading_text(m.group(2)).lower()).replace(" ", "-")
        n = seen.get(slug, 0)
        seen[slug] = n + 1
        found.add(slug if n == 0 else f"{slug}-{n}")
    return found


def links_of(text: str) -> list[str]:
    """The targets of the links and images of a Markdown text, outside code."""
    targets: list[str] = []

    def collect(block: str) -> str:
        masked = site.CODE_SPAN.sub(lambda m: " " * len(m.group(0)), block)
        targets.extend(m.group(3) for m in site.INLINE_LINK.finditer(masked))
        targets.extend(m.group(2) for m in site.REF_DEF.finditer(masked))
        return block

    site.outside_fences(text, collect)
    return targets


def check_dir(out: Path) -> list[str]:
    """The problems of a built wiki; an empty list when it is good."""
    problems: list[str] = []
    manifest = out / MANIFEST
    if not manifest.is_file():
        return [f"{out}: no {MANIFEST} (run --out first)"]
    generated = [r.strip() for r in manifest.read_text(encoding="utf-8").splitlines()
                 if r.strip()]
    texts = {p.stem: p.read_text(encoding="utf-8") for p in out.glob("*.md")}
    found: dict[str, set[str]] = {}

    def ids(name: str) -> set[str]:
        if name not in found:
            found[name] = anchors(texts[name])
        return found[name]

    scrubber = site.Scrubber(site.finding_ids(site.tracked_files()))
    for rel in generated:
        if not (out / rel).is_file():
            problems.append(f"{rel}: listed in {MANIFEST} but missing")
            continue
        if not rel.endswith(".md"):
            continue
        name = rel[:-3]
        text = texts[name]
        for s, _ in scrubber.find(text):
            problems.append(f"{rel}: a security finding ID is on the page:"
                            f" …{text[max(0, s - 40):s + 8]}…")
        if site.denied_word(text):
            problems.append(f"{rel}: holds a word of the local deny-list")
        for token in SITE_ONLY:
            if token in text:
                problems.append(f"{rel}: {token} is HTML of the site, not GFM")
        if name not in (SIDEBAR, FOOTER):
            m = FOOTER_SOURCES.search(text)
            if not m:
                problems.append(f"{rel}: no line that names its source")
            else:
                for src in re.findall(r"\[`([^`]+)`\]", m.group(1)):
                    if site.excluded_reason(src) or site.excluded_reason(src + "/"):
                        problems.append(f"{rel}: its source {src} is left out of the site")
        for target in links_of(text):
            for base in (site.BLOB, site.TREE):
                if target.startswith(base):
                    path = target[len(base):].split("#", 1)[0].rstrip("/")
                    if site.excluded_reason(path) or site.excluded_reason(path + "/"):
                        problems.append(f"{rel}: {target}: links an excluded file")
            if site.SCHEME.match(target):
                continue
            path, _, frag = target.partition("#")
            if not path:
                if frag not in ids(name):
                    problems.append(f"{rel}: {target}: no anchor on the page")
            elif "/" in path or "." in path:
                if frag or not (out / path).is_file() or not safe_relative(path):
                    problems.append(f"{rel}: {target}: no such file")
            elif path not in texts:
                problems.append(f"{rel}: {target}: no such page")
            elif frag and frag not in ids(path):
                problems.append(f"{rel}: {target}: no anchor #{frag} on {path}")
    return problems


def check(out: Path) -> int:
    problems = check_dir(out)
    for p in problems:
        print(f"wiki: {p}", file=sys.stderr)
    if problems:
        print(f"wiki: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print(f"wiki: {out}: every link, anchor and image resolves")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    group = ap.add_mutually_exclusive_group(required=True)
    group.add_argument("--out", metavar="DIR", type=Path,
                       help="write the wiki into DIR (a wiki checkout or an empty directory)")
    group.add_argument("--check", metavar="DIR", type=Path,
                       help="check the wiki that --out wrote into DIR")
    ap.add_argument("--commit", help="the commit the footers name"
                    " (default: $GITHUB_SHA, else git rev-parse HEAD)")
    args = ap.parse_args()
    if args.check:
        return check(args.check.resolve())
    return build(args.out.resolve(), args.commit)


if __name__ == "__main__":
    sys.exit(main())
