import 'package:business/common/latest.dart';
import 'package:flutter_test/flutter_test.dart';

/// The order of the requests keeps a key only while a run of it has not
/// ended (#142 F1): a store that switched sites a thousand times holds
/// nothing of the sites it left.
void main() {
  const links = LatestKey(LatestRead.links, 'wy/plant');
  const opens = LatestKey(LatestRead.flowOpen, 'wy/plant');
  const reread = LatestKey(LatestRead.flowReread, 'wy/plant/dataflows/f');

  test('a key is dropped when its last run ends', () {
    final latest = Latest();
    final run = latest.start(links);
    expect(latest.held, {links});
    run
      ..keep()
      ..end();
    expect(latest.held, isEmpty);
    expect(latest.started(links), 0);
  });

  test('an older run still sees it was replaced and outdated', () {
    final latest = Latest();
    final older = latest.start(links);
    final newer = latest.start(links)
      ..keep()
      ..end();
    // the older one has not ended: the order is still there for it
    expect(latest.held, {links});
    expect(older.replaced, isTrue);
    expect(older.outdated, isTrue);
    expect(latest.newer(older), isNotNull);
    older.end();
    expect(latest.held, isEmpty);
    // ending twice gives nothing back twice
    newer.end();
    older.end();
    expect(latest.held, isEmpty);
  });

  test('a later request after the key was dropped is newer', () {
    final latest = Latest();
    final first = latest.start(links)..end();
    final second = latest.start(links);
    expect(second.token, greaterThan(first.token));
    expect(second.replaced, isFalse);
    expect(second.outdated, isFalse);
    second.end();
    expect(latest.held, isEmpty);
  });

  test('a run that holds another order keeps it until it ends', () {
    final latest = Latest();
    final open = latest.start(opens);
    final read = latest.start(reread, holding: opens);
    final asked = latest.started(opens);
    // the open ends while the read runs: the read still finds the order of
    // the opens as it was when it began
    open.end();
    expect(latest.started(opens), asked);
    expect(latest.held, contains(opens));
    // a later open is seen as newer by the read
    latest.start(opens).end();
    expect(latest.started(opens), greaterThan(asked));
    read.end();
    expect(latest.held, isEmpty);
  });

  test('a failed run hands its failure to whoever waits for it', () async {
    final latest = Latest();
    final older = latest.start(links);
    final newer = latest.start(links);
    final waits = latest.newer(older)!;
    newer.end(StateError('gone'));
    await expectLater(waits, throwsStateError);
    older.end();
    expect(latest.held, isEmpty);
  });
}
