// ADR 0062: a refused subscription or list is final for the life of the
// grants. It is not asked again when other keys change; it is asked again
// on Try again, when it leaves the set and comes back, on a new session and
// when the grants change. A lost broker still retries.

import 'package:business/redux/services/live_lists/live_lists.dart';
import 'package:business/redux/services/live_values/live_values.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/live_value.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

class _Values implements LiveValuesServiceListener {
  final errors = <String>[];

  @override
  void onValues(Map<String, LiveValue?> changed) {}

  @override
  void onError(String key, Object error) => errors.add(key);
}

class _Lists implements LiveListsServiceListener {
  final errors = <String>[];

  @override
  void onChildren(String parent, List<Child> children) {}

  @override
  void onChild(String parent, Child child) {}

  @override
  void onRemoved(String parent, String name) {}

  @override
  void onListError(String parent, Object error) => errors.add(parent);
}

final _denied = WyrmException.of(Status.permissionDenied, 'permission denied');
final _lost = WyrmException.of(Status.disconnected, 'gone');

int _asked(FakeWyrmApi api, String op, String key) =>
    api.calls.where((c) => c.op == op && c.key == key).length;

Future<void> _turn() => Future<void>.delayed(Duration.zero);

void main() {
  group('LiveValuesService', () {
    test('a refused key is not opened again when other keys change', () async {
      final api = FakeWyrmApi();
      final l = _Values();
      final s = LiveValuesService(listener: l)..attach(api, ['a', 'sys/x']);
      await _turn();
      api.subs['sys/x']!.addError(_denied);
      await _turn();
      expect(l.errors, ['sys/x']);
      expect(s.refused, {'sys/x'});
      // twenty other selections: the refused key stays closed
      for (var i = 0; i < 20; i++) {
        s.sync(['a', 'sys/x', 'b$i']);
      }
      expect(_asked(api, 'subscribe', 'sys/x'), 1);
      // Try again asks once more
      s.retry('sys/x');
      expect(_asked(api, 'subscribe', 'sys/x'), 2);
      await s.dispose();
    });

    test(
      'it opens again on leave-and-return, a new session and new grants',
      () async {
        final api = FakeWyrmApi();
        final s = LiveValuesService(listener: _Values())..attach(api, ['k']);
        await _turn();
        api.subs['k']!.addError(_denied);
        await _turn();
        s
          ..sync(const [])
          ..sync(['k']);
        expect(_asked(api, 'subscribe', 'k'), 2);
        api.subs['k']!.addError(_denied);
        await _turn();
        s.forgetRefusals();
        expect(_asked(api, 'subscribe', 'k'), 3);
        api.subs['k']!.addError(_denied);
        await _turn();
        s.attach(api, ['k']);
        expect(_asked(api, 'subscribe', 'k'), 4);
        // a refused key that is no longer watched is not opened by a grants
        // change
        api.subs['k']!.addError(_denied);
        await _turn();
        s
          ..sync(const [])
          ..forgetRefusals();
        expect(_asked(api, 'subscribe', 'k'), 4);
        await s.dispose();
      },
    );

    test('a lost broker still retries', () async {
      final api = FakeWyrmApi();
      final s = LiveValuesService(
        listener: _Values(),
        retryEvery: const Duration(milliseconds: 10),
      )..attach(api, ['k']);
      await _turn();
      api.subs['k']!.addError(_lost);
      await Future<void>.delayed(const Duration(milliseconds: 40));
      expect(_asked(api, 'subscribe', 'k'), 2);
      expect(s.refused, isEmpty);
      await s.dispose();
    });
  });

  group('LiveListsService', () {
    test('a refused list stays closed until it is wanted again', () async {
      final api = FakeWyrmApi();
      final l = _Lists();
      final s = LiveListsService(listener: l)
        ..attach(api, ['wy/s/sys/history']);
      await _turn();
      api.lists['wy/s/sys/history']!.addError(_denied);
      await _turn();
      expect(l.errors, ['wy/s/sys/history']);
      for (var i = 0; i < 5; i++) {
        s.sync(['wy/s/sys/history', 'wy/s/dataflows/f$i']);
      }
      expect(_asked(api, 'list', 'wy/s/sys/history'), 1);
      s.forgetRefusals();
      expect(_asked(api, 'list', 'wy/s/sys/history'), 2);
      await s.dispose();
    });
  });
}
