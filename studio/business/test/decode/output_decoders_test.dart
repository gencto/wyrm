import 'package:business/wyrm/decode/catalog_rows.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/outputs.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:logging/logging.dart';
import 'package:models/catalog_category.dart';
import 'package:models/catalog_row.dart';
import 'package:models/link_category.dart';
import 'package:models/link_direction.dart';
import 'package:models/output_row.dart';
import 'package:models/plain_value.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// The decoders of ADR 0056 (studio-rules §8): the `direction` of an
/// `attr.catalog` row, the rows of `attr.outputs` on `sys/upstream`, and
/// the leaves every output shows (`last_sent`, `backlog`, `status`). Each
/// shape decodes once, typed; a value of another shape names its field.
void main() {
  List<String> warnings() {
    final seen = <String>[];
    final sub = decodeLog.onRecord.listen((r) => seen.add(r.message));
    addTearDown(sub.cancel);
    Logger.root.level = Level.ALL;
    return seen;
  }

  group('direction of a catalog row', () {
    LinkDirection? of(Object? direction) => catalogRowOf(
      Value.from({'id': 'driver:x', 'direction': ?direction}),
    ).orWarn('test')?.direction;

    test('each wire word is its direction', () {
      expect(of('in'), LinkDirection.inward);
      expect(of('out'), LinkDirection.out);
      expect(of('both'), LinkDirection.both);
      expect(of('site'), LinkDirection.site);
    });

    test('none (a broker before ADR 0056) or a word not known: none', () {
      expect(of(null), isNull);
      expect(of('sideways'), isNull);
    });

    test('not a text: the row is invalid, named by its field', () {
      expect(
        catalogRowOf(Value.from({'id': 'driver:x', 'direction': 1})),
        const Invalid<CatalogRow>('catalog row', 'direction', 'not a text'),
      );
    });
  });

  group('outputRowsOf', () {
    test('no attr.outputs: null (a broker before ADR 0056)', () {
      expect(outputRowsOf(null), isNull);
      expect(outputRowsOf({'other': Value.from(1)}), isNull);
      expect(outputRowsOf({'outputs': Value.from(<Object?>[])}), isEmpty);
    });

    test(
      'rows in order, categories typed; `builtin` is not read (ADR 0074)',
      () {
        final rows = outputRowsOf({
          'outputs': Value.from([
            {
              'link': 'uns',
              'driver': 'uplink-mqtt',
              'builtin': true,
              'title': 'MQTT (UNS)',
              'category': 'Platforms',
              'direction': 'out',
            },
            {
              'link': 'pg',
              'driver': 'pkg:postgres',
              'builtin': false,
              'title': 'PostgreSQL',
              'category': 'History sync',
              'direction': 'out',
            },
            {
              'link': 'files',
              'driver': 's3',
              'category': 'Their own',
              'direction': 'both',
            },
          ]),
        })!;
        expect(rows.toList(), [
          const OutputRow(
            link: 'uns',
            driver: 'uplink-mqtt',
            title: 'MQTT (UNS)',
            category: CatalogCategory.known(LinkCategory.platforms),
          ),
          const OutputRow(
            link: 'pg',
            driver: 'pkg:postgres',
            title: 'PostgreSQL',
            category: CatalogCategory.known(LinkCategory.historySync),
          ),
          // no title: none (ui names it by its link); a category this
          // Studio does not know: as it came
          const OutputRow(
            link: 'files',
            driver: 's3',
            category: CatalogCategory.named('Their own'),
            direction: LinkDirection.both,
          ),
        ]);
      },
    );

    test('a row that is not one is left out and logged with its field', () {
      final seen = warnings();
      final rows = outputRowsOf({
        'outputs': Value.from([
          'not a row',
          {'title': 'no link'},
          {'link': 'a', 'driver': 3, 'direction': 'out'},
          {'link': 'b', 'title': 2, 'direction': 'out'},
          {'link': 'c', 'direction': 'in'},
          {'link': 'd'},
          {'link': 'ok', 'direction': 'out'},
        ]),
      })!;
      expect([for (final r in rows) r.link], ['ok']);
      expect(seen, [
        'attr.outputs: output row.: not a map',
        'attr.outputs: output row.link: missing',
        'attr.outputs: output row.driver: not a text',
        'attr.outputs: output row.title: not a text',
        'attr.outputs: output row.direction: not out or both',
        'attr.outputs: output row.direction: not out or both',
      ]);
    });
  });

  group('the leaves of an output', () {
    test('last_sent: a UTC time, none before the first delivery', () {
      expect(
        lastSentSampleOf(const PlainValue.text('2026-12-04T03:30:43Z')),
        Valid<DateTime?>(DateTime.utc(2026, 12, 4, 3, 30, 43)),
      );
      expect(lastSentSampleOf(null), const Valid<DateTime?>(null));
      expect(
        lastSentSampleOf(const PlainValue.text('')),
        const Valid<DateTime?>(null),
      );
      expect(
        lastSentSampleOf(const PlainValue.text('yesterday')),
        const Invalid<DateTime?>('output', 'last_sent', 'not a UTC time'),
      );
      expect(
        lastSentSampleOf(const PlainValue.text('2026-12-04T03:30:43')),
        const Invalid<DateTime?>('output', 'last_sent', 'not a UTC time'),
      );
      expect(
        lastSentSampleOf(const PlainValue.number(1)),
        const Invalid<DateTime?>('output', 'last_sent', 'not a text'),
      );
    });

    test('backlog: a whole number', () {
      expect(
        backlogSampleOf(const PlainValue.number(3)),
        const Valid<int?>(3),
      );
      expect(
        backlogSampleOf(const PlainValue.number(3.0)),
        const Valid<int?>(3),
      );
      expect(backlogSampleOf(null), const Valid<int?>(null));
      expect(
        backlogSampleOf(const PlainValue.number(-1)),
        const Invalid<int?>('output', 'backlog', 'not a whole number'),
      );
      expect(
        backlogSampleOf(const PlainValue.text('3')),
        const Invalid<int?>('output', 'backlog', 'not a whole number'),
      );
    });

    test('status and error: the link own words', () {
      expect(
        outputWordsSampleOf(const PlainValue.text('connected'), 'status'),
        const Valid<String?>('connected'),
      );
      expect(
        outputWordsSampleOf(const PlainValue.text(''), 'error'),
        const Valid<String?>(null),
      );
      expect(
        outputWordsSampleOf(const PlainValue.flag(true), 'status'),
        const Invalid<String?>('output', 'status', 'not a text'),
      );
    });
  });
}
