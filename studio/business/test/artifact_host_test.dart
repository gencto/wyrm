import 'dart:async';
import 'dart:convert';

import 'package:business/wyrm/artifacts/artifact_host.dart';
import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:business/wyrm/artifacts/artifact_rules.dart';
import 'package:business/wyrm/decode/artifact_wire.dart';
import 'package:fake_async/fake_async.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_artifact.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// The page is hostile code (ADR 0058): these tests are what it may try.
class _Frame implements ArtifactPage {
  final got = <Map<String, Object?>>[];
  final asked = <ArtifactAsk>[];
  final ends = <ArtifactEnd>[];
  Completer<bool>? person;
  var answer = true;

  @override
  void post(String message) =>
      got.add(jsonDecode(message) as Map<String, Object?>);

  @override
  Future<bool> ask(ArtifactAsk ask) {
    asked.add(ask);
    return person?.future ?? Future.value(answer);
  }

  @override
  void stopped(ArtifactEnd why) => ends.add(why);
}

class _App implements ArtifactApp {
  var project = true;
  var switchOn = true;
  final ran = <ArtifactWrite>[];
  ArtifactWritten result = const .done();

  @override
  Future<String> site() async => 's';

  @override
  bool get projectWrites => project;

  @override
  Future<bool> siteWrites() async => switchOn;

  @override
  Future<ArtifactWritten> run(ArtifactWrite write) async {
    ran.add(write);
    return result;
  }
}

const _html = '<p>plan</p>';

ValSample _sample(double v) =>
    ValSample('k', Sample(VFloat(v), t: 1700000000000000));

void main() {
  late FakeWyrmApi api;
  late _Frame frame;
  late _App app;
  late ArtifactHost host;
  var now = Duration.zero;
  var id = 0;

  ArtifactHost made({
    List<String> reads = const ['wy/s/downstream/plc/boiler/**'],
    List<String> writes = const [
      'wy/s/downstream/plc/boiler/setpoint',
      'wy/s/downstream/plc/pump/~act/start',
    ],
    List<String> queries = const ['dql:pumps'],
    bool allow = true,
    String bytes = _html,
  }) => host = ArtifactHost(
    artifact: ViewArtifact(
      file: 'plan.html',
      reads: reads.lock,
      writes: writes.lock,
      queries: queries.lock,
      allowWrites: allow ? artifactHash(_html) : null,
    ),
    html: bytes,
    page: frame,
    api: api,
    app: app,
    flushEvery: Duration.zero,
    elapsed: () => now,
  );

  setUp(() {
    api = FakeWyrmApi();
    frame = _Frame();
    app = _App();
    now = Duration.zero;
    id = 0;
    made();
  });

  Future<Map<String, Object?>?> ask(String op, Map<String, Object?> m) async {
    final n = ++id;
    host.receive(jsonEncode({'id': n, 'op': op, ...m}));
    await pumpEventQueue();
    return frame.got.where((g) => g['id'] == n).firstOrNull;
  }

  Map<String, Object?> values() => {
    for (final g in frame.got)
      if (g['ev'] == 'values') ...g['values']! as Map<String, Object?>,
  };

  List<String> subscribed() => [
    for (final c in api.calls)
      if (c.op == 'subscribe') c.key,
  ];

  group('keys', () {
    const outside = [
      'wy/s/downstream/plc/pump',
      'wy/s/downstream/plc/boilerx/t',
      'wy/s/sys/links',
      'wy/other/downstream/plc/boiler/t',
    ];
    const crooked = [
      'wy/s/downstream/plc/boiler/../pump',
      'wy/s/downstream/plc/boiler/./t',
      'wy/s/downstream/plc/boiler/*',
      'wy/s/downstream/plc/boiler/**',
      r'wy/s/downstream/plc/boiler/$*',
      'wy/s/downstream/plc/boiler/t*',
      'wy/s/downstream/plc/boiler/~val',
      'wy/s/downstream/plc/boiler/~act/x',
      'wy/s/downstream/plc/boiler/t?history=1',
      'wy/s/downstream/plc/boiler/t#',
      'wy/s/downstream/plc/boiler//t',
      'wy/s/downstream/plc/boiler/t/',
      '/wy/s/downstream/plc/boiler/t',
      'wy/s/downstream/plc/boiler/a\u202eb',
      'wy/s/downstream/plc/boiler/a\nb',
      '@/x/router/metrics',
      '',
    ];

    test('outside the patterns nothing is read', () async {
      await ask('subscribe', {
        'keys': [...outside, ...crooked, 'wy/s/downstream/plc/boiler/t'],
      });
      expect(subscribed(), ['wy/s/downstream/plc/boiler/t']);
      final told = values();
      for (final k in outside) {
        expect((told[k]! as Map)['error'], 'not_allowed', reason: k);
      }
      for (final k in crooked) {
        expect((told[k]! as Map)['error'], 'bad_key', reason: k);
      }
      for (final k in outside) {
        expect(
          (await ask('history', {'key': k, 'range': '1h'}))!['error'],
          'not_allowed',
        );
        expect((await ask('list', {'key': k}))!['error'], 'not_allowed');
      }
      for (final k in crooked) {
        expect(
          (await ask('history', {'key': k, 'range': '1h'}))!['error'],
          'bad_key',
        );
        expect((await ask('list', {'key': k}))!['error'], 'bad_key');
        expect((await ask('set', {'key': k, 'value': 1}))!['error'], 'bad_key');
      }
      expect(app.ran, isEmpty);
      expect(frame.asked, isEmpty);
      expect(
        api.calls.where((c) => c.op != 'subscribe' && c.op != 'meta'),
        isEmpty,
      );
    });

    test('a pattern that is none allows nothing', () async {
      made(
        reads: ['**', 'wy/**', 'wy/s/downstream/p*/x', 'wy/s/**/~val'],
        writes: ['**', 'wy/s/downstream/plc/**/~act/*'],
      );
      await ask('subscribe', {
        'keys': ['wy/s/downstream/plc/x'],
      });
      expect(subscribed(), isEmpty);
      final r = await ask('invoke', {
        'key': 'wy/s/downstream/plc/x',
        'action': 'go',
      });
      expect(r!['error'], 'not_allowed');
    });

    test('a list tells only what is readable or leads there', () async {
      await ask('list', {'key': 'wy/s/downstream/plc'});
      api.lists['wy/s/downstream/plc']!.add(
        ListRefreshed([
          for (final n in const ['boiler', 'pump']) Child(n, NodeMeta()),
        ]),
      );
      await pumpEventQueue();
      final told = frame.got.lastWhere((g) => g['ev'] == 'list');
      final children = (told['children']! as List).cast<Map<String, Object?>>();
      expect(children.map((c) => c['name']), ['boiler']);
    });

    test('a child tells its type by its name in the protocol, and whether it '
        'may be set', () async {
      await ask('list', {'key': 'wy/s/downstream/plc/boiler'});
      api.lists['wy/s/downstream/plc/boiler']!.add(
        ListRefreshed([
          Child(
            'sp',
            NodeMeta()
              ..ty = TypeCode.number
              ..writable = Writable.write,
          ),
          Child(
            'run',
            NodeMeta()
              ..ty = TypeCode.bool_
              ..writable = Writable.never,
          ),
        ]),
      );
      await pumpEventQueue();
      final told = frame.got.lastWhere((g) => g['ev'] == 'list');
      final children = (told['children']! as List).cast<Map<String, Object?>>();
      expect(children.map((c) => c['type']), ['number', 'bool']);
      expect(children.map((c) => c['writable']), [true, null]);
    });
  });

  group('values', () {
    test(
      'a value comes with its unit, and stops with the subscription',
      () async {
        const key = 'wy/s/downstream/plc/boiler/t';
        api.initial[key] = [_sample(81.5)];
        await ask('subscribe', {
          'keys': [key],
        });
        await pumpEventQueue();
        expect(values()[key], containsPair('v', 81.5));
        expect(values()[key], containsPair('q', 'good'));
        expect(values()[key], containsPair('t', 1700000000000));
        await ask('unsubscribe', {
          'keys': [key],
        });
        expect(host.following, isEmpty);
        expect(api.subs[key]!.hasListener, isFalse);
      },
    );

    test('the unit of a key let go meanwhile is not kept', () async {
      const key = 'wy/s/downstream/plc/boiler/t';
      api
        ..metas[key] = NodeMeta(unit: const TText('bar'))
        ..metaDelay = const Duration(milliseconds: 20);
      await ask('subscribe', {
        'keys': [key],
      });
      await ask('unsubscribe', {
        'keys': [key],
      });
      await Future<void>.delayed(const Duration(milliseconds: 40));
      // The answer came for a key nobody follows: it is forgotten, so the
      // key is asked about again when it is followed again.
      api
        ..metas[key] = NodeMeta(unit: const TText('kPa'))
        ..initial[key] = [_sample(2)];
      await ask('subscribe', {
        'keys': [key],
      });
      await Future<void>.delayed(const Duration(milliseconds: 40));
      await pumpEventQueue();
      expect(api.calls.where((c) => c.op == 'meta'), hasLength(2));
      expect(values()[key], containsPair('unit', 'kPa'));
    });

    test('a page off the screen gets no values until it is back', () async {
      const key = 'wy/s/downstream/plc/boiler/t';
      await ask('subscribe', {
        'keys': [key],
      });
      host.shown(on: false);
      api.subs[key]!.add(_sample(1));
      await pumpEventQueue();
      expect(values(), isEmpty);
      host.shown(on: true);
      await pumpEventQueue();
      expect(values()[key], containsPair('v', 1.0));
    });

    test('at most ${ArtifactLimits.keys} keys', () async {
      await ask('subscribe', {
        'keys': [
          for (var i = 0; i < ArtifactLimits.keys; i++)
            'wy/s/downstream/plc/boiler/p$i',
        ],
      });
      await ask('subscribe', {
        'keys': ['wy/s/downstream/plc/boiler/more'],
      });
      expect(host.following, hasLength(ArtifactLimits.keys));
      expect(
        (values()['wy/s/downstream/plc/boiler/more']! as Map)['error'],
        'too_many',
      );
    });
  });

  group('writes', () {
    const key = 'wy/s/downstream/plc/boiler/setpoint';
    Future<Map<String, Object?>?> set([Object? v = 60]) =>
        ask('set', {'key': key, 'value': v});

    test('are off, without a question, unless all three allow', () async {
      made(allow: false);
      expect((await set())!['error'], 'writes_off');
      made();
      app.project = false;
      expect((await set())!['error'], 'writes_off');
      app
        ..project = true
        ..switchOn = false;
      expect((await set())!['error'], 'writes_off');
      expect(frame.asked, isEmpty);
      expect(app.ran, isEmpty);
    });

    test('are off for other bytes than those they were allowed for', () async {
      made(bytes: '$_html<script>more()</script>');
      expect((await set())!['error'], 'writes_off');
      expect(frame.asked, isEmpty);
    });

    test('a wildcard never stands for an action, a value or `@`', () async {
      const node = 'wy/s/a/b';
      Future<Object?> run(String key, String action) async =>
          (await ask('invoke', {'key': key, 'action': action}))?['error'];
      for (final p in [
        'wy/s/a/b/*/*',
        'wy/s/a/*/*/*',
        r'wy/s/a/b/$*',
        'wy/s/a/b/**/~set',
        'wy/s/a/b/~act/*',
        'wy/s/a/b/~act/**',
        'wy/s/a/*/*/x',
        'wy/s/a/b/~act/go/x',
      ]) {
        made(writes: [p]);
        expect(await run(node, 'go'), 'not_allowed', reason: p);
        expect(
          (await ask('set', {'key': node, 'value': 1}))!['error'],
          'not_allowed',
          reason: p,
        );
      }
      for (final p in [
        'wy/s/a/*',
        'wy/s/a/**',
        'wy/s/a/b/**',
        node,
        'wy/s/a/b/~act/go',
        'wy/s/a/*/~act/go',
        'wy/s/a/**/~act/go',
      ]) {
        made(writes: [p]);
        expect(await run(node, 'go'), isNull, reason: p);
      }
      made(writes: ['wy/s/a/**/~act/go']);
      expect(await run(node, 'stop'), 'not_allowed');
      expect(await run('$node/c/d', 'go'), isNull);
      expect(await run('$node/~act', 'go'), 'bad_key');
      expect(
        (await ask('set', {'key': node, 'value': 1}))!['error'],
        'not_allowed',
      );
    });

    test('run after a yes, with the text of the host', () async {
      expect(await set('a\u202eb'), containsPair('ok', null));
      expect(frame.asked.single.key, key);
      expect(frame.asked.single.file, 'plan.html');
      expect(frame.asked.single.payload, r'"a\u202eb"');
      expect((app.ran.single as ArtifactSet).value, 'a\u202eb');
    });

    test('only what is declared: a key, or one action of it', () async {
      const pump = 'wy/s/downstream/plc/pump';
      final read = await ask('set', {
        'key': 'wy/s/downstream/plc/boiler/t',
        'value': 1,
      });
      expect(read!['error'], 'not_allowed');
      Future<Object?> run(String action) async =>
          (await ask('invoke', {'key': pump, 'action': action}))?['error'];
      expect(await run('stop'), 'not_allowed');
      expect(await run('start/../stop'), 'not_allowed');
      expect(
        (await ask('set', {'key': pump, 'value': 1}))!['error'],
        'not_allowed',
      );
      expect(await run('start'), isNull);
      expect(app.ran, hasLength(1));
    });

    test('one at a time', () async {
      frame.person = Completer();
      final first = await set();
      expect(first, isNull);
      expect((await set())!['error'], 'busy');
      expect(frame.asked, hasLength(1));
      frame.person!.complete(true);
      await pumpEventQueue();
      expect(app.ran, hasLength(1));
    });

    test('after ${ArtifactLimits.declines} noes nobody is asked', () async {
      frame.answer = false;
      for (var i = 0; i < ArtifactLimits.declines + 3; i++) {
        expect((await set())!['error'], 'declined');
      }
      expect(frame.asked, hasLength(ArtifactLimits.declines));
      expect(app.ran, isEmpty);
    });

    test('a large payload is refused', () async {
      expect((await set('x' * ArtifactLimits.written))!['error'], 'too_large');
      expect(frame.asked, isEmpty);
    });

    test('a yes after the frame is gone writes nothing', () async {
      frame.person = Completer();
      await set();
      host.end(.closed);
      frame.person!.complete(true);
      await pumpEventQueue();
      expect(app.ran, isEmpty);
    });

    test('a refusal of the broker is told', () async {
      app.result = const .refused(.denied);
      expect((await set())!['error'], 'denied');
    });

    test('a value JSON has no form for is refused with an answer', () async {
      for (final (n, body) in [
        (101, '"op":"set","key":"$key","value":1e999'),
        (102, '"op":"set","key":"$key","value":[-1e999]'),
        (
          103,
          '"op":"invoke","key":"wy/s/downstream/plc/pump",'
              '"action":"start","args":{"a":1e999}',
        ),
      ]) {
        host.receive('{"id":$n,$body}');
        await pumpEventQueue();
        expect(
          frame.got.where((g) => g['id'] == n).single['error'],
          'bad_request',
        );
      }
      expect(frame.asked, isEmpty);
      expect(app.ran, isEmpty);
      // The place for a write is free again.
      expect(await set(), containsPair('ok', null));
    });
  });

  group('work', () {
    List<String> keys(int n, [String tag = 'p']) => [
      for (var i = 0; i < n; i++) 'wy/s/downstream/plc/boiler/$tag$i',
    ];

    test('keys are counted, not messages: following and letting go in turn '
        'is refused past the budget', () async {
      var refused = 0;
      for (var round = 0; round < 20; round++) {
        final r = await ask('subscribe', {'keys': keys(ArtifactLimits.keys)});
        if (r!['error'] == 'busy') {
          refused++;
        }
        await ask('unsubscribe', {'keys': keys(ArtifactLimits.keys)});
      }
      expect(host.isOpen, isTrue);
      expect(refused, greaterThan(0));
      expect(subscribed().length, lessThanOrEqualTo(ArtifactLimits.asked));
      // A refused request did nothing, and is no reason to stop the page.
      expect(host.following, isEmpty);
      // It fills again with time.
      now += const Duration(seconds: 2);
      final later = await ask('subscribe', {
        'keys': keys(ArtifactLimits.askedPerSecond * 2),
      });
      expect(later, containsPair('ok', null));
    });

    test('a node to list is counted too', () async {
      await ask('subscribe', {'keys': keys(ArtifactLimits.keys)});
      await ask('unsubscribe', {'keys': keys(ArtifactLimits.keys)});
      await ask('subscribe', {'keys': keys(ArtifactLimits.keys)});
      final r = await ask('list', {'key': 'wy/s/downstream/plc/boiler'});
      expect(r!['error'], 'busy');
      expect(api.calls.where((c) => c.op == 'list'), isEmpty);
      // To let go costs nothing.
      expect(
        await ask('unlist', {'key': 'wy/s/downstream/plc/boiler'}),
        containsPair('ok', null),
      );
    });

    test('at most ${ArtifactLimits.metas} reads of a unit run at once, and '
        'every key gets its turn', () async {
      api.metaDelay = const Duration(milliseconds: 5);
      await ask('subscribe', {'keys': keys(40)});
      await Future<void>.delayed(const Duration(milliseconds: 100));
      expect(api.metaMaxInFlight, ArtifactLimits.metas);
      expect(api.calls.where((c) => c.op == 'meta'), hasLength(40));
    });

    test('a key let go before its turn is not asked about', () async {
      api.metaDelay = const Duration(milliseconds: 80);
      await ask('subscribe', {'keys': keys(40)});
      await ask('unsubscribe', {'keys': keys(40)});
      await Future<void>.delayed(const Duration(milliseconds: 200));
      expect(
        api.calls.where((c) => c.op == 'meta'),
        hasLength(ArtifactLimits.metas),
      );
    });

    test('a read nobody answers gives its place up', () {
      fakeAsync((time) {
        api.metaDelay = const Duration(days: 1);
        host.receive(
          jsonEncode({'id': 1, 'op': 'subscribe', 'keys': keys(20)}),
        );
        time.elapse(const Duration(seconds: 1));
        expect(
          api.calls.where((c) => c.op == 'meta'),
          hasLength(ArtifactLimits.metas),
        );
        time.elapse(ArtifactLimits.metaWait * 3);
        expect(api.calls.where((c) => c.op == 'meta'), hasLength(20));
        host.end(.closed);
        time.elapse(const Duration(days: 2));
      });
    });

    test('a stopped page asks about no more keys', () async {
      api.metaDelay = const Duration(milliseconds: 80);
      await ask('subscribe', {'keys': keys(40)});
      host.end(.closed);
      await Future<void>.delayed(const Duration(milliseconds: 200));
      expect(
        api.calls.where((c) => c.op == 'meta'),
        hasLength(ArtifactLimits.metas),
      );
    });

    test('the patterns read once allow what they allowed one by one', () {
      final a = ViewArtifact(
        file: 'plan.html',
        reads: [
          'wy/s/downstream/plc/boiler/**',
          'wy/s/downstream/*/status',
          'wy/**',
          'wy/s/downstream/plc/x/~act/go',
        ].lock,
        writes: [
          'wy/s/downstream/plc/boiler/setpoint',
          'wy/s/downstream/plc/pump/~act/start',
          'wy/s/downstream/plc/**/~act/*',
        ].lock,
        queries: ['dql:pumps', 'dql:a/b'].lock,
      );
      final gate = ArtifactGate(a);
      expect(gate.mayRead('wy/s/downstream/plc/boiler/a/b'), isTrue);
      expect(gate.mayRead('wy/s/downstream/knx/status'), isTrue);
      expect(gate.mayRead('wy/s/downstream/plc/x'), isFalse);
      expect(gate.mayRead('wy/s/storage/a'), isFalse);
      expect(gate.mayRead('wy/s/downstream/plc/boiler/~val'), isFalse);
      expect(gate.maySee('wy/s/downstream/plc'), isTrue);
      expect(gate.maySee('wy/s/storage'), isFalse);
      expect(gate.maySet('wy/s/downstream/plc/boiler/setpoint'), isTrue);
      expect(gate.maySet('wy/s/downstream/plc/pump'), isFalse);
      expect(gate.mayInvoke('wy/s/downstream/plc/pump', 'start'), isTrue);
      expect(gate.mayInvoke('wy/s/downstream/plc/pump', 'stop'), isFalse);
      expect(
        gate.mayInvoke('wy/s/downstream/plc/boiler/setpoint', 'any'),
        isTrue,
      );
      expect(gate.mayInvoke('wy/s/downstream/plc/pump', '~x'), isFalse);
      expect(gate.mayQuery('dql:pumps'), isTrue);
      expect(gate.mayQuery('dql:a/b'), isFalse);
      expect(gate.mayQuery('dql:other'), isFalse);
    });
  });

  group('reads', () {
    test('a query only when declared, and by its plain name', () async {
      api.invokes['wy/s/downstream/dql/pumps ▸ get_table'] = const [
        VMap({
          'columns': VArray([VStr('k')]),
        }),
      ];
      expect((await ask('query', {'query': 'dql:pumps'}))!['ok'], isNotNull);
      for (final q in ['dql:all', 'dql:../sys', 'pumps', 'dql:pumps/x']) {
        expect((await ask('query', {'query': q}))!['error'], isNotNull);
      }
      expect(api.calls.where((c) => c.op == 'invoke'), hasLength(1));
    });

    test('history needs a span that reads', () async {
      const key = 'wy/s/downstream/plc/boiler/t';
      for (final range in ['', '0h', '-1h', '1y', '1h&x=1', 5, null]) {
        expect(
          (await ask('history', {'key': key, 'range': range}))!['error'],
          'bad_request',
          reason: '$range',
        );
      }
      expect(
        (await ask('history', {
          'key': key,
          'range': '1h',
          'rollup': 'avg',
          'interval': '1m;x',
        }))!['error'],
        'bad_request',
      );
    });
  });

  group('messages', () {
    test('what does not read does nothing', () {
      final deep = '${'[' * 15000}${']' * 15000}';
      for (final m in [
        '',
        'null',
        '[]',
        '{}',
        '{"id":-1,"op":"hello"}',
        '{"id":"1","op":"hello"}',
        '{"id":1.5,"op":"hello"}',
        deep,
        '{"id":1,"op":"set","key":"k","value":$deep}',
      ]) {
        host.receive(m);
      }
      expect(frame.got, isEmpty);
      host
        ..receive('{"id":7,"op":"eval"}')
        ..receive('{"id":8,"op":"subscribe","keys":[1]}')
        ..receive('{"id":9,"op":"set","key":"a"}');
      expect(frame.got.map((g) => g['error']), everyElement('bad_request'));
      expect(host.isOpen, isTrue);
    });

    test('a flood ends the page and closes what it follows', () async {
      const key = 'wy/s/downstream/plc/boiler/t';
      await ask('subscribe', {
        'keys': [key],
      });
      for (var i = 0; i < ArtifactLimits.burst + 5; i++) {
        host.receive('{"id":$i,"op":"hello"}');
      }
      expect(frame.ends, [ArtifactEnd.flood]);
      expect(host.isOpen, isFalse);
      expect(api.subs[key]!.hasListener, isFalse);
      final count = frame.got.length;
      host.receive('{"id":1,"op":"hello"}');
      expect(frame.got, hasLength(count));
    });

    test('a steady page is not a flood', () {
      for (var i = 0; i < 2000; i++) {
        now += const Duration(milliseconds: 20);
        host.receive('{"id":$i,"op":"hello"}');
      }
      expect(host.isOpen, isTrue);
    });

    test('one message too long ends the page', () {
      host.receive('"${'x' * ArtifactLimits.messageLength}"');
      expect(frame.ends, [ArtifactEnd.flood]);
    });

    test('the layout comes after the hello, and when it changes', () async {
      const small = ArtifactLayout(
        width: 100,
        height: 50,
        density: .desktop,
        dark: true,
      );
      host.resized(small);
      expect(frame.got, isEmpty);
      await ask('hello', const {});
      host.resized(small);
      expect(frame.got.where((g) => g['ev'] == 'layout'), hasLength(1));
      expect(frame.got.last['theme'], 'dark');
    });
  });
}
