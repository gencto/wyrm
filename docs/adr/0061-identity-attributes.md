# ADR 0061 — Identity attributes from company sign-in

- **Status:** proposed. Built 2026-12-08: the gateway, the Dart client and Studio (see "As built").
- **Builds on:** ADR 0060 (company sign-in with OIDC and LDAP).
- **Touches:** ADR 0003 (the broker owns only itself), 0009 (gateway trust), 0050 (device keys), 0057 (viewer), 0058 (HTML pages).

## 0. A new ADR, not an amendment to ADR 0060

ADR 0060 decides who may sign in and which roles they get. This ADR decides which personal data the gateway reads, keeps and shows. The rules are different, and so are the consumers (Studio, later the viewer and HTML pages). It also brings a storage rule that is new for the users store: attribute values never go into the WAL (§2.4). ADR 0060 gets one line that points here.

## 1. Context

### 1.1 What the gateway read before this ADR

- **OIDC.** `check_claims` checks the ID token and reads `sub`, the method's `name_claim` and `groups_claim`, and `auth_time`. A Test returns the other text claims to the admin who ran it; a sign-in keeps nothing else.
- **LDAP.** The service search asks only for the attributes a sign-in needs (`sAMAccountName`, `uid`, `objectGUID`, `entryUUID`, `memberOf`, `userAccountControl`). The directory never sends anything else.
- **`/api/me`** returns the session's identity and grants, and for a company account where its roles come from (method, groups, roles by hand).

Sites ask for more: a display name, a department, a phone number, a photo, a language. Pages in Studio, and later in the viewer and in HTML pages, want to show them.

### 1.2 What providers give

**OpenID Connect Core 1.0**
- Standard claims (§5.1): `name`, `given_name`, `family_name`, `preferred_username`, `picture`, `email`, `email_verified`, `locale`, `phone_number`, `address` (an object with `formatted`, `street_address`, `locality`, `region`, `postal_code`, `country`), and others. The scopes `profile`, `email`, `phone` and `address` ask for them.
- When an access token is also issued, the claims of those scopes may come only from the UserInfo endpoint (§5.4). The `sub` of a UserInfo answer must equal the `sub` of the ID token (§5.3.2).

**Microsoft Entra ID** (ID-token and optional-claims references)
- `sub` is pairwise; `oid` is the same for the person in every application of the tenant.
- Optional claims include `email`, `upn`, `family_name`, `given_name`, `ctry` and `xms_pl` (preferred language). Department, job title and employee ID come through extension attributes; the Test shows the claim names they get.
- Microsoft says `preferred_username`, `email` and `upn` must not be used for authorization decisions.

**Google** (OpenID Connect guide)
- ID token: `email`, `email_verified`, `name`, `given_name`, `family_name`, `picture`, `profile`, `locale`, `hd` (the Workspace domain). `name` and `picture` are "never guaranteed to be present". No groups and no department.

**Keycloak**
- Protocol mappers in client scopes put claims into tokens. A "User Attribute" mapper maps any user attribute to a claim.

**Okta** (OAuth overview)
- With the org authorization server and an access token, the ID token holds only `email`, `name` and `preferred_username`; the full set of claims is at `/userinfo`. Custom claims need a custom authorization server.

**LDAP: OpenLDAP with `inetOrgPerson`** (RFC 2798)
- `displayName`, `cn`, `sn`, `givenName`, `mail`, `telephoneNumber`, `mobile`, `title`, `ou`, `departmentNumber`, `employeeNumber`, `preferredLanguage`; `manager` is a DN; `jpegPhoto` is binary.

**LDAP: Active Directory**
- `displayName`, `mail`, `userPrincipalName`, `telephoneNumber`, `mobile`, `title`, `department`, `company`, `physicalDeliveryOfficeName`, `employeeID`, `preferredLanguage`, `extensionAttribute1`–`15`; `manager` is a DN; `thumbnailPhoto` is binary. A multi-valued attribute over the server's limit comes ranged (`member;range=0-1499`).

### 1.3 Where a value goes when it is written to the users store

The users store is an append-only WAL (`wyrm-state`) with a postcard snapshot. It is replicated to the standby and copied into every broker backup. Account names, subjects and groups already take that path (ADR 0060 §3). A re-check writes a record every `recheck_h`. Phone numbers, e-mail addresses and photos are more personal and change more often; they do not take that path.

### 1.4 Who reads attributes

| Who | Reads them? | How |
|---|---|---|
| Studio | yes | Account › Security (the person's own), Access › Sign-in › Check a person (an admin). |
| The viewer (ADR 0057) | later | Not built here (§2.6). |
| HTML pages (ADR 0058) | later | ADR 0058 is not built; the `user: [...]` hook waits for it (§2.6). |
| Responders, flows, links, other brokers | no | They see only `ptok`, which never carries an attribute. |

## 2. Decision

### 2.1 An opt-in mapping per method

Each method can carry a list of attribute rows. With no rows, the gateway reads and keeps nothing beyond what ADR 0060 reads. The gateway has no default mapping (§2.10).

```json5
// OIDC
{ id: "keycloak", kind: "oidc", /* … ADR 0060 fields … */
  attributes_from: "id_token",            // or "userinfo"
  picture_hosts: ["lh3.googleusercontent.com"],   // none: no picture is fetched
  attributes: [
    {name: "display_name", from: "name"},
    {name: "department",   from: "department"},          // a Keycloak User Attribute mapper
    {name: "country",      from: "address", field: "country"},
    {name: "email_ok",     from: "email_verified", type: "bool"},
    {name: "photo",        from: "picture", type: "image"},
  ] }
// LDAP
{ id: "plant-ad", kind: "ldap", /* … */
  attributes: [
    {name: "display_name", from: "displayName"},
    {name: "employee_id",  from: "employeeID"},          // text: leading zeros stay
    {name: "manager",      from: "manager", transform: "rdn"},
    {name: "photo",        from: "thumbnailPhoto", type: "image"},
  ] }
```

**Fields of a row**

| Field | Meaning | Rules |
|---|---|---|
| `name` | The WYRM name of the attribute. | `[a-z][a-z0-9_]{0,31}`, unique within the method. Two methods that use the same name give it the same type. |
| `from` | OIDC: the exact top-level claim name (1–128 characters; a dot is part of the name). LDAP: an attribute description. | LDAP: `[A-Za-z][A-Za-z0-9-]{0,63}` with at most the option `;lang-<tag>`. |
| `type` | `text` (default), `list`, `bool`, `number` or `image`. | At most one `image` row per method. |
| `field` | OIDC only: one key inside a claim that is an object. | One level. |
| `transform` | `rdn`: the value of the first RDN of a DN. | `text` and `list` only. |

**Conversion**

| `type` | From OIDC JSON | From LDAP | Result |
|---|---|---|---|
| `text` | A string; a number or bool gives its text; a list gives its first item. | The first value. | One string. |
| `list` | A list of strings or numbers; a single string is a list of one. | All values; a ranged attribute is read under its base name. | Up to 32 strings. |
| `bool` | `true`/`false`, or that text in any case. | `TRUE`/`FALSE`. | A bool. |
| `number` | An i64 or a finite f64; decimal text too. | Decimal text. | An i64 or an f64. |
| `image` | A picture URL, fetched from a listed host (§2.3). | A binary value. | A JPEG, PNG or WebP image, at most 64 KiB. |

**Limits**
- At most 32 rows per method.
- A text value has at most 256 characters; a longer one is left out, never cut.
- A list keeps its first 32 values; the Test says how many it left out.
- The values of one person, photo aside, take at most 4 KiB (about their CBOR size). Rows that do not fit are left out, last rows first.
- One photo per person, at most 64 KiB.
- The memory table holds at most 32 MiB in all, photos included. When it is full, the entry read longest ago goes first, and that person's next read fills it again (§2.5). 32 MiB is about 500 people with a photo.

**Store and API**
- **The mapping is configuration.** It lives on the method record in the users WAL, as one field: `Option<Box<AttrMapping>>` (`Oidc` n15, `Ldap` n18). `AttrMapping` holds the rows, `attributes_from` and `picture_hosts`. A method that maps nothing keeps `None`, which is not written, so its CBOR bytes and the seed mark of a file's method stay those of before (a test pins them, `a_method_keeps_its_bytes`, `a_seed_mark_stays_what_it_was`). Without this, every method seeded from `wyrmd.json5` would win over Studio's edits once after the upgrade.
- **Users SCHEMA 7 → 8.** The snapshot is postcard, so the new field needs the SCHEMA step; an older snapshot is rebuilt from the WAL, and older `PutMethod` records decode with no mapping.
- **PUT and the seed.** `PUT /api/sign-in/methods/<id>` and `gateway.sign_in.methods[]` take `attributes`, `attributes_from` and `picture_hosts`. A body that names none of the three keeps the stored mapping (as a secret is kept); `attributes: []` clears it. A client that does not know the mapping cannot wipe it.
- **Audit.** `GET` of a method returns the mapping. A change of the mapping writes the event `SignInAttributes` with the names it maps, never a value (`sign_in` in the broker's audit, detail `attributes: …`).

### 2.2 What is refused

**When a mapping is saved** (PUT or seed; names compared in lower case):

1. A bad `name`, a duplicate, more than 32 rows, more than one image row, a name another method gives another type.
2. **OIDC claims about the token or the session**, not the person: `iss`, `sub`, `aud`, `azp`, `exp`, `nbf`, `iat`, `auth_time`, `nonce`, `acr`, `amr`, `at_hash`, `c_hash`, `s_hash`, `sid`, `jti`, `cnf`, `_claim_names`, `_claim_sources`, `aio`, `rh`, `uti`. `sub` is already the record's subject.
3. **LDAP:**
   - other forms than a plain name with at most `;lang-<tag>`: `*`, `+`, `1.1`, numeric OIDs, `;binary`, other options;
   - attributes that can hold a secret (principle 6, "secrets never in the tree"): `userPassword`, `authPassword`, `unicodePwd`, `dBCSPwd`, `ntPwdHistory`, `lmPwdHistory`, `supplementalCredentials`, `pwdHistory`, `ms-Mcs-AdmPwd`, the `msLAPS-*` passwords, `msDS-ManagedPassword`, `msDS-KeyCredentialLink`, `msFVE-RecoveryPassword`, `msFVE-KeyPackage`, `msPKIAccountCredentials`, `msPKIDPAPIMasterKeys`, `currentValue`, `priorValue`, the `trustAuth*` and `initialAuth*` attributes, `userPKCS12`, `sambaNTPassword`, `sambaLMPassword`, `sambaPasswordHistory`, `unixUserPassword`, `krbPrincipalKey`. The list is code with a test (`signin/attrs.rs` `SecretAttr`); adding a name is cheap. The LDAP Test never names them either.
4. A `field` on an LDAP row, `attributes_from: "userinfo"` or `picture_hosts` on an LDAP method, a transform on a type other than `text` and `list`, a picture host that is not a lower-case host name (`host` or `host:port`), more than 16 hosts.

**When a value is read**, the row gives no value, and the Test names the reason (`Problem`): `missing`, `binary` (a binary attribute mapped as anything but an image), `too_long`, `wrong_type`, `control_chars` (C0/C1 controls and the bidi controls U+202A–U+202E, U+2066–U+2069), `over_budget`, `not_json` (a signed or encrypted UserInfo answer is not read), `sub_mismatch`, `host_not_listed`, `not_image`, `too_large`, `unreachable`. Aggregated or distributed claims (`_claim_sources`) are never followed: the gateway sends a token only to the endpoints of its own method.

**A problem with attributes never blocks a sign-in and never changes roles.** The person signs in with what ADR 0060 reads; the failed row is left out.

### 2.3 How values are read

**OIDC, `attributes_from: "id_token"`** (default)
- The mapped claims are taken from the claims `check_claims` has just checked, as JSON, so the types stay (`oidc::Mapped`, only the claims a row names).
- At the callback of a sign-in, and at every re-check whose refresh answer has an ID token.
- A Test (`purpose: test`) gives the rows to the admin who ran it and stores nothing (ADR 0060 §7).
- A step-up (`purpose: confirm`) reads no attribute: it proves presence and nothing else.

**OIDC, `attributes_from: "userinfo"`**
- Discovery gives `userinfo_endpoint`; the token answer gives `access_token`. The gateway calls UserInfo once with it as a bearer (512 KiB, 10 s, the method's `ca_pem`), then drops it. It is never stored, sealed or logged.
- The answer must be `application/json`, and its `sub` must equal the person's subject. Otherwise it is dropped: the old values stay, stale, and the log names the reason, never a value.
- At a re-check, the new access token reads UserInfo again.

**Pictures (owner decision 2026-12-08)**
- LDAP: a binary attribute (`thumbnailPhoto`, `jpegPhoto`) mapped as `image`, read from `bin_attrs`.
- OIDC: `picture` is a URL. The gateway fetches it only when the method lists the URL's host in `picture_hosts` (default: none, so no fetch and nothing shown). https only, the exact host (and port when the list gives one), no credentials sent, no redirect followed, at most 64 KiB, 5 s.
- Both: the type is told by the magic bytes (JPEG, PNG or WebP); anything else gives `not_image`. `/api/me` gives the photo as a `data:image/…;base64,` URL. Studio draws it from the bytes and fetches nothing.

**LDAP**
- The mapped names join the attributes of the one service search of a sign-in; there is no extra round trip. Only the mapped attributes are kept from the entry, text and binary.
- At a sign-in, the values are kept only after the person's bind succeeded.
- **A refill searches by the stored subject**, not by the name: a refill has only the stored account name, and a filter that matches only `{login}` would find nobody by it.
  - 32 hex digits (`objectGUID`): `(objectGUID=\hh…)` under `user_base`;
  - a DN (the entry had neither id): a base read of that DN;
  - anything else (`entryUUID`): `(entryUUID=…)` under `user_base`.
- The search reads the mapped attributes and `userAccountControl`. Two entries for one subject are no answer (the values stay, stale).
- The LDAP Test also lists the attribute names of the test person's entry (a read of the types only), the names that can hold a secret left out, so an admin can map from them.

### 2.4 Where values are kept: in memory only

- **One table** in the gateway (`signin/people.rs`), keyed by `(method id, subject)`: a record that moves to another name keeps its entry. Each entry is tied to the record's generation and to a mark of the mapping it was read under; a read under another generation or mapping is not given out and is dropped.
- **Never stored or sent elsewhere.** Values are never in the WAL, the snapshot, the audit, a log line, a session token, a `ptok`, a backup, the standby, an upstream or a token for a downstream site. `AttrValue` and the raw LDAP and claim maps print no value in `Debug`.
- **Dropped at once** when the person's sessions end for any reason the audit records (`SessionsEnded`: the IdP refused, gone from the directory, no role left, a role by hand ended, an admin signed them out, the method was turned off), when the user is removed, when the method is removed, and when its mapping changes. A sweep every minute drops any entry that no longer matches a record.
- **A restart drops all values.** The gateway is opened once per process, so a router rebuild keeps them. A promoted standby starts with an empty table.

### 2.5 Freshness

**When values are set**: a company sign-in (the OIDC callback, an LDAP password sign-in), an OIDC re-check with an ID token or UserInfo.

**Refill on read.** When `GET /api/me` finds no entry for a company account whose method maps attributes:
- LDAP: the look-up by subject, with the method's `timeout_s`.
- OIDC with a sealed refresh token: the person's re-check runs now (the same code as the timer, so a rotated refresh token is stored and a refused one ends the sessions).
- OIDC without a refresh token, or a method turned off: `unavailable` until the next sign-in.
- One refill per person at a time, at most 4 per method, 5 min after a failure, 30 s at most. `/api/me` waits at most 2 s, then answers with what it has (`loading`).
- An admin's look at a user page starts no refill.

**One refresh at a time for each person, the timer included.** The timer, the refill and the re-reads go through one guard per person. After it takes the guard, the re-check reads the record again and skips the refresh when `checked` or the sealed refresh token changed since its copy: another caller has refreshed. An IdP that rotates refresh tokens never sees one token twice (a test with a mock IdP that refuses a reused token).

**LDAP age.** LDAP values older than 24 h are read again on the person's next `/api/me`, in the background; that answer gives the old values with their `attrs_at`.

**When an attribute is gone**: a read that answers replaces the set (a mapped claim that is no longer there is removed). With no answer (the IdP or directory down, UserInfo unreadable) the old set stays and the state is `stale`. A refresh answer without an ID token is no failure: the set and `attrs_at` stay.

**A person gone from the directory (owner decision 2026-12-08).** When a refill's look-up finds no entry, or a disabled one:
- with a stable subject (`objectGUID` or `entryUUID`), the person is gone: their sessions end (`not_in_directory`, `disabled_in_directory`), as a failed sign-in does;
- with a DN subject, only the values go (`unavailable`): a renamed or moved entry has a new DN, and a look-up by name cannot be used (above). Both are tested.

**States** (`attrs_state`)

| State | Meaning |
|---|---|
| `none` | The account is local, or its method maps nothing. |
| `fresh` | The values are from a read that answered at `attrs_at`. |
| `stale` | The last read failed; the values are from `attrs_at`. |
| `loading` | No values yet; a read runs. |
| `unavailable` | No values, and no way to read them now. |

**Known gaps (accepted)**
- A device-key login (ADR 0050) never reaches the IdP; after a restart its values come from the refill.
- An IdP that cannot be reached after a restart gives `loading`, then `unavailable`. Pages show nothing in its place.
- Accepted because attributes never decide rights (§2.7).

### 2.6 Where values are shown

**`GET /api/me`** adds, for a person's own session (password, device or SSO; `Principal::is_person`):

```text
attrs:       {"department": "Packaging", "photo": "data:image/jpeg;base64,…"}   // only names with a value
attrs_at:    <unix s> | null
attrs_state: "none" | "fresh" | "stale" | "loading" | "unavailable"
```

- A local account gets `attrs_state: "none"`; local accounts have no attributes (owner decision).
- **Admins.** `GET /api/users/<name>` gets the same three fields from the table; the user list `GET /api/users` gets nothing new, so there is no bulk export of personal data.
- **Never here.** The MCP `whoami` (the remote connector and Claude Desktop) shows no attribute: it would send personal data to an LLM provider (owner decision; a test fills the table and checks `whoami`). The WebSocket, the session token and `ptok` never carry attributes.
- **Names.** In docs and UIs, mapped attributes are `user.attr.<name>`; a mapped `roles` is `user.attr.roles`, never `user.roles`.
- **The viewer (ADR 0057).** A `/user` data-model root for genui views is not built here; it is the next step for the viewer.
- **HTML pages (ADR 0058).** A page's manifest `user: [...]` and `wyrm.user()` in `wyrm-bridge/1` wait for ADR 0058, which is not built.

A page that hides a control because of an attribute only changes what the page shows. The gateway and the responders still check rights on every write.

### 2.7 Attributes never decide rights (owner decision 2026-12-08)

No attribute becomes a role, a grant or a `ptok` claim, now or later. The reasons:

1. **A value can change outside the site's control.** The provider's admins can change it, and some providers let people edit parts of their own profile.
2. **Microsoft says not to** use `preferred_username`, `email` or `upn` for authorization.
3. **A value is not always there.** Values are in memory only and can be `loading` or `stale`; rights would change with IdP reachability and restarts.
4. **It would need a spec change**: rights are roles → grants, resolved per request (ADR 0009) and carried in `ptok` (spec 04).
5. **The need is met.** Groups map to roles (`role_map`), and an admin can give roles by hand.

### 2.8 Privacy rules

1. **Opt-in.** With no mapping, nothing beyond ADR 0060 is read or kept. No defaults in the gateway.
2. **Read only what is mapped.** LDAP asks for the mapped names only; OIDC keeps only the mapped claims.
3. **No secrets**: the refusal lists of §2.2; the UserInfo access token is used once; distributed claims are never followed.
4. **No values in logs, at any level.** A message names the method, the attribute name and the reason (a test captures the gateway's log at TRACE and finds no value).
5. **No values in the audit.** An audit record names mapped attributes, never a value.
6. **Removal.** A removed user, method or mapping drops the values at once (§2.4). Nothing has to be erased from the WAL, the standby or backups.
7. **Values are untrusted text.** Studio shows them as text, a photo from its bytes.
8. **Values stay on this site.**

### 2.9 What Studio shows

- **Access › Sign-in, the method's inspector.** A fact *Attributes* (how many, from where, "kept in memory only") and *Picture hosts* when an image is mapped. A group **Attributes** after *Map*: one row per attribute (`name ← from`, its type; a click asks to remove it), *Add an attribute* (name, from, type, OIDC field, transform), *Suggest for a provider* (§2.10) and, for OIDC, *Where attributes come from* (ID token or UserInfo, and the picture hosts).
- **The test card.** The rows of the mapping as read (value, or the problem in words, and how many list values were left out); for OIDC the claims of the ID token; for LDAP the attribute names of the entry.
- **Access › Sign-in › Check a person** (an admin): the attributes the table holds, a photo, where they come from and when they were read.
- **Account › Security** (the person): *About you*, the same view of their own `/api/me`, read at the log-in.

### 2.10 Suggestions in Studio, not defaults in the gateway (owner decision 2026-12-08)

Studio adds the rows of a provider; the admin removes the ones not wanted. A row whose name is already mapped stays as it was. Nothing comes from the gateway: an upgrade must not start to read personal data that nobody chose.

| Provider | Rows | Source |
|---|---|---|
| Entra ID | `display_name`←`name`, `email`←`email`, `language`←`xms_pl`, `country`←`ctry` | ID token |
| Google | `display_name`←`name`, `email`←`email`, `domain`←`hd`, `photo`←`picture` (image) | ID token; picture host `lh3.googleusercontent.com` |
| Keycloak | `display_name`, `email`, `given_name`, `family_name`, `language`←`locale`, `phone`←`phone_number` | ID token |
| Okta | as Keycloak | UserInfo (the org authorization server) |
| Active Directory | `display_name`←`displayName`, `email`←`mail`, `phone`←`telephoneNumber`, `mobile`, `title`, `department`, `company`, `office`←`physicalDeliveryOfficeName`, `employee_id`←`employeeID`, `manager` (`rdn`), `language`←`preferredLanguage`, `photo`←`thumbnailPhoto` | the entry |
| OpenLDAP (`inetOrgPerson`) | `display_name`, `email`←`mail`, `phone`, `mobile`, `title`, `department`←`departmentNumber`, `employee_id`←`employeeNumber`, `manager` (`rdn`), `language`, `photo`←`jpegPhoto` | the entry |

### 2.11 No change to `spec/`

The gateway HTTP API is not in `spec/`. Attributes never go into `ptok`, `~meta`, `~val` or a key. The Dart side reads the new fields by name and ignores unknown ones, so an older Studio reads the new `/api/me`; `dart/wyrm_client/test/attr_types_test.dart` covers both.

## 3. Options considered

| Question | Options | Chosen | Why |
|---|---|---|---|
| Where values live | (a) in `Op::Company` in the users WAL; (b) in memory, with a refill; (c) in a sealed side file outside the WAL; (d) in the session token; (e) only in the client | (b) (owner) | (a) can never be erased and grows the WAL at every re-check. (c) survives a restart while the IdP is away, but needs removal rules in replication and backups. (d) bounds the token and makes values stale until it expires. (e) the client never sees the ID token or the directory entry. |
| How attributes are chosen | an explicit mapping; every claim passed through; a fixed set | an explicit mapping | Only what is needed, no secrets, the same names across providers. |
| Defaults | in the gateway; suggestions in Studio | suggestions in Studio (owner) | An upgrade must not start to read personal data. |
| Names | `user.<x>`; `user.attr.<x>`; `claims.<raw>` | `user.attr.<x>` | No shadowing of built-in names; pages do not depend on a provider's claim names. |
| UserInfo | always; never; per method | per method | An Okta org server needs it; Entra and Google do not, and it costs a request. |
| Photos | never; later; now, with a limit | now (owner) | 64 KiB, magic bytes, listed https hosts only. |
| LDAP freshness | read all people on a timer; read on use after 24 h | on use | No directory load for people who open no page. |
| Rights | attributes in grants; attribute → role at sign-in; never | never (owner) | §2.7. |

## 4. Consequences

**Good**
- No attribute value is ever in the WAL, the audit, a backup, the standby or a log. A person's values go when the person goes, or at the next restart.
- Sites that map nothing see no change; their methods keep their bytes and seed marks.
- No change to `spec/`; the API changes only by new fields.
- The gateway gets an LDAP look-up by subject, and the OIDC re-check gets a guard per person.

**Bad**
- After a restart or a promotion, attributes need the IdP or the directory; when it cannot be reached, pages show no values.
- With OIDC and no refresh token, there are no values until the person signs in again.
- After a restart, refills add some load on the IdP and the directory (bounded per person, per method and by the retry wait).
- Memory: at most 4 KiB per person plus one photo of 64 KiB, at most 32 MiB in all.

## 5. Owner decisions 2026-12-08

1. **Persistence:** values in memory only, never in the WAL, the users store, backups or replication. The mapping lives on the method record.
2. **Users SCHEMA 7 → 8**, with a compatibility test written first: a method without a mapping keeps its CBOR bytes and its seed mark.
3. **A person gone from LDAP:** their sessions end only when the subject is a stable id (`objectGUID`, `entryUUID`). A subject that fell back to the DN never ends sessions this way. Both tested.
4. **Local accounts:** no attributes.
5. **Photos now**, with a size limit: LDAP binary photos read as bytes; the OIDC `picture` URL fetched only from hosts the method lists (default none), https only, no redirects, the same size cap and type check, a short timeout. Recorded in §2.3 (64 KiB, 5 s, JPEG/PNG/WebP).
6. **MCP `whoami`** shows no attributes; a test checks it.
7. **Never attribute → role.** Attributes never decide rights (§2.7).
8. **Studio presets:** Entra, Google, Keycloak, Okta, Active Directory, OpenLDAP.
9. **`/api/me` gets `attrs`**; values are refreshed at the re-check; LDAP looks up by subject.
10. **The ADR 0058 `user: [...]` hook** is not built; it waits for ADR 0058.

## 6. As built (2026-12-08)

- **Gateway** (`crates/wyrm-gateway`): `signin/attrs.rs` (rows, checks, refusal lists, conversion, limits), `signin/people.rs` (the memory table, refills, the guard, UserInfo, pictures), `signin/ldap.rs` (`look_up_subject`, `SubjectKind`, the type-only read for the Test), `signin/web.rs` (bearer GET, picture fetch), users SCHEMA 8, `/api/me`, `/api/users/<n>`, the Test answers, the audit event `SignInAttributes`.
- **wyrmd**: `gateway.sign_in.methods[].attributes`, `attributes_from`, `picture_hosts` (`docs/operations.md`).
- **Dart** (`dart/wyrm_client`): `attr_types.dart`; `GatewayIdentity` and `GatewayUserDetail` get `attrs`, `attrsAt`, `attrsState`; `SignInMethodRecord.attributes`; the Test rows.
- **Studio**: §2.9, with the presets of §2.10 (`business/lib/wyrm/attr_presets.dart`).
- **Tests**: `crates/wyrm-gateway/tests/signin.rs` (OIDC through sign-in, re-check and refill; a refill and the timer without reusing a refresh token; LDAP refill by `entryUUID` and by DN; the gone rule both ways; UserInfo; pictures over TLS; values never on disk, in the audit or in the log; the mapping kept and cleared on edit), unit tests in `attrs.rs`, `people.rs`, `store.rs`, `signin.rs`, `mcp.rs`.
- **Not run live** yet against Keycloak, OpenLDAP, Entra ID, Active Directory, Google or Okta.
- **Not built**: the viewer's `/user` root (ADR 0057) and the HTML-page hook (ADR 0058).

## Sources

- OpenID Connect Core 1.0: https://openid.net/specs/openid-connect-core-1_0.html (§5.1, §5.3, §5.4, §5.6.2)
- Microsoft, ID token claims reference: https://learn.microsoft.com/en-us/entra/identity-platform/id-token-claims-reference
- Microsoft, Optional claims reference: https://learn.microsoft.com/en-us/entra/identity-platform/optional-claims-reference
- Google, OpenID Connect: https://developers.google.com/identity/openid-connect/openid-connect
- Okta, OAuth 2.0 and OpenID Connect overview: https://developer.okta.com/docs/api/openapi/okta-oauth/guides/overview/
- RFC 2798 (`inetOrgPerson`), RFC 4512 (attribute descriptions), RFC 4515 (filters)
