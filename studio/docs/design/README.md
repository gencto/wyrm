# Design reference

`canvas/` is a snapshot of the **WYRM Studio design canvas** (Claude Design, version 77, 2026-11-13). The canvas itself is the source of truth; this copy is here so that people and agents working in `studio/` can read every screen and state without access to it.

The boards do not render on their own (they run inside the canvas). Read them as source:

- the markup is the layout, with every colour, size and spacing written out;
- the `<script type="text/x-dc">` block at the end holds each board's data and states (`renderVals()`): lists, labels, which controls are enabled when, what a click changes;
- `data-props` at the top of that block lists the props a board takes (`stage`, `tab`, `shape`, `startStep`, …); a storyboard frame is a small file that mounts a component with one set of props (`<dc-import name="LinkInstall" start-step="2" …>`);
- `canvas.json` places the boards in rows; titles say what each frame shows.

| Row | Boards | Studio |
|---|---|---|
| Log in | `Login` (clickable), `LoginSigning`, `LoginWrong`, `LoginUnreachable`, `LoginWelcome` | `specs/login.md` |
| App screens | `Main` (Explorer), `Flow` (Flows list), `Links`, `Sites`, `Access`, `System` | `docs/studio.md` §7.2–7.7 |
| Details | `Actions`, `ActionDetail`, `History`, `LinkInstall` (Add a link, clickable); `PackageInstall` is an earlier variant, not built | §7.3, §7.4, §7.7 |
| System | `System` (clickable tabs, in the app screens row), `SystemAvail`, `SystemAvailLag`, `SystemAvailNone`, `SystemLog`, `SystemMaint` | `specs/system.md` |
| Flow editor | `FlowBind`, `FlowTree`, `FlowSymbol`, `FlowRepeat` | §7.6 |
| Add a link, official | `AddLinkB00`, `AddLinkO1`–`O4`, `AddLinkB10` | §7.3 |
| Add a link, custom | `AddLinkC1`–`C4b` | §7.3 |
| Who controls what | `LinksRemote`, `LinksQuarantine`, `SitesChainQ`, `SitesStar`, `SitesTwoUp` | §7.2, §7.5 |
| Company sign-in | `SignIn` (clickable), `SignInWaiting`, `SignInWelcome`, `SignInNoRole`, `SignInAsked`, `SignInLdapDown`, `SignInIdpDown`, `SignInSsoOnly`, `SignInMethods` (clickable), `SignInLdap`, `SignInLocal`, `SignInRequests` | `specs/company-signin.md`, ADR 0060 |
| Unlock and find | `UnlockOffer`, `Unlock` (clickable), `UnlockPrompt`, `UnlockWindows`, `UnlockFallback`, `UnlockChanged`, `UnlockSignedOut`, `UnlockLinux`, `UnlockLock`, `UnlockStepUp`, `UnlockApp`, `UnlockPlatforms`, `Discover` (clickable), `DiscoverScan`, `DiscoverTrust`, `DiscoverNone` | `specs/unlock-discover.md`, ADR 0050 |
| Assistant | `AssistantAsk`, `Assistant` (clickable), `AssistantRun`, `AssistantDone`, `AssistantFailed`, `AssistantRights`, `AssistantDrawer` | `specs/assistant.md`, ADR 0049 |
| Design system | `DesignSystem` (tokens, type, components, scrollbars), `Icons`, `PropertySheet` | §6 |
| Trend chart | `Trend` (clickable: tooltip, zoom, marker, brush), `TrendHover`, `TrendZoomed`, `TrendPinned`, `TrendGap`; mounted by `History` | `specs/trend.md` |
| Errors | `ErrorKit`, `ErrorDialog` (clickable) with `ErrReach`, `ErrInput`, `ErrBusy`, `ErrGone`, `ErrBroker`, `ErrStudio`; `ErrorQuiet` (clickable) with `ErrorProblems`; `ErrorPanel` with `ErrorFatal` | `specs/errors.md` |
| GenUI views (page *GenUI views*, experiment) | `GenView` (clickable), `GenViewGenerating`, `GenViewChecks`, `GenViewRefine`, `GenViewKiosk`, `GenCatalog`; project and menu `GenProject`, `GenProjPump`, `GenProjPanel`, `GenProjPhone`, `GenProjPhonePump`, `GenProjKiosk`; style `GenStyle`, `GenStyleLight`, `GenStylePanelLight`, `GenStylePhoneLight`; samples in `genui/` | `specs/genui-views.md` |
| Updates and backups | `LinkUpdate` (+ `Progress`, `Done`, `RolledBack`), `LinkBackup`, `BrokerUpdate` (+ `Restart`, `Done`, `RolledBack`, `External`), `Backup` (clickable, + `Progress`, `Done`, `Restore`) | `specs/updates-backups.md`, ADR 0048 |
| App icon | `AppIcon` (variants, every platform; its images are canvas uploads, `/_blob/<id>`, copied here by name to `canvas/icon/`) | `specs/app-icon.md` |

Each frame is one golden test (`docs/studio.md` §9). When the canvas changes, refresh this folder in the same pull request as the code that follows it.

## The ground under a dialog (decided 2026-12-21, #269)

Every modal dialog dims the window with one token, `Shades.barrier` (ground/0 at 60 %). The theme names it (`dialogTheme.barrierColor` in `ui/lib/theme/common.dart`), and `showDialog` falls back to the theme, so an opener passes no `barrierColor` of its own. A colour passed by hand is a second copy that drifts when the token changes.

Not a modal dialog, and so not this rule:

- a menu opened as a dialog (account menu, node menu, flow menu) is anchored to what opened it and keeps the window visible: `Colors.transparent`;
- the error dialog has the scrim of its board, `Shades.errorBarrier` (`specs/errors.md`);
- the idle lock has the dimmer and blur of its board `UnlockLock` (`LockOverlay.dimmer`, `specs/unlock-discover.md`).

A drawn stand-in of a dialog that is not a route (the step-up over the shell, the flow progress popup) paints the same `Shades.barrier`.
