# Company sign-in (OIDC, LDAP) and Access › Sign-in

Boards (canvas row *Log in, part 3*, y 24880):
- `SignIn` (clickable: Entra → browser → in), `SignInWaiting`, `SignInWelcome`, `SignInNoRole`, `SignInAsked`, `SignInLdapDown`, `SignInIdpDown`, `SignInSsoOnly`;
- `SignInMethods` (Access › Sign-in, clickable: methods, Test, requests), `SignInLdap`, `SignInLocal`, `SignInRequests`.

Broker side: **ADR 0060** (proposed). This spec adds to `login.md` and `unlock-discover.md`; the hero, motion, probe and device unlock stay as they are there.

## 1. Log-in page

The page is built from `/api/info` `sign_in[]` and `local`, read by the probe (`login.md` §6) before any way to log in is shown (`login.md` §3.3): the page shows the ways this broker allows, not a list of their names.

| `/api/info` | What the form shows | Board |
|---|---|---|
| no methods, `local: on` | the form of `login.md`, unchanged | `Login` |
| OIDC method(s) + LDAP, `admins_only` | one button per OIDC method (light surface, `Sign in with <label>`, 46 high), divider `or with a password`, a two-way switch `<LDAP label>` / `Local administrator`, user + password, `Log in` (outlined while an OIDC button is the main way) | `SignIn` |
| LDAP only | switch + form; `Log in` primary | — |
| OIDC only, `admins_only` | the OIDC button, the line `Your browser opens. Studio never sees your company password.`, and a link `Local administrator account` that opens the form for local accounts only | `SignInSsoOnly` |
| `local: off` | no local tab, no link | — |
| `local` of a newer gateway, a mode this Studio does not know | as `local: on`: the local form stays offered and nothing is said of administrators; the gateway enforces its rule, and its refusal shows as below | — |

- **Kinds of account.** The switch decides `method` in `POST /api/login`. Its hint line says what to type: for LDAP, the Windows name with or without the domain; for local, *only administrators of <site> have local accounts*. The last kind used is remembered per gateway.
- **OIDC button** → `POST /api/sso/<id>/start` → the system browser (desktop) or ASWebAuthenticationSession / Custom Tabs (mobile) → `SignInWaiting`: a spinner card with three steps (browser opened, waiting for the IdP, session), the line that Studio never sees the company password, `Open the browser again` and `Cancel`. The return comes to `wyrm-studio://sso` (mobile, macOS) or a loopback port (Windows, Linux) → `POST /api/sso/exchange` → Welcome.
- **Welcome** (`SignInWelcome`) lists where the roles came from (`engineer · from the group OT-Engineers (Entra ID)`, `operator-line2 · added by admin on 3 Dec`) and how often it is checked again. The biometric offer of `unlock-discover.md` follows as for a password login. The *Welcome back* card says *via Entra ID* and opens the system prompt as before; when `reauth_days` is due it goes to the OIDC button instead of the password. **(proposed, #269)** No line of an OIDC account's *Welcome back* names a password: the fallback, removed, devices-off and unknown-device notices say `Sign in with <method>`, and a key never used reads `via <method>` alone. The days of a company account (OIDC or LDAP) are its method's `reauth_days`, which `/api/info` `sign_in[]` names since ADR 0060 amendment 4 (2026-12-22); a local account keeps `password_every_days` of the device policy (selector `fullSignInEveryDays`). Three texts use them: the `password_due` notice (`<site> asks for a sign-in with <method> every <n> days`), the fourth fact of the device-key offer (`<site> asks for a sign-in with <method> once every <n> days.`) and the policy line of Account › Security (`sign-in with <method> every <n> days` in place of `password every <n> days`). A gateway older than the amendment sends no `reauth_days`: the same three texts then name no number (`<site> asks for a fresh sign-in with <method>`, `… from time to time`), never the local accounts' days. One day reads as one: `every day`, `once a day`, `1 day` (ICU plurals; Ukrainian one/few/many). The account card never cuts the name or the host: both wrap. The last-used line stands at the right while it fits beside them, and under them when it does not. Goldens: `unlock_welcome_oidc`, `unlock_welcome_long`, `unlock_fallback_oidc`, `unlock_due_oidc`, `unlock_offer_company`, `unlock_app_company`, `access_users_source`, `system_access_requests` (`ui/test/goldens/company_signin_parts_test.dart`).
- **The idle lock of an OIDC account** shows its method's button where the password would be (`unlock_lock_oidc`). While that sign-in is being started or waits for the browser the button is busy and starts no second sign-in. From the press on the card offers `Cancel` beside `Log out`; until the browser is open it says `Opening the sign-in page of <method>…` (`unlock_lock_oidc_starting`), and an answer of the gateway after *Cancel* opens no browser and changes nothing. Once the browser is open the card says `Finish signing in with <method> in your browser. Studio unlocks when the browser comes back.` and offers `Open the browser again` too (`unlock_lock_oidc_waiting`); with a key on the computer too, a sign-in that runs keeps its button until it ends. Every way the session ends (`Log out`, *Sign out everywhere*, a device key the gateway refuses) and every session that begins stops the return channel and drops the attempt (`AppDependencies.endSso`).
- **A method of a kind this Studio does not know** (a `kind` in `sign_in[]` other than `oidc` and `ldap`, from a newer gateway) is neither a button nor a tab. The page says `<labels> needs a newer WYRM Studio.` under the ways it has (`sign_in_newer`), so a person whose only method it is sees why there is no way in. With no OIDC button the local form is open. The row never fails the reading of `/api/info`.

### Answers and their screens
| Gateway code | Screen |
|---|---|
| wrong user or password | as `login.md` (shake, one line, no hint of which part was wrong) |
| `directory_unreachable` | coral notice over the form `The <LDAP label> directory does not answer`, `plant could not reach the directory in 5 s. Your password was not checked.` and the ways left; the switch stays (`SignInLdapDown`) |
| `idp_unreachable` | the OIDC button disabled with a coral line under it: `plant cannot reach <OIDC label>.`; `Log in` becomes primary (`SignInIdpDown`) |
| `local_not_allowed` | under the password: `Only administrators of <site> log in with a local account here. Use <method labels>.` |
| `account_disabled` | `An administrator of <site> turned this account off.` |
| `name_clash` | `<name> is already a local account on <site>. Ask an administrator.` |
| `no_role` | `SignInNoRole` |

- **No role (`SignInNoRole`, `SignInAsked`).**
  - The screen shows the account card (name, method, the groups the IdP sent), the title `You have no role on <site> yet`, one paragraph, a message field (500 characters, shown to the admins), `Ask for access` (primary) and `Sign out`.
  - After asking, a teal card reads `Asked at <time>` with what happens next, and the session stays open. When an admin gives a role, Studio goes to Welcome by itself. When they decline, the card turns grey with `Declined by <admin>` and `Sign out`.
  - A request older than 7 days shows `Ask again`.

## 2. Access › Sign-in (`SignInMethods`)

A fifth tab in Access, between Users and Tokens (Roles · Users · **Sign-in** · Tokens · Audit). Admins only. The three-pane layout of Access: methods list, editor, *Check a person*.
- **Methods list.** One row per method (a kind tile `OIDC` / `LDAP` / `WY`, the label, `<kind> · <n> people`), then `Access requests` with a count badge. `+ Add ▾` opens OpenID Connect or LDAP.
- **OIDC editor.**
  - Title, kind pill, state pill (`on · last sign-in 2 min ago`), and `Test the connection`.
  - *Connection* rows:
    - the button label;
    - the issuer, with `discovery read <time> · <n> signing keys`;
    - the client ID;
    - the client secret (`set <date>`, an expiry note when the admin entered one, `Replace`);
    - the redirect URI to add in the IdP, with `Copy`;
    - the scopes;
    - the claims for the name and the groups;
    - how often it is checked again and signed in again.
  - *Groups → roles*: rows of group (name, id), people count, `→`, a role picker. `admin` gets a coral picker and a `reaches sys` tag. `+ Map a group` adds a row.
- **LDAP editor** (`SignInLdap`): the servers in order with TLS and CA, the service account and its password, the users base, the find filter (with a hint of the two name forms), how groups are read, the time-outs. `Test with a user` takes a name and an optional password.
- **Turn off / on** (ADR 0060 amendment 2): a *Run* group in the method's inspector. *Turn the method off* asks first (its button goes, its people are signed out, the method stays); *Turn the method on* asks nothing. An off method has an `off` tag in the table and an `off` pill (amber) in the inspector; its tests still run.
- **Test** results show in a card under *Connection*: one row per step with a mark and its time.
  - OIDC: amber `3 of 4 checked · finish with a real sign-in` until *Sign in as you to test* has run in the browser.
  - LDAP: teal `<name> would get <roles>`.
- **Local accounts** (`SignInLocal`): three radio cards.
  - `Everyone with a local account`.
  - `Administrators only` (the default once a company method exists).
  - `Nobody`, disabled with its reason while no LDAP method exists. With LDAP it is allowed, with the warning about Entra and no internet.
  - Below them, the list of local accounts with role and last use; a *break-glass* account says *never used*.
- **Requests** (`SignInRequests`):
  - One card per request: who, method and groups, when, the message in quotes, `Give <role ▾> for <until ▾>`, `Decline`, `Give the role`.
  - Answered cards fold into one line: `✓ Given viewer (no end) by admin · they are in`, or `Declined`.
  - A note under the list explains that roles given here are added by hand.
- **Check a person** (right pane): a name field → source and last sign-in, groups, roles from groups, roles added by hand (by whom, until when), effective roles and max level, devices. Buttons `Add a role by hand` and `Sign out everywhere`.
- **Users tab:** a `Source` column (`local`, `Entra ID`, `CORP`) and, for company users, *roles by hand* separate from *roles from groups* (read only). A company user has no `Set password`.
- **System attention panel:** `<n> people ask for access` (info) → Requests.
- **Staging.** Edits to methods and maps are staged in *Review and apply* like role edits. Secrets go at once: `Replace` sets them and nothing is staged. Saving needs step-up when it is on.

## 3. Calls
| UI | Call |
|---|---|
| Form, buttons | `GET /api/info` (`sign_in`, `local`) |
| OIDC | `POST /api/sso/<id>/start` → browser → `POST /api/sso/exchange` |
| LDAP, local | `POST /api/login {user, password, method}` |
| No role | `POST /api/access-request {message}`; answer on the session's socket |
| Access › Sign-in | `GET/POST/PUT/DELETE /api/sign-in/methods[/<id>]`, `POST …/<id>/test`, `PUT /api/sign-in/local`, `GET /api/access-requests`, `POST /api/access-requests/<id>/{give,decline}` |
| Check a person | `GET /api/users/<name>` (with `source`, groups, roles by hand) |

New state through `frx`:
- in `session`: `signInMethods` (list of a `SignInMethod` model), `localMode` (enum), `lastKind`;
- a substate `ssoAttempt` (`attempt`, `methodId`, `step`);
- a substate `signInAdmin` (methods, test result, requests).

Actions: `StartSsoAction`, `FinishSsoAction` (from the deep link or loopback service), `AskAccessAction`, `LoadSignInMethodsAction`, `SaveSignInMethodAction`, `TestSignInMethodAction`, `SetLocalModeAction`, `AnswerAccessRequestAction`.

The return channel: `app_links` for `wyrm-studio://`, and a loopback `HttpServer` service on `127.0.0.1` (one request, then closed) on Windows and Linux.

## 4. Checklist
- [x] Form built from `/api/info`: every row of the table in §1.
- [ ] OIDC through the system browser on macOS, Windows, Linux, iOS, Android; Cancel; Open again; a late return after Cancel is ignored. *Built and tested against fakes (`business/test/sign_in_test.dart`, `app/test/sign_in_flow_test.dart`); not yet run against a real IdP on each platform. Mobile opens the system browser with the `wyrm-studio://sso` scheme, not ASWebAuthenticationSession / Custom Tabs.*
- [x] LDAP with both name forms; every error code has its screen.
- [x] No role → ask → given (Studio goes in by itself) / declined / expired.
- [x] Welcome says where the roles came from; device unlock after SSO (the key is offered after the browser returns, as after a password); `reauth_days` sends to the OIDC button (the *Welcome back* card says *via <method>*; an OpenID Connect account gets its button instead of a password, and the sign-in names the device key so `password_due` clears). The days in `password_due`, the device-key offer and Account › Security are the method's `reauth_days` from `/api/info`; the idle lock of an OIDC account waits for the browser with a busy button, *Open the browser again* and *Cancel*; a method of an unknown kind is a line, not a failure.
- [x] Access › Sign-in: OIDC and LDAP editors, Test, groups → roles with the admin warning, local modes with `Nobody` rules, requests, Check a person, Users source column (a company account: *Roles by hand* opens Check a person, no Set password or Set roles), System's attention card `<n> people ask for access`.
- [x] `frx doctor`, `dart run tool/check_rules.dart`, `flutter analyze`; goldens for the 12 frames (compared on macOS by the CI job `studio-goldens`).
- [ ] Staging of method and map edits in *Review and apply* (§2): not built; edits are saved at once, in the audit, as the editor says.
