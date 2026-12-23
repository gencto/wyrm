import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';

import 'view_doc.dart';

/// A page of a view project as the builder edits it
/// (docs/design/specs/views-builder.md, phase 5): its parts by id, as the
/// document writes them. The document stays A2UI: [pageDraftOf] reads one,
/// [pageDraftText] writes it back as one `createSurface` and one
/// `updateComponents`, and every edit below returns a new draft.
final class ViewPageDraft {
  const ViewPageDraft({
    required this.surfaceId,
    required this.catalogId,
    required this.parts,
  });

  final String surfaceId;
  final String catalogId;

  /// Part id → its definition (`id`, `component`, properties).
  final IMap<String, JsonMap> parts;

  /// The id every page's tree starts at.
  static const root = 'root';

  @override
  bool operator ==(Object other) =>
      other is ViewPageDraft &&
      other.surfaceId == surfaceId &&
      other.catalogId == catalogId &&
      other.parts == parts;

  @override
  int get hashCode => Object.hash(surfaceId, catalogId, parts);
}

/// The catalog a new page names.
const viewCatalogId = 'wyrm:views/0.1';

/// The parts that hold other parts, and the property that names them.
const _containers = {'Column', 'Row', 'Grid', 'Canvas', 'Stack', 'Card'};

/// [jsonl] as a draft; null when it has no `createSurface` (not a page).
ViewPageDraft? pageDraftOf(String jsonl) {
  final doc = parseViewDoc(jsonl);
  final surface = doc.surfaceId;
  if (surface == null) {
    return null;
  }
  return ViewPageDraft(
    surfaceId: surface,
    catalogId: doc.catalogId ?? viewCatalogId,
    parts: doc.components.lock,
  );
}

/// An empty dashboard page: a `Grid` at the root.
ViewPageDraft emptyGridPage(String surfaceId) => ViewPageDraft(
  surfaceId: surfaceId,
  catalogId: viewCatalogId,
  parts: {
    ViewPageDraft.root: _part({
      'id': ViewPageDraft.root,
      'component': 'Grid',
      'children': <String>[],
      'cells': <Object?>[],
    }),
  }.lock,
);

/// The size a new mimic page starts with, in its own units.
const canvasWidth = 1280;
const canvasHeight = 720;

/// An empty mimic page: a `Canvas` at the root
/// (docs/design/specs/views-builder.md, phase 9).
ViewPageDraft emptyCanvasPage(String surfaceId) => ViewPageDraft(
  surfaceId: surfaceId,
  catalogId: viewCatalogId,
  parts: {
    ViewPageDraft.root: _part({
      'id': ViewPageDraft.root,
      'component': 'Canvas',
      'width': canvasWidth,
      'height': canvasHeight,
      'children': <String>[],
      'boxes': <Object?>[],
    }),
  }.lock,
);

/// [d] as the document's text: two lines, the parts in tree order (what
/// the tree does not reach comes last, so nothing is lost).
String pageDraftText(ViewPageDraft d) {
  final order = [for (final l in layersOf(d)) l.id];
  final rest = d.parts.keys.where((id) => !order.contains(id)).toList()..sort();
  return '${[
    jsonEncode({
      'version': 'v0.9',
      'createSurface': {'surfaceId': d.surfaceId, 'catalogId': d.catalogId},
    }),
    jsonEncode({
      'version': 'v0.9',
      'updateComponents': {
        'surfaceId': d.surfaceId,
        'components': [
          for (final id in [...order, ...rest]) d.parts[id]!.raw,
        ],
      },
    }),
  ].join('\n')}\n';
}

/// One row of *Layers*: a part and how deep it sits.
final class ViewLayer {
  const ViewLayer(this.id, this.type, this.depth);

  final String id;

  /// The part's `component`; empty when it names none.
  final String type;
  final int depth;
}

/// The parts of [d] in tree order from the root (drawing order: a later
/// row is drawn over an earlier one). A part named twice is listed once.
List<ViewLayer> layersOf(ViewPageDraft d) {
  final out = <ViewLayer>[];
  final seen = <String>{};
  void walk(String id, int depth) {
    final part = d.parts[id];
    if (part == null || !seen.add(id)) {
      return;
    }
    out.add(ViewLayer(id, partTypeOf(part) ?? '', depth));
    for (final child in childIdsOf(part)) {
      walk(child, depth + 1);
    }
  }

  walk(ViewPageDraft.root, 0);
  return out;
}

/// The ids of the parts [part] holds, in order.
List<String> childIdsOfPart(JsonMap part) => childIdsOf(part).toList();

/// The part that holds [id]; null for the root and for what nothing holds.
String? parentOf(ViewPageDraft d, String id) {
  for (final MapEntry(:key, :value) in d.parts.entries) {
    if (childIdsOf(value).contains(id)) {
      return key;
    }
  }
  return null;
}

/// The container a new part goes into when [selected] is picked: the
/// selected part when it holds parts, else the one that holds it, else the
/// root.
String containerFor(ViewPageDraft d, String? selected) {
  bool holds(String? id) => switch (d.parts[id ?? '']) {
    final part? => _containers.contains(partTypeOf(part)),
    null => false,
  };
  if (holds(selected)) {
    return selected!;
  }
  final parent = selected == null ? null : parentOf(d, selected);
  return holds(parent) ? parent! : ViewPageDraft.root;
}

/// What a new part of [type] starts with.
Map<String, Object?> _fresh(String type) => switch (type) {
  'Text' => {'text': 'Text'},
  'Value' => {'label': 'Value', 'value': 0},
  'Lamp' => {'label': 'Lamp', 'on': false},
  'Trend' => {'title': 'Trend', 'series': <Object?>[]},
  'AlarmList' => {'title': 'Alarms'},
  'Symbol' => {'kind': 'pump'},
  'Switch' => {'label': 'Switch', 'value': false},
  'Slider' => {'label': 'Slider', 'value': 0, 'min': 0, 'max': 100},
  'Button' => {'label': 'Button'},
  'Card' => {'title': 'Card', 'children': <String>[]},
  'Grid' => {'children': <String>[], 'cells': <Object?>[]},
  'Stack' => {'children': <String>[], 'boxes': <Object?>[]},
  'Image' => {'src': ''},
  'Shape' => {'kind': 'rect'},
  'Pipe' => {'route': 'h'},
  'Artifact' => {'file': '', 'height': 360},
  'Canvas' => {
    'width': canvasWidth ~/ 2,
    'height': canvasHeight ~/ 2,
    'children': <String>[],
    'boxes': <Object?>[],
  },
  'Column' || 'Row' => {'children': <String>[]},
  _ => {},
};

/// The width a new part of [type] takes on a grid, in columns.
int _freshWidth(String type) => switch (type) {
  'Trend' || 'AlarmList' || 'Grid' || 'Artifact' => 8,
  'Card' || 'Column' || 'Row' || 'Stack' => 6,
  'Image' => 4,
  'Text' => 12,
  _ => 3,
};

/// A size on a canvas, in the sheet's units.
final class _Size {
  const _Size(this.w, this.h);

  final int w;
  final int h;
}

/// The size a new part of [type] takes on a canvas.
_Size _freshSize(String type) => switch (type) {
  'Trend' || 'AlarmList' || 'Grid' || 'Canvas' => const _Size(480, 240),
  'Stack' || 'Artifact' => const _Size(480, 270),
  'Image' => const _Size(320, 180),
  'Shape' => const _Size(160, 96),
  'Pipe' => const _Size(200, 24),
  'Card' || 'Column' || 'Row' => const _Size(320, 200),
  'Text' => const _Size(320, 40),
  'Slider' => const _Size(320, 72),
  'Switch' => const _Size(240, 56),
  'Button' => const _Size(160, 48),
  'Symbol' => const _Size(140, 160),
  'Lamp' => const _Size(220, 40),
  _ => const _Size(220, 96),
};

/// The box a new part of [type] takes in a stack that holds [before]
/// parts, in percent: a picture fills it (it lies under the others), a
/// large part takes more than a small one, a step from the last.
Map<String, Object?> _freshShare(String type, int before) {
  if (type == 'Image') {
    return {'x': 0, 'y': 0, 'w': wholeShare, 'h': wholeShare};
  }
  final corner = _shareStep * (1 + before % _freshRound);
  final large = _freshSize(type).w > 240;
  return {'x': corner, 'y': corner, 'w': large ? 50 : 30, 'h': large ? 40 : 20};
}

/// The whole of a stack's side, in a box's units (percent).
const wholeShare = 100;
const _shareStep = 4;

/// The step between the corners of new parts on a canvas, so one does not
/// hide the one before it; after [_freshRound] of them it starts again.
const _freshStep = 24;
const _freshRound = 10;

/// The smallest side of a box, and the largest number a box takes.
const minBoxSide = 8;
const maxBoxNumber = 10000;

/// The property of the container [kind] that places its children, one
/// entry per child: a grid's `cells`, a canvas's `boxes`; null for a
/// container that has none.
String? _placesOf(String? kind) => switch (kind) {
  'Grid' => 'cells',
  'Canvas' || 'Stack' => 'boxes',
  _ => null,
};

/// A draft after a part was added, and the new part's id.
final class AddedPart {
  const AddedPart(this.draft, this.id);

  final ViewPageDraft draft;
  final String id;
}

/// Adds a part of [type] at the end of the container [into] (the root by
/// default). Null when [into] is not a container of [d].
AddedPart? addPart(
  ViewPageDraft d,
  String type, {
  String into = ViewPageDraft.root,
}) {
  final parent = d.parts[into];
  final kind = parent == null ? null : partTypeOf(parent);
  if (parent == null || !_containers.contains(kind)) {
    return null;
  }
  final base = type.toLowerCase();
  var n = 1;
  while (d.parts.containsKey('$base$n')) {
    n++;
  }
  final id = '$base$n';
  final children = [...childIdsOf(parent), id];
  final next = {..._raw(parent), 'children': children};
  if (kind == 'Grid') {
    next['cells'] = [
      ..._cells(parent, children.length - 1),
      {'w': _freshWidth(type)},
    ];
  }
  if (kind == 'Stack') {
    final before = children.length - 1;
    next['boxes'] = [
      ..._boxes(parent, before),
      _freshShare(type, before),
    ];
  }
  if (kind == 'Canvas') {
    final before = children.length - 1;
    final corner = _freshStep * (1 + before % _freshRound);
    final size = _freshSize(type);
    next['boxes'] = [
      ..._boxes(parent, before),
      {'x': corner, 'y': corner, 'w': size.w, 'h': size.h},
    ];
  }
  return AddedPart(
    ViewPageDraft(
      surfaceId: d.surfaceId,
      catalogId: d.catalogId,
      parts: d.parts
          .add(into, _part(next))
          .add(id, _part({'id': id, 'component': type, ..._fresh(type)})),
    ),
    id,
  );
}

/// Removes the part [id] with everything it holds. The root stays.
ViewPageDraft removePart(ViewPageDraft d, String id) {
  if (id == ViewPageDraft.root || !d.parts.containsKey(id)) {
    return d;
  }
  final gone = <String>{};
  void collect(String at) {
    final part = d.parts[at];
    if (part != null && gone.add(at)) {
      childIdsOf(part).forEach(collect);
    }
  }

  collect(id);
  var parts = d.parts.removeWhere((key, _) => gone.contains(key));
  final holder = parentOf(d, id);
  final parent = holder == null ? null : d.parts[holder];
  if (holder != null && parent != null) {
    final before = childIdsOf(parent).toList();
    final at = before.indexOf(id);
    final next = {
      ..._raw(parent),
      'children': [...before]..removeAt(at),
    };
    if (_placesOf(partTypeOf(parent)) case final places?) {
      next[places] = _placed(parent, places, before.length)..removeAt(at);
    }
    parts = parts.add(holder, _part(next));
  }
  return ViewPageDraft(
    surfaceId: d.surfaceId,
    catalogId: d.catalogId,
    parts: parts,
  );
}

/// Moves the part [id] to the place [to] among its container's children
/// (its cell goes with it). The draft as it is when nothing moves.
ViewPageDraft movePart(ViewPageDraft d, String id, {required int to}) {
  final holder = parentOf(d, id);
  final parent = holder == null ? null : d.parts[holder];
  if (holder == null || parent == null) {
    return d;
  }
  final children = childIdsOf(parent).toList();
  final from = children.indexOf(id);
  final at = to.clamp(0, children.length - 1);
  if (from == at) {
    return d;
  }
  final next = {
    ..._raw(parent),
    'children': children..insert(at, children.removeAt(from)),
  };
  if (_placesOf(partTypeOf(parent)) case final places?) {
    final placed = _placed(parent, places, children.length);
    next[places] = placed..insert(at, placed.removeAt(from));
  }
  return _with(d, holder, next);
}

/// The widths of a grid a cell is set at.
enum ViewCellWidth { desktop, tablet, phone }

/// Sets the cell of the part [id] on its grid: [columns] at the width [at]
/// (1…12), or its height in [rows] (0: as high as its content). The draft
/// as it is when [id] is not on a grid.
ViewPageDraft setCell(
  ViewPageDraft d,
  String id, {
  ViewCellWidth at = .desktop,
  int? columns,
  int? rows,
}) {
  final holder = parentOf(d, id);
  final parent = holder == null ? null : d.parts[holder];
  if (holder == null || parent == null || partTypeOf(parent) != 'Grid') {
    return d;
  }
  final children = childIdsOf(parent).toList();
  final cells = _cells(parent, children.length);
  final i = children.indexOf(id);
  final cell = {...cells[i]};
  if (columns != null) {
    cell[switch (at) {
      .desktop => 'w',
      .tablet => 'tablet',
      .phone => 'phone',
    }] = columns.clamp(
      1,
      12,
    );
  }
  if (rows != null) {
    if (rows <= 0) {
      cell.remove('h');
    } else {
      cell['h'] = rows.clamp(1, 24);
    }
  }
  cells[i] = cell;
  return _with(d, holder, {..._raw(parent), 'cells': cells});
}

/// The cell of the part [id] as its grid writes it; null when it is not on
/// a grid.
JsonMap? cellOf(ViewPageDraft d, String id) {
  final holder = parentOf(d, id);
  final parent = holder == null ? null : d.parts[holder];
  if (parent == null || partTypeOf(parent) != 'Grid') {
    return null;
  }
  final children = childIdsOf(parent).toList();
  return _part(_cells(parent, children.length)[children.indexOf(id)]);
}

/// Whether [kind] places its children by boxes, and in what: a canvas in
/// the sheet's units, a stack in percent of its area.
bool _boxed(String? kind) => kind == 'Canvas' || kind == 'Stack';

/// Sets the box of the part [id] in its canvas or its stack: each of [x],
/// [y], [w], [h] that is given. On a canvas they are the sheet's units
/// ([x] and [y] from 0, a side from [minBoxSide]); in a stack percent (the
/// box stays inside the area, a side from 1). The draft as it is when [id]
/// is in neither.
ViewPageDraft setBox(
  ViewPageDraft d,
  String id, {
  int? x,
  int? y,
  int? w,
  int? h,
}) {
  final holder = parentOf(d, id);
  final parent = holder == null ? null : d.parts[holder];
  final kind = parent == null ? null : partTypeOf(parent);
  if (holder == null || parent == null || !_boxed(kind)) {
    return d;
  }
  final share = kind == 'Stack';
  final most = share ? wholeShare : maxBoxNumber;
  final least = share ? 1 : minBoxSide;
  final children = childIdsOf(parent).toList();
  final boxes = _boxes(parent, children.length);
  final i = children.indexOf(id);
  boxes[i] = {
    ...boxes[i],
    'x': ?x?.clamp(0, share ? most - least : most),
    'y': ?y?.clamp(0, share ? most - least : most),
    'w': ?w?.clamp(least, most),
    'h': ?h?.clamp(least, most),
  };
  return _with(d, holder, {..._raw(parent), 'boxes': boxes});
}

/// The box of the part [id] as its canvas or its stack writes it; null
/// when it is in neither.
JsonMap? boxOf(ViewPageDraft d, String id) {
  final holder = parentOf(d, id);
  final parent = holder == null ? null : d.parts[holder];
  if (parent == null || !_boxed(partTypeOf(parent))) {
    return null;
  }
  final children = childIdsOf(parent).toList();
  return _part(_boxes(parent, children.length)[children.indexOf(id)]);
}

/// The boxes of the part that holds [id] are percent of its area (a
/// stack), not units of a sheet (a canvas).
bool boxInPercent(ViewPageDraft d, String id) => switch (parentOf(d, id)) {
  final holder? => switch (d.parts[holder]) {
    final parent? => partTypeOf(parent) == 'Stack',
    null => false,
  },
  null => false,
};

/// Sets the property [name] of the part [id] to [value] (JSON), or takes
/// it away with null. `id` and `component` are not properties.
ViewPageDraft setProp(
  ViewPageDraft d,
  String id,
  String name,
  JsonValue? value,
) {
  final part = d.parts[id];
  if (part == null || name == 'id' || name == 'component') {
    return d;
  }
  final next = {..._raw(part)};
  if (value == null) {
    next.remove(name);
  } else {
    next[name] = value.raw;
  }
  return _with(d, id, next);
}

ViewPageDraft _with(ViewPageDraft d, String id, Map<String, Object?> part) {
  final next = _part(part);
  return next == d.parts[id]
      ? d
      : ViewPageDraft(
          surfaceId: d.surfaceId,
          catalogId: d.catalogId,
          parts: d.parts.add(id, next),
        );
}

/// The cells of the grid [grid], one per child ([count]): what the
/// document leaves out is a whole row.
List<Map<String, Object?>> _cells(JsonMap grid, int count) =>
    _placed(grid, 'cells', count);

/// The boxes of the canvas or the stack [canvas], one per child
/// ([count]): what a canvas's document leaves out sits in the corner at
/// the smallest size; in a stack it fills the area.
List<Map<String, Object?>> _boxes(JsonMap canvas, int count) =>
    _placed(canvas, 'boxes', count);

/// The entries of [places] (`cells`, `boxes`) of [holder], one per child
/// ([count]), with its default for what the document leaves out.
List<Map<String, Object?>> _placed(JsonMap holder, String places, int count) {
  final written = switch (holder.raw[places]) {
    final List<Object?> l => l,
    _ => const <Object?>[],
  };
  return [
    for (var i = 0; i < count; i++)
      switch (written.elementAtOrNull(i)) {
        final Map<Object?, Object?> m => {
          for (final MapEntry(:key, :value) in m.entries) '$key': value,
        },
        _ when partTypeOf(holder) == 'Stack' => <String, Object?>{
          'x': 0,
          'y': 0,
          'w': wholeShare,
          'h': wholeShare,
        },
        _ when places == 'boxes' => <String, Object?>{
          'x': 0,
          'y': 0,
          'w': minBoxSide,
          'h': minBoxSide,
        },
        _ => <String, Object?>{'w': 12},
      },
  ];
}

/// [m] as the document writes it, its keys as texts.
Map<String, Object?> _raw(JsonMap m) => {
  for (final MapEntry(:key, :value) in m.raw.entries) '$key': value,
};

JsonMap _part(Map<String, Object?> m) => switch (JsonValue.of(m)) {
  final JsonMap j => j,
  _ => throw StateError('a map decodes to a map'),
};
