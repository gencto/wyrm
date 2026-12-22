# ADR 0060 — Company sign-in: OpenID Connect and LDAP in the gateway

Status: proposed; the gateway side is built (2026-12-05, "Amendment 1"), Studio is not (2026-12-05; owner decisions in "Decision" marked *owner*). Design: canvas row *Log in, part 3* (`SignIn*`, `SignInMethods`, `SignInLdap`, `SignInLocal`, `SignInRequests`). Studio side: `studio/docs/design/specs/company-signin.md`. Takes the OIDC item out of `docs/backlog.md` ("Platform: … the cloud profile (OIDC, …)").

Attributes beyond the name and the groups (display name, department, photo, …): ADR 0061.

## Context

The gateway knows only its own users: a name, an argon2id hash, roles, `disabled` and a generation (users store, SCHEMA 5). Sites that run a company directory want people to sign in with the account they already have, and want the person removed from the directory to lose access to the broker too. The owner asks (2026-12-05) for OpenID Connect and LDAP, and how the Studio log-in page behaves with them.

Two other gateway pieces stay as they are:
- **The gateway's own OAuth server** (`oauth.rs`, ADR 0041 stage B) serves `/mcp` clients. Here the gateway becomes an OIDC *client* of a company IdP. That sign-in page gets the same buttons (§5).
- **Device keys** (ADR 0050) still unlock a session after any first sign-in.

## Decision

### 1. Where: the gateway, nowhere else

Identity is turned into roles in one place, the gateway, which already mints a `ptok` per request from the user's roles (ADR 0009). The decisions below apply to every gateway client: Studio, the MCP connector, `wyrm-agent`, published views (ADR 0057) and the Dart/FFI clients.
- Studio and the other clients never talk to the IdP's token endpoint and never hold its tokens, the client secret or the LDAP service password.
- Downstream sites are unchanged. People sign in at the gateway they log in to; a downstream site sees `user:<n>@<site>` with grants rewritten (ADR 0018). SSO is configured only where people log in.

### 2. Methods

`gateway.sign_in` (runtime, in the users store, replicated to the standby; `wyrmd.json5` can seed it, §6). It holds a list of methods and the local-account mode.

**OIDC** `{id, kind: "oidc", label, issuer, client_id, client_secret (sealed), scopes, name_claim, groups_claim, recheck_h: 4, reauth_days: 30, role_map}`.
- The gateway is a confidential client: authorization code with PKCE S256, `state` and `nonce`. ID token checked against the issuer's discovered keys (RS256/ES256 only), plus `iss`, `aud`, `exp`, `nonce`.
- Discovery is read at start and every 24 h; the keys are read again when a `kid` is not known.
- Redirect URI: `<public_url>/api/sso/<id>/callback`. `gateway.public_url` is new, and falls back to `mcp.public_url`.
- `offline_access` gives a refresh token. The gateway keeps it sealed per user and calls the token endpoint every `recheck_h` hours: a refused refresh, or groups that no longer map to a role, end the person's sessions. Without a refresh token the person signs in again every `recheck_h`.

**LDAP** `{id, kind: "ldap", label, urls[], tls: "ldaps" | "starttls", ca_pem, bind_dn, bind_password (sealed), user_base, user_filter, groups: "memberOf" | "member", nested, timeout_s: 5, reauth_days: 30, role_map}`.
- Plain `ldap://` without StartTLS is refused off loopback (as `insecure_plaintext`).
- A sign-in goes through these steps:
  1. Search the user under the service account. The `{user}` in the filter is escaped per RFC 4515, and the name may be `olena.k` or `olena.k@<upn suffix>`.
  2. Bind as the found DN with the given password. An empty password is refused before any bind: an empty password is an unauthenticated bind, which many servers accept.
  3. Read the user's groups. With `nested`, Active Directory's `LDAP_MATCHING_RULE_IN_CHAIN` is used.
- Servers are tried in order, and each gets `timeout_s`.
- `ldap3` (Rust, rustls) is the client. The bind password is never logged, and the audit stores no password at all.

**Local accounts.** The users store's own records, unchanged. Mode `local: "on" | "admins_only" | "off"`:
- *owner:* the default is `admins_only` as soon as one company method exists, and `on` while there is none.
- With `admins_only`, a local account logs in only if it has the `admin` role.
- `off` is refused unless an LDAP method is configured. Entra or any IdP on the internet alone would lock everyone out of a plant with no internet; the error says so.

### 3. People and roles

1. **Records.** The first company sign-in creates a record `{name, source: "<method id>", subject, hash: none, roles_by_hand: [], gen}` (users SCHEMA 6). The name comes from `name_claim` / the LDAP user name, and must be unique across sources: a clash with a local name is refused with a message for the admin. `subject` is the IdP's `sub` or the LDAP entry's `objectGUID` / DN, so a renamed account stays the same person.
2. **Roles at every sign-in** = the roles from groups (`role_map`, read each time) ∪ the roles given by hand.
   - *owner:* an admin may add roles by hand on top of the groups. They stay when the groups change, have an optional end date, and are removed in Users.
   - Mapping a group to `admin` is allowed; Studio marks it *reaches sys*.
   - A role that does not exist is refused when the map is saved.
3. **No role.** A person whose groups map to nothing and who has no role by hand is signed in (their identity is known) and gets a session with no grants, which can do one thing: `POST /api/access-request {message ≤ 500}`.
   - *owner:* access requests exist.
   - A request lives 7 days, one at a time per person. Admins see it in Access › Sign-in › Requests and in the System attention panel, and answer `give {role, until?}` or `decline`.
   - The person's waiting screen is told the answer over its open session, so they get in without signing in again.
   - Audit: `access_requested`, `access_given`, `access_declined`.
4. **Disabled.** An admin can disable a company user like any user; the record keeps them out whatever the IdP says. Removing the record lets them come back as a new person with no roles by hand.
5. **Ending sessions.**
   - Every way out of the directory or the roles bumps the user's generation, which ends sessions, MCP tokens and device logins (`device_removed` is not used; device logins answer `password_changed` → in Studio *sign in again*). The triggers are:
     - a failed OIDC re-check;
     - an LDAP account that is not found or is disabled at the next sign-in;
     - a group change that leaves no role;
     - a role by hand reaching its end;
     - Disable;
     - Sign out everywhere.
   - `reauth_days` replaces `password_every_days` for company users: their device keys need a company sign-in that often.

### 4. Sign-in flows

- **OIDC from a native app** (RFC 8252):
  1. Studio calls `POST /api/sso/<id>/start {client: "studio", return: "wyrm-studio://sso" | "http://127.0.0.1:<port>/sso"}` and gets `{url, attempt}`. Only these two return forms are accepted, a loopback port being chosen by Studio.
  2. Studio opens `url` in the system browser. On iOS and Android it uses ASWebAuthenticationSession or Custom Tabs; never an embedded web view.
  3. The IdP returns to `/api/sso/<id>/callback`. The gateway checks `state` and trades the code, then redirects to the return address with a one-time `code` (60 s, single use, bound to `attempt` and to Studio's PKCE verifier).
  4. Studio calls `POST /api/sso/exchange {attempt, code, verifier}` and gets the same session as `/api/login`.
  5. The IdP's tokens never leave the gateway.
- **LDAP.** `POST /api/login {user, password, method: "<ldap id>"}`. Without `method`, the name decides: a local record first, then the LDAP methods in order. A failure answers one code for "wrong user or password" whichever check failed, plus distinct codes when nothing was checked: `directory_unreachable` and `idp_unreachable`.
- **Errors**, each with its own code so clients can say what happened:
  - `no_role` — signed in, no grants: the session can only ask;
  - `local_not_allowed` — a local account that is not an admin while the mode is `admins_only`;
  - `directory_unreachable`;
  - `idp_unreachable` — discovery or the token endpoint failed;
  - `account_disabled`;
  - `name_clash`.
- **Step-up** (ADR 0050 §1.3) for a company user is a device-key confirm, or a fresh company sign-in: OIDC with `prompt=login&max_age=0`, LDAP with the password again.

### 5. What clients are told

`GET /api/info` gains `sign_in: [{id, kind, label, icon: "microsoft" | "google" | "keycloak" | "generic" | "directory", reauth_days}], local: "on" | "admins_only" | "off"` (`reauth_days` since the amendment of 2026-12-22). No issuer, client id or server address is shown before login. The gateway's own OAuth sign-in page (`/oauth/authorize`, used by `/mcp` clients) shows the same buttons. A connector user signs in with the company account, and the consent page that follows is unchanged.

### 6. Configuration

- **Studio.** Access › Sign-in (admin, `config`; every change audited, with step-up when it is on). Studio:
  - adds and edits methods;
  - shows the redirect URI to register with the IdP;
  - sets secrets that are never shown again, only *set on* followed by the date;
  - maps groups to roles;
  - runs **Test** (§7);
  - chooses the local mode;
  - answers requests.

  Calls: `GET/POST/PUT/DELETE /api/sign-in/methods[/<id>]`, `POST /api/sign-in/methods/<id>/test`, `PUT /api/sign-in/local`, `GET /api/access-requests`, `POST /api/access-requests/<id>/{give,decline}`.
- **Seeding from `wyrmd.json5`** (automated installs): `gateway.sign_in.methods[]`, with secrets only as `client_secret_file` / `bind_password_file` (read once, then sealed in the store). Methods seeded this way are marked *from the config file*. Studio edits them like any other; a changed file wins at the next start and Studio says so.
- **Secrets** are sealed in the users store with a key derived from the state key, as the OAuth sealer does (`wyrm-gateway/sign-in/v1`), so the standby has them. They are never returned by any call.

### 7. Test

- **OIDC test:**
  1. read the discovery document and the keys;
  2. call the token endpoint with the client credentials to prove the secret: a `client_credentials` grant, or an `invalid_grant` answer to a dummy code, which still proves the client authenticated;
  3. report what only a real sign-in proves, the redirect URI. *Sign in as you to test* finishes it in the browser and shows the claims and groups that came back, with the roles they would give, without starting a session.
- **LDAP test** with a user name and an optional password. It connects to each server and checks the TLS chain, binds as the service account, finds the user and lists the groups with the roles they map to. With a password, it also binds as the user.
- Every step has its time. Nothing from a test is stored.

## Consequences

- Gateway:
  - `signin/{oidc,ldap,store,requests}.rs`, routes in `http.rs`, `/api/info` fields, `/oauth/authorize` buttons;
  - users SCHEMA 6: `source`, `subject`, `roles_by_hand` with ends, sealed refresh tokens;
  - re-check task, audit records.
- Dependencies:
  - `ldap3` with rustls;
  - an OIDC client without OpenSSL: `openidconnect` with `reqwest` + rustls, or a small in-crate client on the gateway's existing `hyper` + `ring` (JWS verify of RS256/ES256), chosen in the PR by size.
- `docs/security/threats.md` gains:
  - IdP mix-up (one issuer per method, `iss` checked);
  - open redirect (two return forms only);
  - LDAP injection (RFC 4515 escape);
  - empty-password bind;
  - replay of the one-time code.
- Tests:
  - OIDC against a mock IdP in process: discovery, keys rotation, code + PKCE, `nonce` reuse refused, refresh refused → sessions end;
  - LDAP against an in-process LDAP test server: search, bind, nested groups, empty password refused, injection in the name escaped, server down → `directory_unreachable`;
  - `local: admins_only` refuses a local operator;
  - `off` refused without LDAP;
  - `no_role` session can only ask;
  - give → the waiting session gets in;
  - a standby accepts a company sign-in configured on the active.

## Not decided here

- SAML (sites that have only SAML put an IdP that speaks OIDC in front of it).
- SCIM provisioning of users before their first sign-in.
- Kerberos / Windows integrated sign-in.
- Group-to-site mapping across many sites from a central broker (each gateway has its own map).

## Amendment 1 (2026-12-05): as built in the gateway

Built in `crates/wyrm-gateway/src/signin` (`store`, `seal`, `ldap`, `oidc` with `jws` and `web`, `sso`, `api`) and `signin.rs`; tests `crates/wyrm-gateway/tests/signin.rs`. Where the text above left a choice, or the build needed more than it says:

- **OIDC client: in-crate**, on the gateway's `hyper` + `tokio-rustls` + `ring` (discovery, keys, code and refresh grants, JWS verify of RS256 and ES256). `openidconnect` would bring `reqwest` and a second HTTP stack. Client authentication is `client_secret_basic`, or `client_secret_post` when the discovery document offers only that.
- **Start takes the client's PKCE challenge**: `POST /api/sso/<id>/start {client, return, challenge, device?, purpose?}`, `challenge` = S256 of the verifier the client later sends to `/api/sso/exchange`. The one-time code can only be bound to a verifier the gateway has seen a commitment to.
- **The callback always returns to the client**, also when the sign-in failed: the reason comes from `exchange` as a coded error. Two codes beside §4's: `sso_cancelled` (the IdP's `error`, e.g. the person closed the page) and `sso_refused` (the IdP's answer did not pass a check). A callback with no open attempt shows a plain page and redirects nowhere.
- **`purpose`** of a start: `login` (default), `test` (an admin's *Sign in as you to test*: `exchange` answers `{test: {subject, name, groups, roles, claims}}`, no session) and `confirm` (the step-up of §4: `prompt=login&max_age=0`, `auth_time` checked, `exchange` answers `{confirmed: true}`).
- **Told over the open session** (§3.3) is a long poll: `GET /api/access-request?wait=<s ≤ 25>&have=<state>` is held until the state changes. The WebSocket carries tree operations by key and a session without a role opens none.
- **A session without a role** reaches `GET /api/me`, `POST /api/me/sign-out` and `/api/access-request`; everything else answers `403 no_role`. The login answers `200 {session, exp, code: "no_role", groups}`.
- **Local modes are enforced on every request** (`Gateway::resolve`), so a mode change ends the sessions, device logins and MCP tokens it excludes. `local_not_allowed` is answered only after a right password. `off` needs an LDAP method that maps a group to a role with `config` on `sys`; that method cannot be removed while the mode is `off`.
- **Company accounts**: the account name is the part of the name before `@` (after `DOMAIN\`), in lower case. Roles from groups are `User.roles`; roles by hand are separate and only for company accounts (a local account's roles are set as before). A company account has no password here: `POST /api/users/<n>/password` and `/roles` refuse it. New calls: `GET /api/users/<n>`, `POST /api/users/<n>/hand-roles {role, until?}`, `DELETE /api/users/<n>/hand-roles/<role>`, `POST /api/users/<n>/sign-out`. Each row of `GET /api/users` names its `source` (`local`, or the method id, with `source_label` and `source_kind` while the method exists), for the `Source` column of Access › Users (2026-12-13).
- **Removed method**: its people keep their records and their sessions are refused.
- **OIDC without a refresh token** (an IdP that gives none): nothing to re-check with, so the session is refused `recheck_h` after the sign-in and the person signs in again.
- **Device keys**: a company sign-in counts as the password for registering a device; a device of a company account must see a full sign-in every `reauth_days` of its method (`password_due`).
- **LDAP settings beyond §2**: `tls: "ldaps" | "starttls" | "plain"` (plain only to a loopback address), `ca_pem`, `group_base`, `timeout_s`, and the filter placeholders `{user}` (the bare name) and `{login}` (as typed). OIDC has `ca_pem` for an IdP behind a private CA.
- **Seeding**: `gateway.sign_in.methods[]` with `client_secret_file` / `bind_password_file` / `ca_file`, `gateway.sign_in.local`, `gateway.public_url`. The store keeps a keyed mark of the file's method; only a file that changed since it was applied replaces what Studio edited.
- **Audit**: `sign_in` (add, edit, secret, remove, local, test), `access_requested`, `access_given`, `access_declined`, `sessions_ended` (with the reason).
- **The gateway's sign-in page** (`/oauth/authorize`): one button per OIDC method; an LDAP account types its name and password into the same form as a local one. After the IdP the consent page follows, unchanged in what it asks.

**Before sign-in**, `directory_unreachable` returns the method label and timeout, and `idp_unreachable` returns the method label. Server names stay in administrator diagnostics.

Live verification on 2026-12-06 used the gateway at `d983edd0` with Keycloak 26.3.3 and OpenLDAP from `osixia/openldap:1.5.0` on loopback. Keycloak completed the authorization-code flow with PKCE and a group claim mapped to `viewer`. The client read that role from `/api/me`. Replaying the exchange returned 401. The imported Keycloak user needed the `offline_access` realm role for the gateway's default scopes.

For OpenLDAP groups stored as `groupOfNames`, the method used `groups: "member"` and `nested: false`. A Raspberry Pi client signed in through an SSH tunnel and read its `viewer` role from the gateway. A wrong password returned 401. Stopping the directory returned 503 with `directory_unreachable` and no server address. The run covered the gateway API on loopback. The Studio screens, directory TLS and deployments with Entra ID or Active Directory still need verification.

## Amendment 2 (2026-12-08): a method can be turned off

The owner asked for a switch per method (2026-12-07). A method has `enabled` (absent: `true`) in `/api/sign-in/methods` and in `wyrmd.json5`; the users store keeps it as `off` (SCHEMA 7).

- **Off means offered to nobody.** The method is not in `/api/info` `sign_in`, not tried by `/api/login` (named or by the name), not started by `/api/sso/<id>/start` for `login` or `confirm`, not on the OAuth sign-in page, and not re-checked. Its map, its secret and its people's records stay.
- **Its sessions end** when it is turned off (`sessions_ended`, reason `method_off`), and a session of a method that is off is refused (`Gateway::resolve`). Turning it on again brings none back: people sign in again.
- **Tests still run.** *Test the connection*, *Test with a user* and *Sign in as you to test* work on a method that is off, so an administrator checks it before turning it on.
- **Local accounts count only methods that are on.** With no method on, the default mode is `on` again. With `local: "off"`, the last LDAP method that maps a group to an administrator role cannot be turned off, as it cannot be removed.
- **Nobody turns off the method of their own session**: the gateway refuses it, so an administrator cannot sign themselves and everyone of that method out by one click.
- **Audit**: `sign_in` with change `off` or `on`.
- **An edit keeps the state.** `PUT /api/sign-in/methods/<id>` without `enabled` leaves the method on or off, as it leaves the secret; only `POST` and the file read a missing `enabled` as on.
- **Stored bytes.** On is the nil value of the field and is not written, so a method that is on keeps the bytes (and a file method keeps the seed mark) it had before the field. A later field of a method follows the same rule, or the next start lets every file method win over Studio once.
- **A method taken out of the file stays** (decided 2026-12-08): the file adds and replaces methods, it never removes one, so a line deleted by mistake cannot lock people out at the next start. Removal is an explicit act: *Remove* in Studio, or `enabled: false` in the file before the line goes. `docs/operations.md` says so.
- **From the file**: `enabled: false` in `wyrmd.json5` is part of the method, so changing it in the file wins over Studio as any other row does. The file is not held by the turn-off guard (whoever edits it can also fix it), but `local: "off"` in the file is checked against the methods that are on, so a file that turns off the last LDAP method reaching an admin while asking for `off` stops `wyrmd` with `gateway.sign_in.local: …`.
- **Studio**: a *Run* group in the method's inspector, *Turn the method off* (asks first) and *Turn the method on*; an `off` tag in the table and an `off` pill in the inspector.

## Amendment 3 (2026-12-08): what the live run found

The live run of 2026-12-07 (Keycloak and OpenLDAP) found five gaps; the owner asked for all of them to be fixed at once.

- **Nested groups on a directory that is not Active Directory.** `LDAP_MATCHING_RULE_IN_CHAIN` exists only in Active Directory. With `nested: true`, a search for nested groups that finds nothing or is refused falls back to the direct groups (`memberOf`, else a `member` / `uniqueMember` / `memberUid` search). *Test with a user* marks the groups step `warning` when the groups were read that way ("turn nested groups off") and when the person has no group at all.
- **Steps the test cannot run.** *Test the connection* without a person marks *Find the user* and *Read the groups* `skipped` ("name a person to run it"), not failed. Step states are `ok`, `failed`, `pending`, `warning`, `skipped`; Studio draws `warning` as an amber ring.
- **A method taken out of the file stays** (Amendment 2).
- **Group names.** Studio shows an LDAP group by the value of its first RDN (`cn=OT-Engineers,ou=Groups,…` → `OT-Engineers`) in *Test with a user*, *Check a person*, the access requests and the no-role panel; the full DNs are in the tooltip. Names that are not DNs are shown as they are.
- **Where the roles come from.** `GET /api/me` of a company account adds `source`, `source_label`, `groups`, `group_roles` and `by_hand` (`role`, `by`, `at`, `until`), as `GET /api/users/<name>` gives them; a local account gets none of them. The Welcome says "`<roles>` from your groups in `<method>`" and one line per role by hand. MCP `whoami` does not carry them.
- **Find on this network.** Picking a found gateway (or trusting its CA) closes the list, so the full form with the company buttons shows (`unlock-discover.md` §4).

## Amendment 4 (2026-12-22): `reauth_days` in `/api/info`

- **Each row of `/api/info` `sign_in[]` carries the method's `reauth_days`** (#269): the days a device key of that method's people lasts before a full sign-in, which the gateway counts in place of `devices.password_every_days` (§3.5). A client had only the local accounts' number and showed it to company accounts too. It is a policy number, as `devices.password_every_days` in the same answer; the row still names no issuer, client id, server address, claim or group.
- **Clients.** A row without `reauth_days` comes from an older gateway: the client names no number of days for that method's people. A client reads a `kind` it does not know as an unknown kind and does not offer that method; the other rows still decode (`SignInOption` in `dart/wyrm_client`).
