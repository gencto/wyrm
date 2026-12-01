# The GitHub wiki

The [wiki of the repository](https://github.com/gencto/wyrm/wiki) holds the
same documentation as https://wyrm.gencto.uk/docs/: the root `README.md`, the
guides of `docs/`, the spec and the ADRs. It is generated from the repository.
Nobody edits it by hand: to change a page, change its source and merge to
`main`. The next sync replaces any edit made in the wiki.

## How it is built

`tool/wiki/build.py` imports the site generator `tool/site/build.py` and takes
its rules from there: the files left out (`EXCLUDED_FILES`, `EXCLUDED_DIRS`),
the sections and their order (`SECTION_GUIDES`, `FALLBACK_SECTION`), the
order of the spec parts (`SPEC_ORDER`), the reading lists of the sections
without a guide (`TOPICS`), the security finding-ID scrub, the link rewrite
(`Linker`) and the local deny-list. It never edits that file and never copies
its tables, so the site and the wiki publish the same set of pages. The few
lines that pick the candidate files (the root README, `docs/*.md`, the ADRs,
`spec/*.md`) are written again in `sources()`, because the site keeps them
inside its `build()`; keep the two the same.

| Page | Source |
|---|---|
| `Home` | the first paragraph and status of the root README, the sections, the official links of `links/official.json`, the latest ADRs and spec changes |
| `Overview`, `Documentation-map` | the root `README.md`, `docs/README.md` |
| one page per guide, named by its short title (`Modbus`, `Broker-reference`, `Links`) | `docs/<name>.md`; the short title is the first heading up to a colon, a dash or a bracket; a name that is taken gets the section as a prefix |
| `WYRM-Studio`, `Security` | the reading lists the site writes for these sections |
| `Specification`, `Spec-01-keyspace` …, `Spec-changelog` | `spec/*.md` |
| `Decisions`, `ADR-0001-…` | the list of ADRs, `docs/adr/*.md` |
| `_Sidebar` | the site's numbered sections (`01 Overview` …) |
| `_Footer` | links to the site and the repository |
| `img/*` | the figures of `docs/img/` |

The output is plain GitHub-flavoured Markdown. The site adds HTML to its copy
(the section number above the title, figures with captions, "More:" rows);
the wiki does not: a figure stays an image with its caption in italics under
it.

- A link between two published pages becomes a link to the wiki page, with
  its anchor (`modbus.md#data-types` → `Modbus#data-types`).
- A link to another file of the repository becomes a link to the file on
  GitHub (`https://github.com/gencto/wyrm/blob/main/<path>`).
- A link to a file the site leaves out becomes plain text.
- A link to a file that does not exist stops the build, and nothing is
  written.

Every page ends with a line that names its source file and the commit it was
built from. `_generated.txt` lists the files the generator wrote. The next run
removes a listed file whose source is gone and leaves every other file alone:
a page written by hand stays, and `.git` is never touched.

## Run it

```bash
python3 -m unittest tool/wiki/test_build.py
python3 tool/wiki/build.py --out /tmp/wiki
python3 tool/wiki/build.py --check /tmp/wiki
```

`--check` reads every generated page. It fails on a link to a missing page, a
missing anchor (GitHub's rules: the heading in lower case, without
punctuation, a dash for each space, `-1` for a repeated one) or a missing
image, on a link to an excluded file, on a security finding ID, on a word of
the local deny-list, on a page whose source the site leaves out, and on HTML
that only the site uses. Pages written by hand are not checked.

`--commit <sha>` names the commit in the footers (default: `$GITHUB_SHA`,
else `git rev-parse HEAD`).

## The sync

`.github/workflows/wiki.yml` runs the tests, builds and checks the wiki on
each pull request that touches the sources, and on each push to `main` it
also runs `tool/wiki/sync.sh`: clone `gencto/wyrm.wiki.git`, build into the
checkout, check it, commit as `github-actions[bot]` with the source commit in
the message, push. Nothing to commit: no push. `--dry-run` builds into the
checkout and shows `git status` without a commit or a push:

```bash
WIKI_DIR=/tmp/wiki-dry tool/wiki/sync.sh --dry-run
```

`WIKI_URL` names another wiki repository (default
`https://github.com/gencto/wyrm.wiki.git`). The script reads `GITHUB_TOKEN`
for the push and never prints it.

## One-time setup (repository owner)

1. Open the **Wiki** tab of the repository and save any first page. GitHub
   creates the wiki repository only then; until it exists the sync stops with
   a message that names this step. The sync replaces that page with `Home`.
2. In **Settings ▸ General ▸ Features ▸ Wikis**, tick **Restrict editing to
   collaborators only**.
3. Run the workflow **wiki** once (Actions ▸ wiki ▸ Run workflow), or merge a
   change to the docs.
