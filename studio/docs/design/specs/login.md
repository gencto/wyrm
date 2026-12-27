# Log in

Biometric unlock, the idle lock, step-up and finding brokers on the network are in `unlock-discover.md` (ADR 0050); sign-in with a company account (OpenID Connect, LDAP) in `company-signin.md` (ADR 0060).

Boards: `Login` (clickable: Log in plays the whole sequence), `LoginSigning`, `LoginWrong`, `LoginUnreachable`, `LoginWelcome`. Source: `../canvas/Login.dc.html` (the four frames mount it with `stage=…`). The boards predate the three steps of §3 (owner decision 2026-12-26): the hero, the motion, the fields of the last step and the welcome are theirs; the bar of steps, the list of brokers and the broker's card come from the clickable mockup of that decision and are held by the goldens. The page replaces the template's `LogInPage` layout; its fields and `LogInAction` stay.

## 1. Regions

| Region | Size | Background |
|---|---|---|
| Hero (left) | flex 1 1 560, min height 420, padding 40 × 48, right border `#1D2226` | radial gradient, ellipse 120 % × 90 % at 20 % 30 %: `#1A1511` → `#0E1113` at 60 % |
| Form panel (right) | 560 wide, padding 40 × 32, content centred, max width 460 | `#0E1113` |

Below 1080 px wide the hero goes on top (height 420) and the form under it; below 700 px the hero is 220 high with the mark and the logo only, headline 28 **(proposed)**.

**Owner decision 2026-11-09: no window frame on the desktop** (`docs/studio.md` §7.1). The top 40 px of the page (the hero's top padding, across the form panel too) drag the window; a double click there maximizes or restores. macOS: the native window buttons sit over the hero's top left corner, and the logo starts 20 lower (top padding 60) to stay clear of them. Windows and Linux: minimize, maximize and close are in the top right corner, over the form panel's top padding. The smallest desktop window is 1180 × 680, so the desktop always shows the hero beside the form; the stacked layouts are for the web and mobile.

## 2. Hero
Top to bottom, space-between:
1. Logo: mark 44 × 26 (the five circles of `ui/assets/svg/icons`' logo), `WYRM` Unbounded 700 18 letter-spacing 0.08 em, `Studio` 15 `#A3ABAF`.
2. The large mark (§4.3, 220 × 130), then the headline `Every device, link and site` / `in one living tree.` (40/600, line height 1.12, letter-spacing −0.02 em; the second line `#F3A766`), then `Browse what your brokers hold, add links, let devices in, connect sites and build flows. Nothing changes until you apply it.` (16, line height 1.6, `#A3ABAF`), gap 22, max width 520.
3. Legend (12 `#8E979C`): teal 14 × 2 line `values flowing` · ember line `commands` · `The animation is decoration; it stops when the system asks for less motion.`

Behind everything, the network (§4.1, §4.2), painted in a 900 × 900 space scaled to cover the hero (`BoxFit.cover`, centred). **Owner remark 2026-11-13:** in a wide, short hero the nodes move up into the text, so the network fades out under the logo, the text block and the legend (erased 20 px around each, edge blurred 14): a node or an edge never crosses a letter.

## 3. Three steps
**Owner decision 2026-12-26.** One form asked three questions at once: which broker, how to reach it, who you are. Now each is a step, and a step that has nothing to ask is passed by. **Owner decision 2026-12-27:** the look is the board's (`Main` of the log-in canvas), and a broker is one card whatever address it is reached at. `SelectLogin.pageStep` (`LogInStep`: `broker`, `way`, `signIn`) says which one shows; the welcome, the offer of a device key, the browser sign-in that waits and the account without a role come before it.

Over the steps a bar of three parts (3 high, radius 2, gap 8, 12 under it the names `Broker` · `Way` · `Log in`): ember up to the current one, whose name is `#ECE9E1`. The panel is 520 wide, padding 32, its column at most 440; gap 18 between the blocks. A page served by its own gateway (web) has no broker to pick: no bar and no `Change`.

A page whose broker is known opens on it (`OpenLogInAction`): its answer decides between the way and the log-in. With none known it opens on the list. `Change` (and `Another broker`) comes back to the list and drops the password, a refusal and a browser sign-in under way.

### 3.1 Broker
1. Title `Where do you log in?` (26/600), under it `Pick a broker. Its ways to log in show once it answers.` (`#A3ABAF`).
2. **Your brokers**: the last five that logged in, one row per broker (62 high, radius 10, fill `#161A1D`, border `#2F373D`, dot 8): the name 15/600 (its site once a person has logged in there, else the gateway's label), under it in 12 how it is reached, and at the right one note at most. A tap picks it.

| After a probe of its addresses (§6) | Dot | Line | Note |
|---|---|---|---|
| its own or its standby's address answers | teal | `local network · <n> ms` | `Touch ID` (ember) with a device key here |
| the address through Cloudflare answers | teal | `through Cloudflare · <n> ms` | the same |
| Cloudflare Access asks for a pass | amber | `through Cloudflare Access` | `needs a token` (amber) |
| a CA not trusted | amber | `certificate not checked yet` | none |
| nobody | coral | `no answer · last here <day>` | none |

3. **On this network**: brokers found that are not among the ones above; the search runs by itself while the list is open (`unlock-discover.md` §4), `Look again` at the right.
4. **Another address**: 46 high, mono 13, `Next` beside it (Enter does the same). The address is checked as it is typed and asked only on `Next`. With an address in it, `Add a standby gateway` opens a second field.

**An address typed without a scheme** is `https://`; on this computer (`localhost`, `127.0.0.0/8`, `::1`) it is `http://`, the only place where a gateway serves plain HTTP. An address typed with a scheme stays as it is.

**One broker, several addresses** (`broker_addresses.dart`, ADR 0080 amendment 2026-12-27). A broker has its main address, a standby, and the one through Cloudflare Tunnel that its gateway told a logged-in person (`/api/me` `tunnel`). Pins, device keys, the Access token and the last visit are kept under the main address, so one key opens the broker at home and through Cloudflare. A card, a key or an address typed joins another broker's only once the tunnel's address is proven to be the same gateway: the session opened on the main address is good there too, for the same user and site, and that gateway has the CA pinned for the main address. Until then the address is one more way to this broker, and a card of its own stays. All addresses are asked at once; the order of preference is main, standby, tunnel, and a preferred one that has not answered is waited for 1 s after another did. The row and the card always say which way was taken, before a password is typed.

**Gateway labels** (decided 2026-11-15; the boards show one gateway per host). The name of a broker in the list and on its card, and `<host>` in the first sign-in step (`Reaching <host>`), is the gateway's label (its site while it is a row just found on the network), made among the recent gateways and the one in the field (`gatewayLabel` in `business/lib/wyrm/gateway_label.dart`, selector `SelectLogin.gatewayLabels`). Gateways with the same origin are one gateway.
1. **Host:** the first label of a host name (`plant.local` → `plant`), an address whole (`127.0.0.1`). When another gateway has the same first label on another host, the whole host name (`plant.local`, `plant.example`).
2. **Port:** `:<port>` when the port is not the scheme's default (80 for `http`, 443 for `https`): `127.0.0.1:8445`, `plant:8446`. Always, the default too, when another gateway is on the same host: `plant:443` beside `plant:8443`. So five gateways on one computer read `127.0.0.1:8444` … `127.0.0.1:18449`. An IPv6 address with a port is in brackets (`[::1]:8445`).
3. **Scheme:** `http://` or `https://` first when another gateway has the same host and port.

The site names of the unlock prompts stay the short host: they name a site, not a gateway.

### 3.2 Way
Only what stands between Studio and the broker picked, one thing at a time, under the **broker's card** (as a row, with `Change` at the right; its border is amber or coral with its dot). In this order:

| What | Title | Under the card |
|---|---|---|
| a CA not trusted yet | `Check the certificate`, `This is your first log-in to this broker.` | the trust card (`unlock-discover.md` §4) |
| Cloudflare Access at the only address left | `A pass is needed`, `The broker is behind Cloudflare Access.` | the card of the service token (§6), under it `This is a pass to the address, not your log-in. Studio asks for your account next.` |
| no address of it answers | `The broker does not answer`, `Every address it has was asked.` | the coral card (§5): `Try again`, `Another broker` |
| its answer is awaited | `Asking the broker` | a spinner |

The coral card names each address with why it is silent; after a good probe that is what cut the log-in short. When one answered with an HTTP status (a redirect is named as such), the advice is to check the address, not that the broker may be restarting.

No user, password, company button or device unlock shows here: which of them the broker allows is not known yet. The cards are one widget (`WayCard`: amber or coral, title 14/600, buttons 46 high). One address that answers is enough to go on.

### 3.3 Log in
Title `Log in` with `The ways this broker allows.` (`This broker has one way in: your company.` when that is so), the broker's card, then only the ways this broker allows: the company sign-in (`company-signin.md` §1), the fields below, or *Welcome back* (`unlock-discover.md` §2). Field label 13 `#C5CBCE`, gap 8 to the field.

1. **User** and **Password** side by side: 46 high, radius 10, 15 px text; a show/hide eye button 36 × 36 inside the password; hidden text spaced 0.2 em.
2. `Remember the gateway and user on this computer` (checkbox 16, ember). Not on the board; kept, since without it nobody could turn it off.
3. **Log in**: 46 high, radius 10, ember `#E8893A`, ink `#0E1113` 15/600, or a quiet outline under a company button; while signing in: fill `#C9772F`, disabled, the crawl loader (§4.4) before the label `Signing in…`, and the bar (§4.5) along the bottom edge (3 high, `rgba(14,17,19,0.45)`).
4. While signing in, under the button, three steps (13): `Reaching <host>` · `Checking user and password` · `Reading your role and sites`: done = teal check, now = ember spinner and `#ECE9E1`, waiting = grey ring and `#5A6168`.

No footer: since 2026-12-27 the page says neither the TLS line nor the version (the version is in the account menu). **Owner decision 2026-11-08:** the page has no language or theme switchers. **Decided 2026-11-09 (owner):** they live in the account menu of the Studio top bar (the avatar: user and role, `Language` English / Українська, `Theme` dark / light, `Log out`; `docs/studio.md` §7.1); until a user logs in, the language and the theme stay as persisted.

## 4. Motion
All values from the board's CSS. Use one `AnimationController` per loop, `vsync` from the page; stop every loop when `MediaQuery.disableAnimationsOf(context)` is true (static frame: packets hidden, stars at 0.5, mark at rest, the loader dots still, the bar hidden, the step spinner a static ring).

| # | What | Duration | Curve | Details |
|---|---|---|---|---|
| 4.1 | **Packets** on the network edges | 4.8 s; every odd edge 7.5 s; every third edge starts 2.4 s in | linear, repeat | Each edge is a quadratic curve from node a to node b with control point (mid x, mid y − 40). A packet is a 3 px piece of the path, round caps, width 2.4; packets repeat every 160 px along the path and move 160 px per cycle (`PathMetric.extractPath(s, s + 3)` for `s = (k·160 + t·160) mod length`). Colour: teal, every fourth edge (`i % 4 == 3`) ember. The edge itself: `#2A2F33`, 1.2. |
| 4.1 | Nodes | — | — | Nine nodes at (150,640) (300,560) (470,610) (620,520) (770,600) (380,740) (560,760) (700,720) (240,780); edges 0–1, 1–2, 2–3, 3–4, 1–5, 5–6, 6–7, 2–6, 0–8, 8–5, 4–7. A node: ring r 8 stroke 1.6 on `#13171A` + core r 3; node 2 is the hub: r 11, core 4, ember; others: `i % 3 == 0` grey `#3A4249`, else teal. |
| 4.2 | **Stars** | 3.6 s | ease-in-out, repeat, reverse | 34 dots, `#252B30`, r 0.8–2.2, opacity 0.25 ↔ 0.9, each with its own delay 0–3.6 s. Seeded (LCG `seed = (seed·9301 + 49297) mod 233280`, seed 7) so the picture is the same every time. |
| 4.3 | **Mark: spine** | 1.6 s, once on open | ease-out | Path `M20 85 C45 50 65 45 70 45 S105 25 115 30 S155 40 165 55 S190 95 200 100`, stroke `#5A3E25` 2, drawn from 0 to full length. |
| 4.3 | **Mark: circles** | 3.2 s | ease-in-out, repeat | Circles (20,85,r14) (65,45,r17) (115,30,r20 filled) (165,55,r17) (200,100,r14), rings stroke 5 ember on `#0E1113`; each scales 1 → 1.18 → 1 and opacity 0.9 → 1 → 0.9 about its centre; delays 0, 0.25, 0.5, 0.75, 1.0 s. |
| 4.4 | **Crawl loader** (button and Welcome) | 1.1 s | ease-in-out, repeat | Five dots in a row, bottom-aligned; keyframes 0 %: y 0, scale 1, opacity 0.4 · 35 %: y −6, scale 1.28, opacity 1 · 70 %: y 0, scale 1, opacity 0.7 · 100 % = 0 %; delays 0, 0.11, 0.22, 0.33, 0.44 s. Button: sizes 6, 7, 8, 7, 6, gap 5, `#0E1113` filled. Welcome: 14, 17, 20, 17, 14, gap 10, rings 3 px ember, the middle one filled. One widget `WyrmLoader(size: .small | .large)`. |
| 4.5 | **Bar** | 1.4 s | ease-in-out, repeat | A strip 40 % of the track wide moves from −100 % to +250 % of its own width; clipped by the track. Welcome: track 260 × 4 `#1D2226`, strip a gradient transparent → ember → transparent. |
| 4.6 | **Rise** of the form and hero text | 0.6 s, once | cubic (0.2, 0.7, 0.2, 1) | Opacity 0 → 1, y +14 → 0; stagger 80 ms: title, the broker's card or the rows, the fields in their order, the button. |
| 4.7 | **Shake** on a wrong password | 0.45 s, once | linear keyframes | x: 0 → −1 (10 %) → 2 (20 %) → −4 (30 %) → 4 (40 %) → −4 (50 %) → 4 (60 %) → −4 (70 %) → 2 (80 %) → −1 (90 %) → 0. |
| 4.8 | **Spinner** | 0.9 s | linear, repeat | A 3/4 arc (`M12 3a9 9 0 1 0 9 9` in 24 × 24), stroke 2.4–2.6, round cap. |

## 5. States and what drives them

| State | Comes from | Shows |
|---|---|---|
| broker, way | `SelectLogin.pageStep` | §3.1, §3.2 |
| idle | the broker answered | §3.3 |
| signing | `LogInAction` running (`isWaiting`) | §3.3 items 3 and 4; the step moves on the action's progress: `Reaching` until the gateway answers TCP/TLS, `Checking` until `/api/login` answers, `Reading` until `me()` returns |
| wrong | `/api/login` answers 401 | password border `#5A3328`, the shake, `User or password is wrong. Ask an administrator to reset it; the gateway never sends it by mail.` (13 `#F0A28D`), focus back in the password |
| unreachable | connect error or no answer in 5 s | the step goes back to the way (§3.2) with the coral card (border `#5A3328`, fill `#1C1513`): `No answer from <broker>`, each address asked with its reason (`timed out`, `connection refused after 5 s`, `not on this network`), one line of advice, `Try again`, `Another broker` |
| welcome | login done, Studio preloading (`OpenTreeAction`) | the form fades out (200 ms), then: large loader, `Welcome, <user>`, `Opening the tree of <site>…`, the bar, the **preload steps** (§5.1) drawn as §3.3 item 4, and two lines from `me()` and the first list: `<role> on <site> · reaches <sites>` and `<n> links · <n> flows · <n> waiting in quarantine` (only the parts known). Leave for the Studio shell when the preload ends, shown at least 600 ms so it does not flash and at most 5 s |

### 5.1 Preload (owner decision 2026-11-08)
The board's welcome has no step list; the owner asked for one, so that moving between the tree, the flows and the links does not wait on the broker. `OpenTreeAction` reads, one after the other, and the welcome shows each as a step (`login.preload` = the step running, `login.preloadLate` = the steps that did not finish in time):

| # | Step | Reads | Done when |
|---|---|---|---|
| 0 | `Reading the tree of <site>` | live lists of `downstream` (opened in the tree, as before), `dataflows` and `storage` (listed, **not** opened: the tree looks as it did) | each list answered once (`nodes.listed`) |
| 1 | `Reading the flows` | `RetrieveFlowsAction` | it ends |
| 2 | `Reading the flow blocks` | `RetrieveBlockTypesAction` → `flows.blockTypes`, once per session and site; the flow editor opens from it | it ends (skipped when cached) |
| 3 | `Reading the links` | `RetrieveLinksAction` | it ends |
| 4 | `Reading the sites` | `RetrieveSitesAction` (the switcher) | it ends |

Timings: each step waits at most 2 s, the whole welcome at most 5 s (one deadline for all five) and at least 600 ms. A step that runs out of time goes on in the background and its line ends in `· later`, with an open grey ring. When the deadline comes before a step starts, that step and the ones after it start at once and Studio opens without them. Every preload read is quiet: a failure (no rights on `sys`, say) opens no dialog; the workspace that needs the data reads it again when it opens, and that read shows its errors as usual.

## 6. Gateway probe
When a broker is picked, when the page opens on one, on `Try again`, and for each of *Your brokers* when the list opens: a `GET <address>/api/me` without a session to each of its addresses (§3.1), timed. A 401 means the gateway is there. Anything else in 5 s: no answer. The address chosen is then read for `/api/info` (ADR 0050 §2.2): its ways to log in. An answer of a broker that is no longer the one picked changes its own row only.

**Cloudflare Access** (ADR 0080, no board): when Access answers in the gateway's place, the broker's dot and card are amber and the way (§3.2) shows the amber card (`AccessTokenCard`): `Access service token`, who gives it and that Studio keeps it, `Client ID`, `Client secret` and `Keep and go on`. With another address that answers, no token is asked for. With a good token the page goes on to the log-in, or *Welcome back*, by itself. A kept token that Access refuses shows the card again with the reason and `Forget the token`. The two texts are the card's draft: they go to `deps.accessTokens` (an owner-only file per gateway) and are never in the state.

*Your brokers* are the last five that logged in, from `storage`. `Remember` keeps the URL list and the user, never the password. A standby URL is stored with the main one as a comma list and logged in with `WyrmGateway.loginAny`.

## 7. Checklist
- [ ] Split layout with the sizes of §1; stacking below 1080 and 700
- [ ] Hero: logo, mark, headline (two lines, the second ember), text, legend; network behind it
- [ ] Packets, stars, mark spine and circles as §4.1–4.3, from the same coordinates
- [ ] The three steps with the words of §3: list, way, log-in; the bar; the broker's card with `Change`
- [ ] Button loader, bar, three live steps
- [ ] Wrong password: border, shake, message, focus
- [ ] Unreachable: the card with every address, Try again, Another broker
- [ ] Welcome with the large loader and the five preload steps (§5.1), leaving when the preload ends (≥ 600 ms, ≤ 5 s)
- [ ] One row per broker, whichever of its addresses answers
- [ ] Reduced motion: every loop stops
- [ ] Goldens (animations paused at t = 0 and at one fixed time): the brokers, asking, Cloudflare Access, idle, signing at step 2, wrong, unreachable, welcome
