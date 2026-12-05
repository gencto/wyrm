import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../buttons/pill_tabs.dart';
import '../charts/trend.dart';
import '../models/value_changed.dart';
import '../shell/window_bar.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import '../views/view_style.dart';
import '../views/view_surface.dart';

/// The widths the builder's stage shows a page at.
enum EditorWidth {
  desktop(null, ViewDensity.desktop),
  tablet(AppSizes.viewEditorTablet, ViewDensity.panel),
  phone(AppSizes.viewEditorPhone, ViewDensity.phone);

  const EditorWidth(this.frame, this.density);

  /// The frame's width; null: as wide as the stage.
  final double? frame;
  final ViewDensity density;

  String get label => switch (this) {
    desktop => S.current.viewEdDesktop,
    tablet => S.current.viewEdTablet,
    phone => S.current.viewEdPhone,
  };
}

/// The tabs of the builder's left side.
enum EditorSide {
  elements,
  layers,
  pages;

  String get label => switch (this) {
    elements => S.current.viewEdElements,
    layers => S.current.viewEdLayers,
    pages => S.current.viewEdPages,
  };
}

/// The groups of the palette, each with its colour.
enum PaletteGroup {
  show,
  control,
  layout;

  String get label => switch (this) {
    show => S.current.viewEdGroupShow,
    control => S.current.viewEdGroupControl,
    layout => S.current.viewEdGroupLayout,
  };

  /// The glyph's colour and the tile under it.
  Color ink(AppColors c) => switch (this) {
    show => c.good,
    control => c.emberSoft,
    layout => c.text3,
  };

  Color tint(AppColors c) => switch (this) {
    show => c.goodTint,
    control => c.emberTint,
    layout => c.ground3,
  };

  List<PalettePart> get parts => [
    for (final p in PalettePart.values)
      if (p.group == this) p,
  ];
}

/// The parts of the catalog the palette offers: the name the catalog
/// writes, a glyph, and the group.
enum PalettePart {
  value('Value', '12', .show),
  lamp('Lamp', '●', .show),
  trend('Trend', '∿', .show),
  symbol('Symbol', 'P', .show),
  alarmList('AlarmList', '!', .show),
  button('Button', '▶', .control),
  toggle('Switch', '◐', .control),
  slider('Slider', '─', .control),
  card('Card', '▢', .layout),
  text('Text', 'A', .layout),
  row('Row', '⇆', .layout),
  column('Column', '⇅', .layout),
  grid('Grid', '▦', .layout);

  const PalettePart(this.type, this.glyph, this.group);

  /// Its name in the catalog.
  final String type;
  final String glyph;
  final PaletteGroup group;

  /// The part of this catalog name; null for one the palette has not.
  static PalettePart? ofType(String type) =>
      values.where((p) => p.type == type).firstOrNull;

  String get tip => switch (this) {
    value => S.current.viewPartTipValue,
    lamp => S.current.viewPartTipLamp,
    trend => S.current.viewPartTipTrend,
    symbol => S.current.viewPartTipSymbol,
    alarmList => S.current.viewPartTipAlarmList,
    button => S.current.viewPartTipButton,
    toggle => S.current.viewPartTipSwitch,
    slider => S.current.viewPartTipSlider,
    card => S.current.viewPartTipCard,
    text => S.current.viewPartTipText,
    row => S.current.viewPartTipRow,
    column => S.current.viewPartTipColumn,
    grid => S.current.viewPartTipGrid,
  };
}

/// One row of *Layers*.
final class EditorLayerVm extends Equatable {
  const EditorLayerVm({
    required this.id,
    required this.type,
    required this.depth,
  });

  final String id;
  final String type;
  final int depth;

  @override
  List<Object?> get props => [id, type, depth];
}

/// A page of the draft, as its tab names it.
final class EditorPageVm extends Equatable {
  const EditorPageVm({required this.id, required this.title});

  final String id;
  final String title;

  @override
  List<Object?> get props => [id, title];
}

/// One property of the picked part: its name and what the document
/// writes, as text ([bound]: it is the key the value is read from).
final class EditorPropVm extends Equatable {
  const EditorPropVm({
    required this.name,
    required this.text,
    this.bound = false,
  });

  final String name;
  final String text;
  final bool bound;

  @override
  List<Object?> get props => [name, text, bound];
}

/// The picked part: its properties, and its cell when it sits on a grid.
final class EditorPickedVm extends Equatable {
  const EditorPickedVm({
    required this.id,
    required this.type,
    required this.fields,
    this.columns,
    this.rows,
    this.root = false,
  });

  final String id;
  final String type;
  final List<EditorPropVm> fields;

  /// Its width in columns at the stage's width; null: not on a grid.
  final int? columns;

  /// Its height in rows; 0: as high as its content.
  final int? rows;

  /// It is the page's root: it is not moved or removed.
  final bool root;

  @override
  List<Object?> get props => [id, type, fields, columns, rows, root];
}

/// What the builder draws.
final class ViewEditorVm extends Equatable {
  const ViewEditorVm({
    required this.name,
    required this.status,
    required this.pages,
    required this.page,
    required this.width,
    required this.layers,
    required this.messages,
    required this.surfaceId,
    required this.format,
    this.picked,
    this.canUndo = false,
    this.canRedo = false,
    this.reads = true,
  });

  final String name;

  /// `v4 · draft changed`, resolved.
  final String status;
  final List<EditorPageVm> pages;
  final String? page;
  final EditorWidth width;
  final List<EditorLayerVm> layers;

  /// The page on the stage, as the surface takes it.
  final List<String> messages;
  final String surfaceId;
  final TrendFormat format;
  final EditorPickedVm? picked;
  final bool canUndo;
  final bool canRedo;

  /// The page's document reads as a page.
  final bool reads;

  @override
  List<Object?> get props => [
    name,
    status,
    pages,
    page,
    width,
    layers,
    messages,
    surfaceId,
    format,
    picked,
    canUndo,
    canRedo,
    reads,
  ];
}

/// Board *Editor · grid page* (docs/design/specs/views-builder.md, phase
/// 5): the draft of a project. Left: the palette, the layers, the pages.
/// Middle: the page on the stage at the chosen width; a press picks a
/// part. Right: the picked part's place on the grid and its properties.
class ViewEditorPage extends StatefulWidget {
  const ViewEditorPage({
    required this.vm,
    required this.window,
    required this.onBack,
    required this.onPage,
    required this.onAddPage,
    required this.onWidth,
    required this.onUndo,
    required this.onRedo,
    required this.onPreview,
    required this.onPublish,
    required this.onAdd,
    required this.onPick,
    required this.onCell,
    required this.onRows,
    required this.onMove,
    required this.onRemove,
    required this.onProp,
    super.key,
  });

  final ViewEditorVm vm;
  final WindowBarVm window;
  final VoidCallback onBack;
  final ValueChanged<String> onPage;
  final VoidCallback onAddPage;
  final ValueChanged<EditorWidth> onWidth;
  final VoidCallback onUndo;
  final VoidCallback onRedo;
  final VoidCallback onPreview;
  final VoidCallback onPublish;

  /// A part of the palette, by its name in the catalog.
  final ValueChanged<String> onAdd;

  /// A part picked on the stage or in *Layers*, by its id.
  final ValueChanged<String> onPick;

  /// The picked part's width in columns, and its height in rows.
  final ValueChanged<int> onCell;
  final ValueChanged<int> onRows;

  /// The picked part moves this many places among its neighbours.
  final ValueChanged<int> onMove;
  final VoidCallback onRemove;

  /// The picked part's property, as typed.
  final FieldEdited onProp;

  @override
  State<ViewEditorPage> createState() => _ViewEditorPageState();
}

class _ViewEditorPageState extends State<ViewEditorPage> {
  EditorSide _side = .elements;

  ViewEditorVm get vm => widget.vm;

  Widget _small(String label, VoidCallback? onPressed, {bool main = false}) =>
      SizedBox(
        height: AppSizes.smallButton,
        child: main
            ? Button.primary(
                label: label,
                onPressed: onPressed,
                size: .small,
                fontSize: FontSizes.md,
              )
            : Button.quiet(
                label: label,
                onPressed: onPressed,
                size: .small,
                fontSize: FontSizes.md,
              ),
      );

  Widget _bar(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    return Container(
      height: AppSizes.flowTopBar,
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(bottom: BorderSide(color: c.line1)),
      ),
      child: WindowBar(
        vm: widget.window,
        padding: AppSpacing.lg,
        child: Row(
          spacing: AppSpacing.md,
          children: [
            _small(s.viewsTitle, widget.onBack),
            Text(vm.name, style: Theme.of(context).textTheme.titleMedium),
            Text(
              vm.status,
              style: TextStyle(fontSize: FontSizes.md, color: c.text3),
            ),
            const Spacer(),
            PillTabs(
              tabs: [
                for (final w in EditorWidth.values)
                  PillTabVm(id: w.name, label: w.label),
              ],
              selected: vm.width.name,
              onSelect: (id) => widget.onWidth(EditorWidth.values.byName(id)),
            ),
            _small(s.viewEdUndo, vm.canUndo ? widget.onUndo : null),
            _small(s.viewEdRedo, vm.canRedo ? widget.onRedo : null),
            _small(s.viewEdPreview, widget.onPreview),
            _small(s.viewEdPublish, widget.onPublish, main: true),
          ],
        ),
      ),
    );
  }

  Widget _note(BuildContext context, String text) => Text(
    text,
    style: TextStyle(fontSize: FontSizes.md, color: context.colors.text3),
  );

  Widget _label(BuildContext context, String text) => Text(
    text.toUpperCase(),
    style: TextStyle(
      fontSize: FontSizes.sm,
      fontWeight: .w600,
      color: context.colors.text3,
    ),
  );

  Widget _row(
    BuildContext context, {
    required String text,
    required VoidCallback onTap,
    bool selected = false,
    double indent = 0,
    String? trailing,
  }) {
    final c = context.colors;
    return Material(
      color: selected ? c.emberTint : Colors.transparent,
      borderRadius: Radii.segment,
      child: InkWell(
        borderRadius: Radii.segment,
        onTap: onTap,
        child: Padding(
          padding: Insets.viewMenuItem.add(EdgeInsets.only(left: indent)),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  text,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: TextStyle(
                    fontSize: FontSizes.md,
                    color: selected ? c.emberSoft : c.text2,
                  ),
                ),
              ),
              if (trailing != null)
                Text(
                  trailing,
                  style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
                ),
            ],
          ),
        ),
      ),
    );
  }

  /// The small tile with a part's glyph, in its group's colour.
  Widget _glyph(BuildContext context, PalettePart? part) {
    final c = context.colors;
    return Container(
      width: AppSizes.viewEditorGlyph,
      height: AppSizes.viewEditorGlyph,
      alignment: .center,
      decoration: BoxDecoration(
        color: part?.group.tint(c) ?? c.ground3,
        borderRadius: Radii.chip,
      ),
      child: Text(
        part?.glyph ?? '?',
        style: mono(
          size: FontSizes.xs,
          weight: .w600,
          color: part?.group.ink(c) ?? c.text3,
        ),
      ),
    );
  }

  /// One part of the palette: a tile that adds it.
  Widget _tile(BuildContext context, PalettePart part) {
    final c = context.colors;
    return Tooltip(
      message: part.tip,
      child: Material(
        color: c.ground2,
        shape: RoundedRectangleBorder(
          borderRadius: Radii.control,
          side: BorderSide(color: c.line1),
        ),
        clipBehavior: .antiAlias,
        child: InkWell(
          onTap: () => widget.onAdd(part.type),
          child: Container(
            height: AppSizes.viewEditorTile,
            padding: Insets.viewEditorTile,
            child: Row(
              spacing: AppSpacing.sm,
              children: [
                _glyph(context, part),
                Expanded(
                  child: Text(
                    part.type,
                    maxLines: 1,
                    overflow: .ellipsis,
                    style: TextStyle(fontSize: FontSizes.md, color: c.text2),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  /// The parts of [group], two tiles in a row.
  Widget _tiles(BuildContext context, PaletteGroup group) {
    final parts = group.parts;
    return Column(
      spacing: AppSpacing.xs,
      children: [
        for (var i = 0; i < parts.length; i += 2)
          Row(
            spacing: AppSpacing.xs,
            children: [
              Expanded(child: _tile(context, parts[i])),
              Expanded(
                child: i + 1 < parts.length
                    ? _tile(context, parts[i + 1])
                    : const SizedBox.shrink(),
              ),
            ],
          ),
      ],
    );
  }

  /// One row of *Layers*: the part's glyph, its id, its type.
  Widget _layer(BuildContext context, EditorLayerVm l) {
    final c = context.colors;
    final selected = l.id == vm.picked?.id;
    return Material(
      color: selected ? c.emberTint : Colors.transparent,
      borderRadius: Radii.segment,
      child: InkWell(
        borderRadius: Radii.segment,
        onTap: () => widget.onPick(l.id),
        child: Padding(
          padding: Insets.viewEditorLayer.add(
            EdgeInsets.only(left: AppSpacing.md * l.depth),
          ),
          child: Row(
            spacing: AppSpacing.sm,
            children: [
              _glyph(context, PalettePart.ofType(l.type)),
              Expanded(
                child: Text(
                  l.id,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: TextStyle(
                    fontSize: FontSizes.md,
                    color: selected ? c.emberSoft : c.text2,
                  ),
                ),
              ),
              Text(
                l.type,
                style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
              ),
            ],
          ),
        ),
      ),
    );
  }

  List<Widget> _sideBody(BuildContext context) {
    final s = S.current;
    return switch (_side) {
      .elements => [
        for (final g in PaletteGroup.values) ...[
          _label(context, g.label),
          Gaps.caption,
          _tiles(context, g),
          Gaps.md,
        ],
        _note(context, s.viewEdElementsNote),
      ],
      .layers => [
        for (final l in vm.layers) _layer(context, l),
        Gaps.md,
        _note(context, s.viewEdLayersNote),
      ],
      .pages => [
        for (final p in vm.pages)
          _row(
            context,
            text: p.title,
            trailing: p.id,
            selected: p.id == vm.page,
            onTap: () => widget.onPage(p.id),
          ),
        Gaps.md,
        Align(
          alignment: .centerLeft,
          child: _small(s.viewEdAddPage, widget.onAddPage),
        ),
      ],
    };
  }

  Widget _left(BuildContext context) {
    final c = context.colors;
    return Container(
      width: AppSizes.viewEditorSide,
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(right: BorderSide(color: c.line1)),
      ),
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          Padding(
            padding: Insets.viewEditorPanel,
            child: PillTabs(
              equal: true,
              tabs: [
                for (final t in EditorSide.values)
                  PillTabVm(id: t.name, label: t.label),
              ],
              selected: _side.name,
              onSelect: (id) =>
                  setState(() => _side = EditorSide.values.byName(id)),
            ),
          ),
          Expanded(
            child: ListView(
              padding: Insets.viewEditorPanel,
              children: _sideBody(context),
            ),
          ),
        ],
      ),
    );
  }

  Widget _stage(BuildContext context) {
    final c = context.colors;
    if (!vm.reads) {
      return Center(child: _note(context, S.current.viewEdNoDraft));
    }
    return LayoutBuilder(
      builder: (context, box) {
        final room = box.maxWidth - AppSpacing.xl * 2;
        final frame = switch (vm.width.frame) {
          final w? => w.clamp(0.0, room),
          null => room,
        };
        return Align(
          alignment: .topCenter,
          child: Container(
            width: frame,
            margin: Insets.viewsLabFrame,
            child: Material(
              key: const ValueKey('editor-frame'),
              color: c.ground0,
              clipBehavior: .antiAlias,
              shape: RoundedRectangleBorder(
                borderRadius: Radii.panel,
                side: BorderSide(color: c.line2),
              ),
              child: ViewSurface(
                key: ValueKey(vm.surfaceId),
                surfaceId: vm.surfaceId,
                messages: vm.messages,
                data: const {},
                density: vm.width.density,
                format: vm.format,
                onAction: (_) {},
                picked: vm.picked?.id,
                onPick: widget.onPick,
              ),
            ),
          ),
        );
      },
    );
  }

  Widget _stepper(
    BuildContext context, {
    required String label,
    required String value,
    required VoidCallback? onLess,
    required VoidCallback? onMore,
  }) => Row(
    spacing: AppSpacing.sm,
    children: [
      Expanded(child: _note(context, label)),
      _small('−', onLess),
      SizedBox(
        width: AppSizes.viewEditorStep,
        child: Text(
          value,
          textAlign: .center,
          style: TextStyle(
            fontSize: FontSizes.md,
            color: context.colors.text1,
          ),
        ),
      ),
      _small('+', onMore),
    ],
  );

  Widget _right(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final p = vm.picked;
    return Container(
      width: AppSizes.flowInspector,
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(left: BorderSide(color: c.line1)),
      ),
      child: ListView(
        padding: Insets.viewEditorPanel,
        children: p == null
            ? [_note(context, s.viewEdNothingPicked)]
            : [
                _label(context, p.type),
                Text(p.id, style: Theme.of(context).textTheme.titleMedium),
                Gaps.md,
                if (p.columns case final columns?) ...[
                  _label(context, s.viewEdPlace),
                  Gaps.sm,
                  _stepper(
                    context,
                    label: s.viewEdWidth,
                    value: s.viewEdCols(columns),
                    onLess: columns > 1
                        ? () => widget.onCell(columns - 1)
                        : null,
                    onMore: columns < 12
                        ? () => widget.onCell(columns + 1)
                        : null,
                  ),
                  Gaps.sm,
                  _stepper(
                    context,
                    label: s.viewEdHeight,
                    value: switch (p.rows ?? 0) {
                      0 => s.viewEdAuto,
                      final n => s.viewEdRows(n),
                    },
                    onLess: (p.rows ?? 0) > 0
                        ? () => widget.onRows((p.rows ?? 0) - 1)
                        : null,
                    onMore: () => widget.onRows((p.rows ?? 0) + 1),
                  ),
                  Gaps.md,
                ],
                if (p.fields.isNotEmpty) ...[
                  _label(context, s.viewEdProperties),
                  Gaps.sm,
                  for (final f in p.fields) ...[
                    _PropField(
                      key: ValueKey('${p.id}/${f.name}'),
                      vm: f,
                      onDone: (text) => widget.onProp(f.name, text),
                    ),
                    Gaps.sm,
                  ],
                  _note(context, s.viewEdBindHint),
                  Gaps.md,
                ],
                if (!p.root) ...[
                  _label(context, s.viewEdOrder),
                  Gaps.sm,
                  Row(
                    spacing: AppSpacing.sm,
                    children: [
                      _small(s.viewEdEarlier, () => widget.onMove(-1)),
                      _small(s.viewEdLater, () => widget.onMove(1)),
                    ],
                  ),
                  Gaps.md,
                  Align(
                    alignment: .centerLeft,
                    child: SizedBox(
                      height: AppSizes.smallButton,
                      child: Button.danger(
                        label: s.viewEdRemove,
                        onPressed: widget.onRemove,
                        size: .small,
                        fontSize: FontSizes.md,
                      ),
                    ),
                  ),
                ],
              ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: context.colors.ground0,
    body: Column(
      crossAxisAlignment: .stretch,
      children: [
        _bar(context),
        Expanded(
          child: Row(
            crossAxisAlignment: .stretch,
            children: [
              _left(context),
              Expanded(child: _stage(context)),
              _right(context),
            ],
          ),
        ),
      ],
    ),
  );
}

/// One property of the picked part: its text is written when the field is
/// left or Enter is pressed, not on every key.
class _PropField extends StatefulWidget {
  const _PropField({required this.vm, required this.onDone, super.key});

  final EditorPropVm vm;
  final ValueChanged<String> onDone;

  @override
  State<_PropField> createState() => _PropFieldState();
}

class _PropFieldState extends State<_PropField> {
  late final _text = TextEditingController(text: widget.vm.text);
  final _focus = FocusNode();

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus) {
        _done();
      }
    });
  }

  @override
  void didUpdateWidget(_PropField old) {
    super.didUpdateWidget(old);
    // An undo or another edit changed it under the field.
    if (widget.vm.text != old.vm.text && widget.vm.text != _text.text) {
      _text.text = widget.vm.text;
    }
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _done() {
    if (_text.text != widget.vm.text) {
      widget.onDone(_text.text);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return TextField(
      controller: _text,
      focusNode: _focus,
      onSubmitted: (_) => _done(),
      style: TextStyle(
        fontSize: FontSizes.md,
        color: widget.vm.bound ? c.emberSoft : c.text1,
      ),
      decoration: InputDecoration(
        labelText: widget.vm.name,
        contentPadding: Insets.formField,
      ),
    );
  }
}
