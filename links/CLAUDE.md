# links

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## The first protocol links

links/{mock,modbus,mqtt,opcua,bacnet,dlms}   lib + bin (feature "bin"); modbus and mockdev on the driver framework, bench mock on the raw layer

## `links/official.json`

links/official.json     ✅ official links manifest (ADR 0043): per link id, crate, title, summary, category, version (= crate), `wyrm_link`, `min_broker`, `forms` {builtin, wasm, process}, `host` (ADR 0085: `serial_ports`, `listen`, `paths_param`; the same in the crate's `package.metadata.wyrm-link`; a link that opens a serial port or a TCP listener must ask, test `a_link_asks_for_what_it_opens` of `tools/wyr`), `prefer` (the form a link gets when nobody names a package; absent: the component), `wasm_min_broker` (ADR 0086), `wasm_lacks` (connection kinds that only the process form has: the index says them in the description of the component), `hosts`; no URLs/hashes (CI adds them); `wyr repo check|build|index` (`wyrm_link_sdk::official`), index = ADR 0021 format + title/category/link/kind/wyrm_link/min_broker (`RepoEntry` ignores unknown fields), published as release `links-v*` assets + the one asset of release `links-index`; broker opt-in `packages.repository: "official"` (default off), embeds the manifest and publishes `attr.catalog` on `sys/links` ~meta (rows id/code/link/title/summary/category/version/form/official); release workflow `packaging/links/release-workflow.yml` (copy to `.github/workflows/`); tests `official_manifest_matches_the_workspace` (wyr), `official_builtin_forms_are_drivers_of_wyrmd` (wyrmd)
