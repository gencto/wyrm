// The builder's page draft (docs/design/specs/views-builder.md, phase 5):
// edits of an A2UI document that stay an A2UI document.
import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/decode/view_draft.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/json_value.dart';

import 'support/view_samples.dart';

List<String> children(ViewPageDraft d, String id) =>
    childIdsOf(d.parts[id]!).toList();

List<Object?> cells(ViewPageDraft d, String id) =>
    d.parts[id]!.raw['cells']! as List<Object?>;

void main() {
  ViewPageDraft grid() => emptyGridPage('pump-station');

  (ViewPageDraft, String) add(ViewPageDraft d, String type, {String? into}) {
    final added = addPart(d, type, into: into ?? ViewPageDraft.root)!;
    return (added.draft, added.id);
  }

  test('an empty page writes two lines that read back the same', () {
    final d = grid();
    final text = pageDraftText(d);
    expect(text.trim().split('\n'), hasLength(2));
    expect(parseViewDoc(text).faults, isEmpty);
    expect(pageDraftOf(text), d);
  });

  test('a sample reads as a draft and writes back with every part', () {
    final d = pageDraftOf(viewSample('demo-plant.a2ui.jsonl'))!;
    final back = pageDraftOf(pageDraftText(d))!;
    expect(back.parts.keys.toSet(), d.parts.keys.toSet());
    expect(back, d);
    expect(pageDraftOf('not a document'), isNull);
  });

  test('a part added to a grid gets an id, a cell and its first words', () {
    var (d, a) = add(grid(), 'Value');
    final String b;
    (d, b) = add(d, 'Value');
    final String t;
    (d, t) = add(d, 'Trend');

    expect((a, b, t), ('value1', 'value2', 'trend1'));
    expect(children(d, 'root'), ['value1', 'value2', 'trend1']);
    expect(cells(d, 'root'), [
      {'w': 3},
      {'w': 3},
      {'w': 8},
    ]);
    expect(d.parts['value1']!.raw['label'], 'Value');
    expect(parseViewDoc(pageDraftText(d)).faults, isEmpty);
    expect(addPart(d, 'Value', into: 'value1'), isNull);
  });

  test('a part goes into the picked container, else its holder', () {
    var (d, card) = add(grid(), 'Card');
    final String inner;
    (d, inner) = add(d, 'Lamp', into: card);
    expect(children(d, card), [inner]);
    expect(parentOf(d, inner), card);
    expect(containerFor(d, card), card);
    expect(containerFor(d, inner), card);
    expect(containerFor(d, null), 'root');
    expect(containerFor(d, 'gone'), 'root');
  });

  test('a removed part takes what it holds and its cell', () {
    var (d, card) = add(grid(), 'Card');
    (d, _) = add(d, 'Lamp', into: card);
    (d, _) = add(d, 'Value');

    d = removePart(d, card);
    expect(d.parts.keys.toSet(), {'root', 'value1'});
    expect(children(d, 'root'), ['value1']);
    expect(cells(d, 'root'), [
      {'w': 3},
    ]);
    expect(removePart(d, 'root'), d);
    expect(removePart(d, 'gone'), d);
  });

  test('a moved part keeps its cell', () {
    var (d, _) = add(grid(), 'Value');
    (d, _) = add(d, 'Trend');
    (d, _) = add(d, 'Text');

    d = movePart(d, 'text1', to: 0);
    expect(children(d, 'root'), ['text1', 'value1', 'trend1']);
    expect(cells(d, 'root'), [
      {'w': 12},
      {'w': 3},
      {'w': 8},
    ]);
    expect(movePart(d, 'text1', to: 0), d);
    expect(children(movePart(d, 'text1', to: 99), 'root').last, 'text1');
  });

  test('a cell is set per width; rows 0 is as high as the content', () {
    var (d, id) = add(grid(), 'Trend');
    d = setCell(d, id, columns: 40);
    d = setCell(d, id, at: .tablet, columns: 6);
    d = setCell(d, id, at: .phone, columns: 12, rows: 3);
    expect(cellOf(d, id)!.raw, {'w': 12, 'tablet': 6, 'phone': 12, 'h': 3});
    d = setCell(d, id, rows: 0);
    expect(cellOf(d, id)!.raw.containsKey('h'), isFalse);
    expect(cellOf(d, 'root'), isNull);
  });

  test('a property is set and taken away; the same value changes nothing', () {
    var (d, id) = add(grid(), 'Value');
    final labelled = setProp(d, id, 'label', const JsonText('Flow'));
    expect(labelled.parts[id]!.raw['label'], 'Flow');
    expect(
      identical(
        setProp(labelled, id, 'label', const JsonText('Flow')),
        labelled,
      ),
      isTrue,
    );
    d = setProp(labelled, id, 'label', null);
    expect(d.parts[id]!.raw.containsKey('label'), isFalse);
    expect(setProp(d, id, 'component', const JsonText('Lamp')), d);
  });

  test('layers follow the tree; what nothing holds is still written', () {
    var (d, card) = add(grid(), 'Card');
    (d, _) = add(d, 'Lamp', into: card);
    (d, _) = add(d, 'Value');
    expect(
      [for (final l in layersOf(d)) (l.id, l.type, l.depth)],
      [
        ('root', 'Grid', 0),
        ('card1', 'Card', 1),
        ('lamp1', 'Lamp', 2),
        ('value1', 'Value', 1),
      ],
    );
  });

  group('a mimic page', () {
    Map<Object?, Object?> root(ViewPageDraft d) => d.parts['root']!.raw;

    test('starts as a canvas of a size; it reads back the same', () {
      final d = emptyCanvasPage('p-mimic');
      expect(root(d), {
        'id': 'root',
        'component': 'Canvas',
        'width': 1280,
        'height': 720,
        'children': <String>[],
        'boxes': <Object?>[],
      });
      expect(pageDraftOf(pageDraftText(d)), d);
    });

    test('a new part gets a box of its size, a step from the last', () {
      var d = addPart(emptyCanvasPage('p'), 'Value')!.draft;
      d = addPart(d, 'Trend')!.draft;
      expect(root(d)['children'], ['value1', 'trend1']);
      expect(root(d)['boxes'], [
        {'x': 24, 'y': 24, 'w': 220, 'h': 96},
        {'x': 48, 'y': 48, 'w': 480, 'h': 240},
      ]);
      expect(boxOf(d, 'trend1')!.raw, {'x': 48, 'y': 48, 'w': 480, 'h': 240});
      // On a canvas it has a box, no cell.
      expect(cellOf(d, 'value1'), isNull);
      expect(boxOf(emptyGridPage('g'), 'root'), isNull);
    });

    test('a box is set side by side, within its bounds', () {
      var d = addPart(emptyCanvasPage('p'), 'Lamp')!.draft;
      d = setBox(d, 'lamp1', x: 400, h: 60);
      expect(boxOf(d, 'lamp1')!.raw, {'x': 400, 'y': 24, 'w': 220, 'h': 60});
      d = setBox(d, 'lamp1', x: -5, y: 99999, w: 1, h: 0);
      expect(boxOf(d, 'lamp1')!.raw, {'x': 0, 'y': 10000, 'w': 8, 'h': 8});
      // The same box changes nothing; a part of a grid has no box.
      expect(identical(setBox(d, 'lamp1', x: 0), d), isTrue);
      final g = addPart(emptyGridPage('g'), 'Lamp')!.draft;
      expect(identical(setBox(g, 'lamp1', x: 10), g), isTrue);
    });

    test('moved and removed parts take their boxes with them', () {
      var d = addPart(emptyCanvasPage('p'), 'Value')!.draft;
      d = addPart(d, 'Lamp')!.draft;
      d = addPart(d, 'Button')!.draft;
      // To the front: the last of the list is drawn over the others.
      d = movePart(d, 'value1', to: 2);
      expect(root(d)['children'], ['lamp1', 'button1', 'value1']);
      expect((root(d)['boxes']! as List).map((b) => (b as Map)['w']), [
        220,
        160,
        220,
      ]);
      expect(boxOf(d, 'value1')!.raw['x'], 24);
      d = removePart(d, 'lamp1');
      expect(root(d)['children'], ['button1', 'value1']);
      expect((root(d)['boxes']! as List).map((b) => (b as Map)['x']), [72, 24]);
    });

    test('a box the document leaves out sits in the corner', () {
      final d = pageDraftOf(
        pageDraftText(
          setProp(
            addPart(emptyCanvasPage('p'), 'Value')!.draft,
            'root',
            'boxes',
            null,
          ),
        ),
      )!;
      expect(boxOf(d, 'value1')!.raw, {'x': 0, 'y': 0, 'w': 8, 'h': 8});
    });
  });
}
