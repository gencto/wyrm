import 'package:async_redux/async_redux.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/ca_pin.dart';
import 'package:models/known_broker.dart';
import 'package:models/panel_slot.dart';
import 'package:storage/storage.dart';

import 'redux/app_state.dart';
import 'redux/discovery/models/discovery_state.dart';
import 'redux/language/models/language_state.dart';
import 'redux/login/models/login_state.dart';
import 'redux/panels/models/panels_state.dart';
import 'redux/session/models/session_state.dart';
import 'redux/theme/models/theme_state.dart';
import 'redux/views/models/views_state.dart';
import 'redux/window/models/window_state.dart';
import 'wyrm/drafts/inbox.dart';
import 'wyrm/session.dart';
import 'wyrm/views/view_projects.dart';

/// AsyncRedux [Persistor] backed by the `storage` package ([KeyValueStorage]).
///
/// The store calls [persistDifference] (throttled) after state changes and
/// [readState] once on boot. Only the persisted slice (theme, language, the
/// last gateway URL and user, the recent gateways, the Remember choice, the
/// side panels' widths and the desktop window's frame) is stored — not the
/// whole state. With Remember off, the gateway, the user and the recent
/// gateways are deleted and not written again
/// (docs/design/specs/login.md §6).
///
/// The CAs pinned per gateway origin (ADR 0050 §2.3) are kept through
/// [PinnedCas] whatever Remember says: a pin is a trust decision the person
/// made after comparing a code, it holds no secret, and dropping it would
/// ask for the code again at every start
/// (docs/design/specs/unlock-discover.md, *Decided while building*).
///
/// The session token is not stored: a gateway session lives in the WebSocket
/// client of `AppDependencies`, which a restart does not bring back, so a
/// restored token would let the user into screens with no broker behind them.
/// The password is never stored (docs/studio.md §5.1).
class AppPersistor extends Persistor<AppState> {
  AppPersistor(this._storage);

  final BaseKeyValueStorage _storage;

  static const _themeKey = 'themeMode';
  static const _localeKey = 'locale';
  static const _gatewayKey = 'gateway';
  static const _userKey = 'user';
  static const _recentKey = 'recentGateways';
  static const _rememberKey = 'remember';

  /// The kind of account used last on each gateway (ADR 0060): one line
  /// per gateway, its origin, a space, the sign-in method's id.
  static const _lastKindKey = 'lastKind';

  /// What log-ins taught of the brokers in the recent list (`KnownBroker`):
  /// one line per broker, the origin of its main gateway, when, the origin
  /// behind Cloudflare Tunnel (`-` for none), `1` when that one is proven,
  /// the site.
  static const _knownKey = 'knownBrokers';

  /// One storage key per side panel. Spelled out rather than taken from
  /// `PanelSlot.name`, so renaming a slot does not drop what users stored.
  static const Map<PanelSlot, String> _panelKeys = {
    PanelSlot.explorerTree: 'panelWidth.explorer.tree',
    PanelSlot.explorerInspector: 'panelWidth.explorer.inspector',
    PanelSlot.flowPalette: 'panelWidth.flowEditor.palette',
    PanelSlot.flowInspector: 'panelWidth.flowEditor.inspector',
    PanelSlot.historyGroups: 'panelWidth.history.groups',
    PanelSlot.historyInspector: 'panelWidth.history.inspector',
  };

  /// The desktop window's frame (left, top, width, height), logical pixels.
  static const _windowKeys = [
    'window.left',
    'window.top',
    'window.width',
    'window.height',
  ];

  /// The key older builds kept the session token under; deleted on boot.
  static const _legacyTokenKey = 'token';

  @override
  Duration? get throttle => const Duration(seconds: 1);

  @override
  Future<AppState?> readState() async {
    final themeIndex = await _storage.get<int>(_themeKey);
    final locale = await _storage.get<String>(_localeKey);
    final user = await _storage.get<String>(_userKey);
    // An older Studio kept the field as typed, `user:password@` too: what
    // is read is cleaned, and written back clean at once (the state read
    // is the one persisted, so nothing else would write it again).
    final gateway = await _cleaned(_gatewayKey);
    final recent = await _cleaned(_recentKey);
    final remember = await _storage.get<bool>(_rememberKey);
    final lastKind = _kinds(await _storage.get<String>(_lastKindKey));
    final known = _brokers(await _storage.get<String>(_knownKey));
    final pins = await PinnedCas(_storage).read();
    // The projects are written where they are saved (`SaveViewProjectAction`),
    // never by the persistor; it only reads their list at the start.
    final projects = await ViewProjects(_storage).list();
    // The inbox too: `KeepDraftsAction` writes it.
    final inbox = await Drafts(_storage).read();
    await _storage.delete(_legacyTokenKey);
    final widths = <PanelSlot, double>{};
    for (final MapEntry(key: slot, value: key) in _panelKeys.entries) {
      if (_width(await _storage.get<Object?>(key)) case final w?) {
        widths[slot] = w;
      }
    }

    final frame = [
      for (final key in _windowKeys) _number(await _storage.get<Object?>(key)),
    ];
    final framed =
        frame.every((v) => v != null) && frame[2]! > 0 && frame[3]! > 0;

    if (themeIndex == null &&
        locale == null &&
        gateway == null &&
        user == null &&
        recent == null &&
        remember == null &&
        lastKind.isEmpty &&
        known.isEmpty &&
        pins.isEmpty &&
        projects.isEmpty &&
        inbox.next == 1 &&
        inbox.drafts.isEmpty &&
        widths.isEmpty &&
        !framed) {
      return null;
    }

    return AppState.initial().copyWith(
      theme: ThemeState(
        mode: ThemeMode.values[themeIndex ?? ThemeMode.dark.index],
      ),
      language: LanguageState(locale: locale ?? 'en'),
      login: LoginState(
        gateway: gateway,
        user: user,
        recent: _lines(recent),
        remember: remember ?? true,
        known: known,
      ),
      session: SessionState(lastKind: lastKind),
      discovery: DiscoveryState(
        pins: {
          for (final p in pins)
            p.origin: CaPin(
              origin: p.origin,
              ca: p.ca,
              code: p.code,
              site: p.site,
              connectTo: p.connectTo,
            ),
        }.lock,
      ),
      panels: PanelsState(widths: widths.lock),
      drafts: draftsStateOf(
        inbox,
        DateTime.now().toUtc().microsecondsSinceEpoch,
      ),
      views: ViewsState(projects: projectEntriesOf(projects)),
      window: framed
          ? WindowState(
              left: frame[0],
              top: frame[1],
              width: frame[2],
              height: frame[3],
            )
          : const WindowState(),
    );
  }

  /// A stored width, or null when it is missing or not a usable number.
  static double? _width(Object? v) =>
      v is num && v.isFinite && v > 0 ? v.toDouble() : null;

  /// A stored coordinate (it may be negative: a screen left of the main one).
  static double? _number(Object? v) =>
      v is num && v.isFinite ? v.toDouble() : null;

  @override
  Future<void> persistDifference({
    required AppState newState,
    AppState? lastPersistedState,
  }) async {
    if (lastPersistedState?.theme != newState.theme) {
      await _storage.put(_themeKey, newState.theme.mode.index);
    }

    if (lastPersistedState?.language != newState.language) {
      await _storage.put(_localeKey, newState.language.locale);
    }

    final before = lastPersistedState?.login;
    final now = newState.login;
    if (before?.remember != now.remember) {
      await _storage.put(_rememberKey, now.remember);
    }
    // Remember off: what was kept goes, and nothing is written in its place.
    final kept = before == null || before.remember;
    // The field as typed, and only while it holds addresses and nothing
    // else: a field with `user:password@` (whole, or a part of it while it
    // is typed) is never written; what was kept stays. Credentials have
    // their own fields and are never kept with the address.
    final gateway = now.gateway;
    if (!now.remember) {
      if (kept && before?.gateway != null) {
        await _storage.delete(_gatewayKey);
      }
    } else if (gateway != null &&
        (!kept || gateway != before?.gateway) &&
        gatewayProblemOf(gateway) == null) {
      await _storage.put(_gatewayKey, gateway);
    }
    await _putOrDelete(
      _userKey,
      kept ? before?.user : null,
      now.remember ? now.user : null,
    );
    await _putOrDelete(
      _recentKey,
      kept ? _clean(_joined(before?.recent)) : null,
      now.remember ? _clean(_joined(now.recent)) : null,
    );
    // Kept with the gateways it names: gone with Remember off.
    await _putOrDelete(
      _lastKindKey,
      kept ? _kindLines(lastPersistedState?.session.lastKind) : null,
      now.remember ? _kindLines(newState.session.lastKind) : null,
    );
    await _putOrDelete(
      _knownKey,
      kept ? _brokerLines(before) : null,
      now.remember ? _brokerLines(now) : null,
    );

    final pins = newState.discovery.pins;
    if (lastPersistedState?.discovery.pins != pins) {
      await PinnedCas(_storage).write([
        for (final p in pins.values)
          PinnedCa(
            origin: p.origin,
            ca: p.ca,
            code: p.code,
            site: p.site,
            connectTo: p.connectTo,
          ),
      ]);
    }

    final widthsBefore = lastPersistedState?.panels.widths;
    final widths = newState.panels.widths;
    if (widthsBefore != widths) {
      for (final MapEntry(key: slot, value: key) in _panelKeys.entries) {
        final w = widths[slot];
        if (w != widthsBefore?[slot]) {
          await (w == null ? _storage.delete(key) : _storage.put(key, w));
        }
      }
    }

    await _persistWindow(lastPersistedState?.window, newState.window);
  }

  /// The window's frame is written whole or not at all.
  Future<void> _persistWindow(WindowState? before, WindowState now) async {
    final frame = [now.left, now.top, now.width, now.height];
    if (frame.contains(null) ||
        (before?.left == now.left &&
            before?.top == now.top &&
            before?.width == now.width &&
            before?.height == now.height)) {
      return;
    }
    for (final (i, key) in _windowKeys.indexed) {
      await _storage.put(key, frame[i]);
    }
  }

  /// [text] (gateway fields, one per line) without the `user:password@` of
  /// any address in it.
  static String? _clean(String? text) =>
      text?.split('\n').map(gatewayFieldWithoutCredentials).join('\n');

  /// The value of [key] cleaned ([_clean]); written back when it was not.
  Future<String?> _cleaned(String key) async {
    final kept = await _storage.get<String>(key);
    final clean = _clean(kept);
    if (clean != kept) {
      await _storage.put(key, clean!);
    }
    return clean;
  }

  /// The recent gateways, one per line (a gateway is itself a comma list).
  static String? _joined(IList<String>? recent) =>
      recent == null || recent.isEmpty ? null : recent.join('\n');

  static IList<String> _lines(String? text) => text == null
      ? const IListConst([])
      : [
          for (final l in text.split('\n'))
            if (l.trim().isNotEmpty) l.trim(),
        ].lock;

  static String? _kindLines(IMap<String, String>? kinds) =>
      kinds == null || kinds.isEmpty
      ? null
      : [
          for (final MapEntry(:key, :value) in kinds.entries) '$key $value',
        ].join('\n');

  static IMap<String, String> _kinds(String? text) => {
    for (final l in _lines(text))
      if (l.split(' ') case [final origin, final method]) origin: method,
  }.lock;

  /// Only the brokers of the recent list: one that left it is forgotten. A
  /// site is the gateway's own word: one that would leave its line is not
  /// kept.
  static String? _brokerLines(LoginState? login) {
    final lines = [
      for (final r in login?.recent ?? const <String>[])
        if (parseGateways(r).firstOrNull?.origin case final origin?)
          if (login?.known[origin] case final b?
              when !b.site.contains(RegExp(r'[\r\n]')))
            '$origin ${b.at} ${b.tunnel ?? '-'} ${b.proven ? 1 : 0} ${b.site}',
    ];
    return lines.isEmpty ? null : lines.join('\n');
  }

  static IMap<String, KnownBroker> _brokers(String? text) => {
    for (final l in _lines(text))
      if (l.split(' ') case [
        final origin,
        final at,
        final tunnel,
        final proven,
        ...final site,
      ])
        origin: KnownBroker(
          site: site.join(' '),
          tunnel: tunnel == '-' ? null : tunnel,
          proven: proven == '1',
          at: int.tryParse(at) ?? 0,
        ),
  }.lock;

  Future<void> _putOrDelete(String key, String? before, String? now) async {
    if (before == now) {
      return;
    }
    await (now == null ? _storage.delete(key) : _storage.put(key, now));
  }

  @override
  Future<void> deleteState() => Future.wait([
    _storage.delete(_themeKey),
    _storage.delete(_localeKey),
    _storage.delete(_gatewayKey),
    _storage.delete(_userKey),
    _storage.delete(_recentKey),
    _storage.delete(_rememberKey),
    _storage.delete(_lastKindKey),
    _storage.delete(_knownKey),
    _storage.delete(_legacyTokenKey),
    _storage.delete(PinnedCas.key),
    for (final key in _panelKeys.values) _storage.delete(key),
    for (final key in _windowKeys) _storage.delete(key),
  ]);
}
