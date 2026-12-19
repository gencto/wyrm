import 'package:genui/genui.dart';
import 'package:json_schema_builder/json_schema_builder.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/extensions/colors.dart';
import '../../theme/typography.dart';
import '../view_canvas.dart';
import '../view_card.dart';
import '../view_grid.dart';
import '../view_stack.dart';
import '../view_style.dart';
import 'bind.dart';
import 'schemas.dart';

/// `Column`: its children one under another, as wide as the column.
final Schema columnSchema = part({'children': childrenSchema}, ['children']);

final columnItem = CatalogItem(
  name: 'Column',
  dataSchema: columnSchema,
  widgetBuilder: (item) => childrenOf(
    item,
    PartData.of(item).childrenAt('children'),
    (children) => Builder(
      builder: (context) => Column(
        crossAxisAlignment: .stretch,
        mainAxisSize: .min,
        spacing: ViewScope.densityOf(context).gap,
        children: children,
      ),
    ),
  ),
);

/// `Row`: its children side by side, sharing the width by `weights` (equal
/// without them). On a phone a row is a column: the document does not
/// decide where it is shown.
final Schema rowSchema = part(
  {
    'children': childrenSchema,
    'weights': S.list(items: S.integer()),
  },
  ['children'],
);

final rowItem = CatalogItem(
  name: 'Row',
  dataSchema: rowSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final weights = [for (final w in data.datumsAt('weights')) integerOf(w)];
    return childrenOf(
      item,
      data.childrenAt('children'),
      (children) => Builder(
        builder: (context) {
          final d = ViewScope.densityOf(context);
          if (d.narrow) {
            return Column(
              crossAxisAlignment: .stretch,
              mainAxisSize: .min,
              spacing: d.gap,
              children: children,
            );
          }
          return Row(
            crossAxisAlignment: .start,
            spacing: d.gap,
            children: [
              for (final (i, child) in children.indexed)
                Expanded(
                  flex: switch (weights.elementAtOrNull(i)) {
                    final w? when w > 0 => w,
                    _ => 1,
                  },
                  child: child,
                ),
            ],
          );
        },
      ),
    );
  },
);

/// `Grid`: its children on a grid of 12 columns, row after row; `cells`
/// says how wide and how high each one is at each width of the screen
/// (docs/design/specs/views-builder.md). The builder's dashboard page.
final Schema gridSchema = part(
  {
    'children': S.list(items: S.string()),
    'cells': S.list(items: cellSchema),
  },
  ['children'],
);

final gridItem = CatalogItem(
  name: 'Grid',
  dataSchema: gridSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final cells = data.cellsAt('cells');
    return childrenOf(
      item,
      data.childrenAt('children'),
      (children) => ViewGrid(cells: cells, children: children),
    );
  },
);

/// `Canvas`: a sheet of a fixed size (`width` × `height`, its own units)
/// with its children where `boxes` say, drawn in the order of `children`;
/// the sheet is scaled to the width it is shown at
/// (docs/design/specs/views-builder.md, phase 9). The builder's mimic
/// page, and the one place a document sets a position.
final Schema canvasSchema = part(
  {
    'width': S.number(minimum: 1),
    'height': S.number(minimum: 1),
    'children': S.list(items: S.string()),
    'boxes': S.list(items: boxSchema),
  },
  ['width', 'height', 'children'],
);

final canvasItem = CatalogItem(
  name: 'Canvas',
  dataSchema: canvasSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final boxes = data.boxesAt('boxes');
    final held = data.childrenAt('children');
    return childrenOf(
      item,
      held,
      (children) => ViewCanvas(
        ids: switch (held) {
          ViewChildIds(:final ids) => ids,
          ViewChildTemplate() => const [],
        },
        width: numberOf(data.datumAt('width')),
        height: numberOf(data.datumAt('height')),
        boxes: boxes,
        children: children,
      ),
    );
  },
);

/// `Stack`: its children one over another in its own area, each where
/// `boxes` say in percent of it; a child without a box fills it
/// (docs/design/specs/genui-views.md §3.6). `ratio` is its width over its
/// height where nothing gives it one.
final Schema stackSchema = part(
  {
    'ratio': S.number(minimum: 0.1, maximum: 10),
    'children': S.list(items: S.string()),
    'boxes': S.list(items: boxSchema),
  },
  ['children'],
);

final stackItem = CatalogItem(
  name: 'Stack',
  dataSchema: stackSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final boxes = data.boxesAt('boxes');
    final held = data.childrenAt('children');
    return childrenOf(
      item,
      held,
      (children) => ViewStack(
        ids: switch (held) {
          ViewChildIds(:final ids) => ids,
          ViewChildTemplate() => const [],
        },
        ratio: numberOf(data.datumAt('ratio')),
        boxes: boxes,
        children: children,
      ),
    );
  },
);

/// `Card`: a titled group; with an `action` the whole card is a button
/// (it opens a page).
final Schema cardSchema = part({
  'title': boundText,
  'variant': S.string(enumValues: ['plain', 'outlined']),
  'emphasis': S.string(enumValues: ['normal', 'key']),
  'children': childrenSchema,
  'action': actionSchema,
});

final cardItem = CatalogItem(
  name: 'Card',
  dataSchema: cardSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final action = data.actionAt('action');
    return ViewBind(
      dataContext: item.dataContext,
      props: [data.propAt('title')],
      builder: (context, v) => ViewCard(
        title: v[0].shown ?? '',
        outlined: CardVariant.fromWire(data.textAt('variant')) == .outlined,
        emphasized: CardEmphasis.fromWire(data.textAt('emphasis')) == .key,
        onTap: action == null ? null : () => fireAction(item, action),
        child: childrenOf(
          item,
          data.childrenAt('children'),
          (children) => Column(
            crossAxisAlignment: .stretch,
            mainAxisSize: .min,
            spacing: ViewScope.densityOf(context).gap,
            children: children,
          ),
        ),
      ),
    );
  },
);

/// `Text`: words. `variant` picks a step of the type scale; the size in
/// pixels is the theme's.
final Schema textSchema = part(
  {
    'text': boundText,
    'variant': S.string(enumValues: ['h1', 'h2', 'h3', 'body', 'caption']),
    'rules': rulesSchema,
  },
  ['text'],
);

final textItem = CatalogItem(
  name: 'Text',
  dataSchema: textSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final variant = TextVariant.fromWire(data.textAt('variant'));
    final rules = data.rulesAt('rules');
    return ViewBind(
      dataContext: item.dataContext,
      props: [data.propAt('text'), ...ruleProps(rules)],
      builder: (context, v) {
        final c = context.colors;
        final type = ViewScope.densityOf(context).type;
        // A rule's state colours the words; without one, the variant's.
        final state = ruleState(rules, v.sublist(1))?.of(c);
        return Text(
          v[0].shown ?? '',
          style: switch (variant) {
            .h1 => boardText(
              size: type.h1,
              weight: .w600,
              color: state ?? c.text1,
            ),
            .h2 => boardText(
              size: type.h2,
              weight: .w600,
              color: state ?? c.text1,
            ),
            .h3 => boardText(
              size: type.h3,
              weight: .w600,
              color: state ?? c.text1,
            ),
            .caption => boardText(size: type.caption, color: state ?? c.text4),
            .body => boardText(
              size: type.body,
              color: state ?? c.text2,
              height: LineHeights.row,
            ),
          },
        );
      },
    );
  },
);

/// A card's `variant`: how its edge is drawn.
enum CardVariant {
  plain('plain'),
  outlined('outlined');

  const CardVariant(this.wire);

  /// The name in a document.
  final String wire;

  /// The variant [name] names; [plain] for anything else.
  static CardVariant fromWire(String? name) =>
      values.where((v) => v.wire == name).firstOrNull ?? plain;
}

/// A card's `emphasis`.
enum CardEmphasis {
  normal('normal'),

  /// A key figure: the card stands out.
  key('key');

  const CardEmphasis(this.wire);

  /// The name in a document.
  final String wire;

  /// The emphasis [name] names; [normal] for anything else.
  static CardEmphasis fromWire(String? name) =>
      values.where((v) => v.wire == name).firstOrNull ?? normal;
}

/// A text's `variant`: its step of the view's type scale.
enum TextVariant {
  h1('h1'),
  h2('h2'),
  h3('h3'),
  body('body'),
  caption('caption');

  const TextVariant(this.wire);

  /// The name in a document.
  final String wire;

  /// The variant [name] names; [body] for anything else.
  static TextVariant fromWire(String? name) =>
      values.where((v) => v.wire == name).firstOrNull ?? body;
}
