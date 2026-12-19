import 'dart:convert';
import 'dart:typed_data';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/live/actions/set_live_values_action.dart';
import 'package:business/redux/live/actions/watch_keys_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/nodes/actions/set_children_action.dart';
import 'package:business/redux/services/answer_cache/answer_cache.dart';
import 'package:business/redux/session/actions/log_out_action.dart';
import 'package:business/redux/site/actions/save_answers_action.dart';
import 'package:business/redux/site/actions/switch_site_action.dart';
import 'package:business/wyrm/answers.dart';
import 'package:business/wyrm/decode/answer_cache.dart';
import 'package:business/wyrm/freshness.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/answer_book.dart';
import 'package:models/ca_pin.dart';
import 'package:models/freshness.dart';
import 'package:models/live_value.dart';
import 'package:models/node_detail.dart';
import 'package:models/node_info.dart';
import 'package:models/plain_entry.dart';
import 'package:models/plain_value.dart';
import 'package:models/quality.dart';
import 'package:models/site_answers.dart';
import 'package:models/site_choice.dart';
import 'package:models/site_relation.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show DevicePolicy, GatewayInfo, Perm, TypeCode;

import 'support/fake_wyrm.dart';

/// The answer cache (docs/design/specs/offline.md §3): what it writes,
/// what it reads back, whose it is, and what it never holds.
void main() {
  final now = DateTime.utc(2026, 12, 19, 12);
  LiveValue lv(PlainValue v, {DateTime? at}) =>
      LiveValue(time: at ?? now, value: v, quality: Quality.uncertain);

  group('the record', () {
    test('values of every wire kind, rows and choices read back', () {
      final book = AnswerBook(
        choices: const IListConst([
          SiteChoice(site: 'central'),
          SiteChoice(
            site: 'edge',
            relation: SiteRelation.downstream,
            parent: 'central',
            node: 'edge',
          ),
        ]),
        sites: IMap({
          'central': SiteAnswers(
            site: 'central',
            savedAt: now,
            values: IMap({
              'wy/central/a': lv(const PlainValue.number(1.5)),
              'wy/central/b': lv(const PlainValue.text('x')),
              'wy/central/c': lv(PlainValue.bytes(Uint8List.fromList([1, 2]))),
              'wy/central/d': lv(
                const PlainValue.map(
                  entries: IListConst([
                    PlainEntry(
                      key: 'k',
                      textKey: true,
                      value: PlainValue.flag(true),
                    ),
                  ]),
                  raw: {'k': true},
                ),
              ),
              // a value Studio made itself has no wire form: not kept
              'wy/central/e': lv(
                const PlainValue.other(text: 'x', type: 'X', raw: 'x'),
              ),
            }),
            rows: IMap(const {
              'wy/central/downstream/m': NodeInfo(
                key: 'wy/central/downstream/m',
                name: 'm',
                type: TypeCode.number,
                writable: Perm.write,
                hasChildren: true,
                choices: IListConst(['a', 'b']),
              ),
            }),
            order: const IListConst(['wy/central/downstream/m']),
            expanded: const ISetConst({'wy/central/downstream'}),
          ),
        }),
      );
      final back = answerBookOf(answersText(book), now: now)!;
      expect(back.choices, book.choices);
      final c = back.sites['central']!;
      expect(c.savedAt, now);
      expect(c.values.keys.toSet(), {
        'wy/central/a',
        'wy/central/b',
        'wy/central/c',
        'wy/central/d',
      });
      expect(
        c.values['wy/central/a'],
        book.sites['central']!.values['wy/central/a'],
      );
      expect(c.values['wy/central/b']!.quality, Quality.uncertain);
      expect(
        (c.values['wy/central/c']!.value as PlainValueBytes).bytes,
        [1, 2],
      );
      expect(c.values['wy/central/d']!.value.raw, {'k': true});
      expect(c.rows, book.sites['central']!.rows);
      expect(c.order, book.sites['central']!.order);
      expect(c.expanded, book.sites['central']!.expanded);
    });

    test('a site older than 7 days, another version or text that does not '
        'read is dropped', () {
      AnswerBook one(DateTime at) => AnswerBook(
        sites: IMap({'s': SiteAnswers(site: 's', savedAt: at)}),
      );
      final old = answersText(one(now.subtract(const Duration(days: 8))));
      expect(answerBookOf(old, now: now)!.sites, isEmpty);
      final fresh = answersText(one(now.subtract(const Duration(days: 6))));
      expect(answerBookOf(fresh, now: now)!.sites.keys, ['s']);

      final doc = jsonDecode(fresh) as Map<String, Object?>;
      expect(answerBookOf(jsonEncode({...doc, 'v': 99}), now: now), isNull);
      expect(answerBookOf('not json', now: now), isNull);
      expect(answerBookOf('[1]', now: now), isNull);
    });

    test('bounds: the newest values per site, no large value, the newest '
        'sites', () {
      final values = {
        for (var i = 0; i < AnswerBounds.values + 100; i++)
          'wy/s/p$i': lv(
            PlainValue.number(i),
            at: now.add(Duration(seconds: i)),
          ),
        'wy/s/big': lv(PlainValue.text('x' * (AnswerBounds.valueBytes + 1))),
      };
      final book = AnswerBook(
        sites: IMap({
          for (var i = 0; i < AnswerBounds.sites + 2; i++)
            's$i': SiteAnswers(
              site: 's$i',
              savedAt: now.subtract(Duration(minutes: i)),
              values: i == 0 ? IMap(values) : const IMapConst({}),
            ),
        }),
      );
      final back = answerBookOf(answersText(book), now: now)!;
      expect(back.sites.length, AnswerBounds.sites);
      expect(back.sites.containsKey('s${AnswerBounds.sites}'), isFalse);
      final kept = back.sites['s0']!.values;
      expect(kept.length, AnswerBounds.values);
      expect(kept.containsKey('wy/s/big'), isFalse);
      // the newest were kept
      expect(kept.containsKey('wy/s/p${AnswerBounds.values + 99}'), isTrue);
      expect(kept.containsKey('wy/s/p0'), isFalse);
    });

    test('the id names neither the gateway nor the user, and needs a CA '
        'code', () {
      final id = answerIdOf('AB12', 'user:admin')!;
      expect(
        pinnedCaCodeOf(Uri.parse('http://g:8445'), const IMapConst({})),
        isNull,
      );
      expect(id, isNot(contains('admin')));
      expect(id, isNot(contains('ab12')));
      expect(answerIdOf('ab12', 'user:admin'), id);
      expect(answerIdOf('ab12', 'user:bob'), isNot(id));
      expect(answerIdOf(null, 'user:admin'), isNull);
      expect(answerIdOf('', 'user:admin'), isNull);
    });

    test('at most 8 records are kept on one computer', () async {
      final disk = InMemoryKeyValueStorage();
      final records = AnswerRecords(disk);
      for (var i = 0; i < 10; i++) {
        await records.write('r$i', 't$i', now.add(Duration(minutes: i)));
      }
      expect(await records.read('r0'), isNull);
      expect(await records.read('r1'), isNull);
      expect(await records.read('r9'), 't9');
      expect(
        disk.values.keys.where((k) => k.startsWith('answers/')).length,
        8,
      );
      await records.delete('r9');
      expect(await records.read('r9'), isNull);
    });
  });

  group('in the app', () {
    const point = 'wy/central/downstream/m/a';
    const origin = 'https://plant.local:8445';
    // two CAs, DER in base64 (their bytes only matter for their hash)
    final caA = base64Encode(utf8.encode('the CA of plant'));
    final caB = base64Encode(utf8.encode('another CA'));
    late InMemoryKeyValueStorage disk;

    setUp(() => disk = InMemoryKeyValueStorage());

    /// Logs [user] in to [origin] with [pinned] as the CA pinned for it
    /// (none: system roots), the gateway claiming [claims] as its CA code.
    Future<Store<AppState>> logIn({
      String user = 'admin',
      String? pinned,
      String? claims,
      String password = 'pw',
      bool usePin = true,
      DateTime Function()? clock,
    }) async {
      final login =
          FakeLogin(
              session: FakeSession(
                baseUri: Uri.parse(origin),
                who: identityOf(
                  subject: 'user:$user',
                  site: 'central',
                  roles: const ['admin'],
                  max: 'config',
                ),
              ),
            )
            ..info_ = GatewayInfo(
              site: 'central',
              version: '0.1.0',
              tls: true,
              caFp: claims,
              devices: const DevicePolicy(enabled: true),
            );
      final s = fakeStore(login: login, settings: disk, clock: clock);
      final pin = usePin ? (pinned ?? caA) : null;
      if (pin != null) {
        s.dispatchSync(
          _Pins(CaPin(origin: origin, ca: pin, code: 'c', site: 'central')),
        );
      }
      await s.dispatchAndWait(SetGatewayAction(origin));
      await s.dispatchAndWait(SetUserAction(user));
      await s.dispatchAndWait(SetPasswordAction(password));
      await s.dispatchAndWait(LogInAction());
      return s;
    }

    Map<String, Object?> written() => {
      for (final e in disk.values.entries)
        if (e.key.startsWith('answers')) e.key: e.value,
    };

    Future<void> keep(Store<AppState> s) async {
      s.dispatchSync(SaveAnswersAction());
      await depsOf(s).answerCache.flush();
    }

    test('what a session showed comes back after a restart, stale until the '
        'site answers', () async {
      final first = await logIn();
      first
        ..dispatchSync(
          SetLiveValuesAction({point: lv(const PlainValue.number(42))}),
        )
        ..dispatchSync(
          SetChildrenAction(
            'wy/central/downstream',
            const IListConst([
              NodeInfo(key: 'wy/central/downstream/m', name: 'm'),
            ]),
          ),
        );
      await keep(first);
      expect(written(), isNotEmpty);

      final again = await logIn();
      expect(
        again.state.live.values[point]?.value,
        const PlainValue.number(42),
      );
      expect(again.state.live.values[point]?.time, now);
      expect(again.state.live.restored, contains(point));
      expect(again.state.nodes.table.keys, contains('wy/central/downstream/m'));
      expect(again.state.site.cachedAt.keys, ['central']);
      expect(siteFreshnessOf(again.state, 'central'), Freshness.stale);
      expect(freshnessOfKey(again.state, point), Freshness.stale);

      again.dispatchSync(
        SetLiveValuesAction({point: lv(const PlainValue.number(43))}),
      );
      expect(siteFreshnessOf(again.state, 'central'), Freshness.live);
      expect(freshnessOfKey(again.state, point), Freshness.live);
    });

    test(
      'answers kept again while still stale keep the time they were '
      'last live, so they are told as old and still go after 7 days',
      () async {
        var at = now;
        final first = await logIn(clock: () => at);
        first.dispatchSync(
          SetLiveValuesAction({point: lv(const PlainValue.number(42))}),
        );
        await keep(first);

        // six days on the site has not answered; Studio keeps it again
        at = now.add(const Duration(days: 6));
        final later = await logIn(clock: () => at);
        expect(later.state.site.cachedAt['central'], now);
        await keep(later);

        at = now.add(const Duration(days: 6, hours: 1));
        final again = await logIn(clock: () => at);
        expect(
          again.state.site.cachedAt['central'],
          now,
          reason: 'not renewed',
        );

        at = now.add(const Duration(days: 8));
        final week = await logIn(clock: () => at);
        expect(week.state.live.values.containsKey(point), isFalse);
        expect(week.state.site.cachedAt, isEmpty);
      },
    );

    test('a new session never sees what the one before kept in memory, '
        'whatever the order of close and open', () async {
      final cache = AnswerCacheService(
        listener: _NoSave(),
        records: AnswerRecords(disk),
        clock: () => now,
      );
      addTearDown(cache.dispose);
      await cache.open(null);
      cache.keep(SiteAnswers(site: 'central', savedAt: now));
      expect(cache.take('central'), isNotNull);
      // the next user opens without a close in between
      await cache.open(null);
      expect(cache.take('central'), isNull);
      cache.keep(SiteAnswers(site: 'central', savedAt: now));
      await cache.open(answerIdOf('ab12', 'user:bob'));
      expect(cache.take('central'), isNull);
    });

    test('another user, or another gateway, on the same computer sees '
        'nothing of it', () async {
      final first = await logIn();
      first.dispatchSync(
        SetLiveValuesAction({point: lv(const PlainValue.number(42))}),
      );
      await keep(first);

      final bob = await logIn(user: 'bob');
      expect(bob.state.live.values.containsKey(point), isFalse);
      expect(bob.state.site.cachedAt, isEmpty);

      final other = await logIn(pinned: caB);
      expect(other.state.live.values.containsKey(point), isFalse);
    });

    test('a gateway that claims the CA code of another gets none of its '
        'answers, and opens no record without a pin of its own', () async {
      final first = await logIn();
      first.dispatchSync(
        SetLiveValuesAction({point: lv(const PlainValue.number(42))}),
      );
      await keep(first);
      final before = written();
      // what the real gateway would tell: its CA code
      final realCode = pinnedCaCodeOf(
        Uri.parse(origin),
        IMap({origin: CaPin(origin: origin, ca: caA, code: 'c')}),
      );

      // another CA pinned for the origin, the gateway claiming plant's code
      final impostor = await logIn(pinned: caB, claims: realCode);
      expect(impostor.state.live.values.containsKey(point), isFalse);
      expect(impostor.state.site.cachedAt, isEmpty);

      // no pin at all (system roots): the claim opens nothing either
      final unpinned = await logIn(usePin: false, claims: realCode);
      expect(unpinned.state.live.values.containsKey(point), isFalse);
      expect(depsOf(unpinned).answerCache.id, isNull);
      unpinned.dispatchSync(
        SetLiveValuesAction({point: lv(const PlainValue.number(7))}),
      );
      await keep(unpinned);
      expect(written(), before);
    });

    test(
      'a gateway without a pinned CA keeps answers in memory only',
      () async {
        final s = await logIn(usePin: false);
        s.dispatchSync(
          SetLiveValuesAction({point: lv(const PlainValue.number(1))}),
        );
        await keep(s);
        expect(written(), isEmpty);
        expect(depsOf(s).answerCache.take('central'), isNotNull);
      },
    );

    test('a log out forgets what was kept for that user', () async {
      final first = await logIn();
      first.dispatchSync(
        SetLiveValuesAction({point: lv(const PlainValue.number(42))}),
      );
      await keep(first);
      expect(written(), isNotEmpty);

      await first.dispatchAndWait(LogOutAction());
      expect(written(), isEmpty);
      expect(depsOf(first).answerCache.take('central'), isNull);

      final again = await logIn();
      expect(again.state.live.values.containsKey(point), isFalse);
    });

    test(
      'no password, token, action answer, config or secret is written',
      () async {
        const secret = 'S3cret-Do-Not-Store';
        final s = await logIn(password: 'pw-$secret');
        s
          ..dispatchSync(
            SetLiveValuesAction({point: lv(const PlainValue.number(42))}),
          )
          ..dispatchSync(_Seed(secret));
        await keep(s);
        final text = jsonEncode(written());
        expect(text, contains('answers'));
        expect(text, isNot(contains(secret)));
        expect(text, isNot(contains('pw-')));
      },
    );

    test('a site switch keeps what the site left showed, and brings it '
        'back stale', () async {
      final s = await logIn();
      // a value a shown screen watches: it moves to the site viewed, and
      // the old site's value goes
      await s.dispatchAndWait(WatchKeysAction([point]));
      s
        ..dispatchSync(
          SetLiveValuesAction({point: lv(const PlainValue.number(42))}),
        )
        ..dispatchSync(
          SetChildrenAction(
            'wy/central/downstream',
            const IListConst([
              NodeInfo(key: 'wy/central/downstream/m', name: 'm'),
            ]),
          ),
        );
      await s.dispatchAndWait(SwitchSiteAction('edge'));
      expect(s.state.live.values.containsKey(point), isFalse);
      expect(s.state.nodes.table, isEmpty);
      expect(depsOf(s).answerCache.take('central')?.values.keys, [point]);

      await s.dispatchAndWait(SwitchSiteAction('central'));
      expect(s.state.live.values[point]?.value, const PlainValue.number(42));
      expect(s.state.nodes.table.keys, contains('wy/central/downstream/m'));
      expect(freshnessOfKey(s.state, point), Freshness.stale);
    });
  });
}

/// What the cache must never hold: a token, an action's answer, a node's
/// config with a secret param, an agent's secret names.
class _Seed extends Action {
  _Seed(this.secret);

  final String secret;

  @override
  AppState reduce() => state.copyWith(
    session: state.session.copyWith(token: 'token-$secret'),
    nodes: state.nodes.copyWith(
      results: IMap({
        'wy/central/downstream/m': IListConst(['answer-$secret']),
      }),
      detail: IMap({
        'wy/central/downstream/m': NodeDetail(
          key: 'wy/central/downstream/m',
          cfg: IMap({'password': 'cfg-$secret'}),
        ),
      }),
    ),
    assistant: state.assistant.copyWith(
      secrets: ISet({'secret-$secret'}),
    ),
  );
}

/// Pins [pin] for its origin, as a trust decision of the person would.
class _Pins extends Action {
  _Pins(this.pin);

  final CaPin pin;

  @override
  AppState reduce() => state.copyWith.discovery(
    pins: state.discovery.pins.add(pin.origin, pin),
  );
}

class _NoSave implements AnswerCacheServiceListener {
  @override
  void onSaveDue() {}
}
