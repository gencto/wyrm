import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../artifacts/artifact_declaration.dart';
import '../buttons/button.dart';
import '../buttons/pill_tabs.dart';
import '../charts/trend.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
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
  pages,
  menu;

  String get label => switch (this) {
    elements => S.current.viewEdElements,
    layers => S.current.viewEdLayers,
    pages => S.current.viewEdPages,
    menu => S.current.viewEdMenu,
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
  image('Image', '▣', .show),
  artifact('Artifact', '⌘', .show),
  shape('Shape', '◇', .show),
  pipe('Pipe', '━', .show),
  button('Button', '▶', .control),
  toggle('Switch', '◐', .control),
  slider('Slider', '─', .control),
  card('Card', '▢', .layout),
  text('Text', 'A', .layout),
  row('Row', '⇆', .layout),
  column('Column', '⇅', .layout),
  grid('Grid', '▦', .layout),
  canvas('Canvas', '▭', .layout),
  stack('Stack', '❐', .layout);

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
    artifact => S.current.viewPartTipArtifact,
    button => S.current.viewPartTipButton,
    toggle => S.current.viewPartTipSwitch,
    slider => S.current.viewPartTipSlider,
    card => S.current.viewPartTipCard,
    text => S.current.viewPartTipText,
    row => S.current.viewPartTipRow,
    column => S.current.viewPartTipColumn,
    grid => S.current.viewPartTipGrid,
    canvas => S.current.viewPartTipCanvas,
    stack => S.current.viewPartTipStack,
    image => S.current.viewPartTipImage,
    shape => S.current.viewPartTipShape,
    pipe => S.current.viewPartTipPipe,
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

/// A page of the draft, as its card in *Pages* shows it.
final class EditorPageVm extends Equatable {
  const EditorPageVm({
    required this.id,
    required this.title,
    this.elements = 0,
    this.grid = false,
    this.home = false,
    this.html = false,
    this.params = const [],
  });

  final String id;
  final String title;
  final int elements;

  /// It is an HTML file (ADR 0058).
  final bool html;

  /// Its root is a grid (a dashboard page).
  final bool grid;

  /// The project opens on it.
  final bool home;

  /// Its variables: the name and the node its value is a child of.
  final List<EditorParamVm> params;

  @override
  List<Object?> get props => [id, title, elements, grid, home, html, params];
}

/// A variable of a page.
final class EditorParamVm extends Equatable {
  const EditorParamVm(this.name, this.node);

  final String name;
  final String node;

  @override
  List<Object?> get props => [name, node];
}

/// One row of *Menu*: an entry of the project's menu.
final class EditorMenuRowVm extends Equatable {
  const EditorMenuRowVm({
    required this.path,
    required this.text,
    this.group = false,
    this.nested = false,
    this.each,
    this.param,
  });

  /// Where it is: `2`, or `2/0` inside a group.
  final String path;
  final String text;
  final bool group;

  /// It is a page of a group.
  final bool nested;

  /// The variable it shows one item per child of.
  final String? each;

  /// The variable of its own page (a page entry), which it can show one
  /// item per child of.
  final String? param;

  @override
  List<Object?> get props => [path, text, group, nested, each, param];
}

/// What *Menu* starts on the picked entry.
enum EditorMenuAct { addPage, earlier, later, nest, eachOn, eachOff, remove }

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

/// What a part does when it is pressed.
enum EditorActKind {
  none,
  set,
  invoke,
  open;

  String get label => switch (this) {
    none => S.current.viewEdActNone,
    set => S.current.viewEdActSet,
    invoke => S.current.viewEdActInvoke,
    open => S.current.viewEdActOpen,
  };
}

/// The fields of *On press*.
enum EditorActField {
  key,
  value,
  action,
  page,
  confirm,
  enabledPath,
  enabledEquals,
}

/// *On press* of the picked part, every field as text.
final class EditorActionVm extends Equatable {
  const EditorActionVm({
    required this.kind,
    this.key = '',
    this.value = '',
    this.action = '',
    this.page = '',
    this.confirm = '',
    this.enabledPath = '',
    this.enabledEquals = '',
    this.asks = true,
  });

  final EditorActKind kind;
  final String key;
  final String value;
  final String action;
  final String page;
  final String confirm;
  final String enabledPath;
  final String enabledEquals;

  /// The part takes *Ask first* and *Enabled when*.
  final bool asks;

  @override
  List<Object?> get props => [
    kind,
    key,
    value,
    action,
    page,
    confirm,
    enabledPath,
    enabledEquals,
    asks,
  ];
}

/// The kinds of page *Pages* adds.
enum EditorPageKind {
  /// A dashboard: a grid of 12 columns.
  grid,

  /// A mimic: a sheet of a fixed size, its parts placed freely.
  canvas,

  /// An HTML file taken from the disk (ADR 0058).
  html;

  String get add => switch (this) {
    grid => S.current.viewEdAddPage,
    canvas => S.current.viewEdAddMimic,
    html => S.current.viewEdImportPage,
  };
}

/// The sides of a part's box on a canvas.
enum EditorBoxSide {
  x,
  y,
  w,
  h;

  String get label => switch (this) {
    x => S.current.viewEdBoxX,
    y => S.current.viewEdBoxY,
    w => S.current.viewEdWidth,
    h => S.current.viewEdHeight,
  };
}

/// The picked part's box on its canvas, in the sheet's units.
final class EditorBoxVm extends Equatable {
  const EditorBoxVm({
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    this.percent = false,
  });

  final int x;
  final int y;
  final int w;
  final int h;

  /// In percent of a stack's area; else in the units of a canvas's sheet.
  final bool percent;

  int at(EditorBoxSide side) => switch (side) {
    .x => x,
    .y => y,
    .w => w,
    .h => h,
  };

  @override
  List<Object?> get props => [x, y, w, h, percent];
}

/// One edit of where the picked part sits: its cell on a grid, or its box
/// on a canvas.
sealed class EditorPlaceEdit {
  const EditorPlaceEdit();
}

/// Its width on the grid, in columns, at the stage's width.
final class EditorPlaceColumns extends EditorPlaceEdit {
  const EditorPlaceColumns(this.columns);

  final int columns;
}

/// Its height on the grid, in rows; 0: as high as its content.
final class EditorPlaceRows extends EditorPlaceEdit {
  const EditorPlaceRows(this.rows);

  final int rows;
}

/// One side of its box on the canvas.
final class EditorPlaceBox extends EditorPlaceEdit {
  const EditorPlaceBox(this.side, this.value);

  final EditorBoxSide side;
  final int value;
}

/// A part dragged on the stage to a box: the part [id] is picked and
/// takes it.
final class EditorPlaceDrag extends EditorPlaceEdit {
  const EditorPlaceDrag(
    this.id, {
    required this.x,
    required this.y,
    required this.w,
    required this.h,
  });

  final String id;
  final int x;
  final int y;
  final int w;
  final int h;
}

/// How a condition of *Rules* compares its key's value with its own.
enum EditorCompare {
  equals('='),
  not('≠'),
  above('>'),
  below('<');

  const EditorCompare(this.sign);

  /// The sign on its chip.
  final String sign;

  String get label => switch (this) {
    equals => S.current.viewEdCmpEquals,
    not => S.current.viewEdCmpNot,
    above => S.current.viewEdCmpAbove,
    below => S.current.viewEdCmpBelow,
  };
}

/// The state a rule gives its part: a role the style guide colours.
enum EditorRuleState {
  normal(ViewState.normal),
  on(ViewState.on),
  warn(ViewState.warn),
  alarm(ViewState.alarm),
  off(ViewState.off);

  const EditorRuleState(this.state);

  /// How the views draw it.
  final ViewState state;

  String get label => switch (this) {
    normal => S.current.viewEdStateNormal,
    on => S.current.viewEdStateOn,
    warn => S.current.viewEdStateWarn,
    alarm => S.current.viewEdStateAlarm,
    off => S.current.viewEdStateOff,
  };
}

/// A condition of *Rules*, as typed.
final class EditorCondVm extends Equatable {
  const EditorCondVm({
    this.key = '',
    this.compare = EditorCompare.equals,
    this.value = '',
  });

  final String key;
  final EditorCompare compare;
  final String value;

  @override
  List<Object?> get props => [key, compare, value];
}

/// One rule: the state the part shows while its condition holds.
final class EditorRuleVm extends Equatable {
  const EditorRuleVm({required this.when, required this.state});

  final EditorCondVm when;
  final EditorRuleState state;

  @override
  List<Object?> get props => [when, state];
}

/// *Rules* of the picked part.
final class EditorRulesVm extends Equatable {
  const EditorRulesVm({
    this.show = const EditorCondVm(),
    this.rules = const [],
    this.states = false,
  });

  /// *Show when*; an empty key: always.
  final EditorCondVm show;
  final List<EditorRuleVm> rules;

  /// The part has a state a rule can give.
  final bool states;

  @override
  List<Object?> get props => [show, rules, states];
}

/// One edit of *Rules*. A condition is named by its rule's place; null is
/// *Show when*.
sealed class EditorRuleEdit {
  const EditorRuleEdit();
}

final class EditorRuleKey extends EditorRuleEdit {
  const EditorRuleKey(this.at, this.text);

  final int? at;
  final String text;
}

final class EditorRuleCompare extends EditorRuleEdit {
  const EditorRuleCompare(this.at, this.compare);

  final int? at;
  final EditorCompare compare;
}

final class EditorRuleValue extends EditorRuleEdit {
  const EditorRuleValue(this.at, this.text);

  final int? at;
  final String text;
}

final class EditorRuleStated extends EditorRuleEdit {
  const EditorRuleStated(this.at, this.state);

  final int at;
  final EditorRuleState state;
}

final class EditorRuleAdd extends EditorRuleEdit {
  const EditorRuleAdd();
}

final class EditorRuleRemove extends EditorRuleEdit {
  const EditorRuleRemove(this.at);

  final int at;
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
    this.action,
    this.rules,
    this.box,
  });

  final String id;
  final String type;
  final List<EditorPropVm> fields;

  /// What it does when pressed; null for a part that does not act.
  final EditorActionVm? action;

  /// When it is shown and what state it takes; null for the page's root.
  final EditorRulesVm? rules;

  /// Its width in columns at the stage's width; null: not on a grid.
  final int? columns;

  /// Its height in rows; 0: as high as its content.
  final int? rows;

  /// Its box; null: not on a canvas.
  final EditorBoxVm? box;

  /// It is the page's root: it is not moved or removed.
  final bool root;

  @override
  List<Object?> get props => [
    id,
    type,
    fields,
    columns,
    rows,
    root,
    action,
    rules,
    box,
  ];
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
    this.menu = const [],
    this.menuPicked,
    this.stageParam,
    this.artifact,
    this.stageFile,
  });

  /// The declaration of the HTML page on the stage or of the picked part.
  final ArtifactDeclarationVm? artifact;

  /// The page on the stage is this HTML file: it has no parts to edit.
  final String? stageFile;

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

  /// The project's menu, the entry picked in it, and the variable of the
  /// page on the stage (an entry can show one item per child of it).
  final List<EditorMenuRowVm> menu;
  final String? menuPicked;
  final String? stageParam;

  @override
  List<Object?> get props => [
    artifact,
    stageFile,
    menu,
    menuPicked,
    stageParam,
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
    required this.onAllowWrites,
    required this.onWidth,
    required this.onUndo,
    required this.onPreview,
    required this.onPublish,
    required this.onAdd,
    required this.onPick,
    required this.onPlace,
    required this.onMove,
    required this.onRemove,
    required this.onProp,
    required this.onMenuPick,
    required this.onMenu,
    required this.onAddGroup,
    required this.onBind,
    required this.onActKind,
    required this.onActField,
    required this.onRule,
    super.key,
  });

  final ViewEditorVm vm;
  final WindowBarVm window;
  final VoidCallback onBack;
  final ValueChanged<String> onPage;
  final ValueChanged<EditorPageKind> onAddPage;

  /// *Allow setting values* of the HTML page shown.
  final ValueChanged<bool> onAllowWrites;
  final ValueChanged<EditorWidth> onWidth;

  /// One edit back, or (true) forward again.
  final ValueChanged<bool> onUndo;
  final VoidCallback onPreview;
  final VoidCallback onPublish;

  /// A part of the palette, by its name in the catalog.
  final ValueChanged<String> onAdd;

  /// A part picked on the stage or in *Layers*, by its id.
  final ValueChanged<String> onPick;

  /// The picked part's width in columns, and its height in rows.
  /// Where the picked part sits: its cell, or its box.
  final ValueChanged<EditorPlaceEdit> onPlace;

  /// The picked part moves this many places among its neighbours.
  final ValueChanged<int> onMove;
  final VoidCallback onRemove;

  /// The picked part's property, as typed.
  final FieldEdited onProp;

  /// An entry picked in *Menu*, by its path; what is started on it; and
  /// *+ Group*.
  final ValueChanged<String> onMenuPick;
  final ValueChanged<EditorMenuAct> onMenu;
  final VoidCallback onAddGroup;

  /// *Bind…* of the picked part's property, by its name.
  final ValueChanged<String> onBind;

  /// *On press* of the picked part: what it does, and a field as typed.
  final ValueChanged<EditorActKind> onActKind;
  final EnumFieldEdited<EditorActField> onActField;

  /// An edit of the picked part's *Rules*.
  final ValueChanged<EditorRuleEdit> onRule;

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
            _small(
              s.viewEdUndo,
              vm.canUndo ? () => widget.onUndo(false) : null,
            ),
            _small(s.viewEdRedo, vm.canRedo ? () => widget.onUndo(true) : null),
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
              if (selected && l.depth > 0)
                ..._partActs(context)
              else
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

  /// A page of the draft: its name, what kind it is, how much is on it,
  /// its variables.
  Widget _pageCard(BuildContext context, EditorPageVm p) {
    final c = context.colors;
    final s = S.current;
    final selected = p.id == vm.page;
    return Material(
      color: c.ground2,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.control,
        side: BorderSide(color: selected ? c.emberLine : c.line1),
      ),
      clipBehavior: .antiAlias,
      child: InkWell(
        onTap: () => widget.onPage(p.id),
        child: Padding(
          padding: Insets.card,
          child: Column(
            crossAxisAlignment: .start,
            spacing: AppSpacing.xs,
            children: [
              Row(
                spacing: AppSpacing.sm,
                children: [
                  Expanded(
                    child: Text(
                      p.title,
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: TextStyle(
                        fontSize: FontSizes.md,
                        fontWeight: .w600,
                        color: selected ? c.emberSoft : c.text1,
                      ),
                    ),
                  ),
                  Text(
                    p.html
                        ? 'HTML'
                        : p.grid
                        ? s.viewEdPageGrid
                        : s.viewEdPageFree,
                    style: mono(size: FontSizes.sm, color: c.text3),
                  ),
                ],
              ),
              _note(
                context,
                [
                  if (!p.html) s.viewEdPageElements(p.elements),
                  if (p.home) s.viewEdPageHome,
                ].join(' · '),
              ),
              for (final v in p.params)
                Text(
                  s.viewEdPageParam('{${v.name}}', v.node),
                  style: mono(size: FontSizes.sm, color: c.emberSoft),
                ),
            ],
          ),
        ),
      ),
    );
  }

  /// A small square button of a picked menu entry: a glyph, its words on
  /// hover.
  Widget _iconAct(
    BuildContext context,
    String glyph,
    String tip,
    VoidCallback onTap, {
    bool danger = false,
  }) {
    final c = context.colors;
    return Tooltip(
      message: tip,
      child: Material(
        color: danger ? c.badTint : c.ground3,
        borderRadius: Radii.segment,
        clipBehavior: .antiAlias,
        child: InkWell(
          onTap: onTap,
          child: SizedBox.square(
            dimension: AppSizes.flowInspectorButton,
            child: Center(
              child: Text(
                glyph,
                style: TextStyle(
                  fontSize: FontSizes.md,
                  color: danger ? c.badText : c.text1,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  /// The picked part's own small buttons: earlier, later, remove.
  List<Widget> _partActs(BuildContext context) {
    final s = S.current;
    return [
      _iconAct(context, '↑', s.viewEdEarlier, () => widget.onMove(-1)),
      _iconAct(context, '↓', s.viewEdLater, () => widget.onMove(1)),
      _iconAct(context, '✕', s.viewEdRemove, widget.onRemove, danger: true),
    ];
  }

  /// One entry of the menu; the picked one carries its actions.
  Widget _menuRow(BuildContext context, EditorMenuRowVm m) {
    final s = S.current;
    final c = context.colors;
    final picked = m.path == vm.menuPicked;
    void act(EditorMenuAct a) => widget.onMenu(a);
    final each = switch (m) {
      _ when m.nested => null,
      EditorMenuRowVm(each: _?, group: true) => (
        s.viewEdMenuGroupList,
        EditorMenuAct.eachOff,
      ),
      EditorMenuRowVm(each: _?) => (s.viewEdMenuEachOff, EditorMenuAct.eachOff),
      EditorMenuRowVm(group: true) => switch (vm.stageParam) {
        final p? => (s.viewEdMenuEach('{$p}'), EditorMenuAct.eachOn),
        null => null,
      },
      EditorMenuRowVm(:final param?) => (
        s.viewEdMenuEach('{$param}'),
        EditorMenuAct.eachOn,
      ),
      _ => null,
    };
    return Material(
      color: picked ? c.emberTint : Colors.transparent,
      borderRadius: Radii.segment,
      clipBehavior: .antiAlias,
      child: InkWell(
        onTap: () => widget.onMenuPick(m.path),
        child: Padding(
          padding: m.nested
              ? Insets.viewEditorLayer.add(Insets.viewEditorNested)
              : Insets.viewEditorLayer,
          child: Column(
            crossAxisAlignment: .start,
            spacing: AppSpacing.sm,
            children: [
              Row(
                spacing: AppSpacing.sm,
                children: [
                  Expanded(
                    child: Text(
                      m.text,
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: TextStyle(
                        fontSize: FontSizes.md,
                        fontWeight: m.group ? .w600 : .w400,
                        color: picked ? c.emberSoft : c.text2,
                      ),
                    ),
                  ),
                  Flexible(
                    child: Text(
                      [
                        if (m.group) s.viewEdMenuGroup,
                        if (m.each case final e?) s.viewEdMenuPerChild('{$e}'),
                      ].join(' · '),
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
                    ),
                  ),
                ],
              ),
              if (picked)
                Row(
                  spacing: AppSpacing.xs,
                  children: [
                    _iconAct(
                      context,
                      '↑',
                      s.viewEdEarlier,
                      () => act(.earlier),
                    ),
                    _iconAct(context, '↓', s.viewEdLater, () => act(.later)),
                    if (!m.group)
                      _iconAct(
                        context,
                        m.nested ? '⇤' : '⇥',
                        m.nested ? s.viewEdMenuUnnest : s.viewEdMenuNest,
                        () => act(.nest),
                      ),
                    const Spacer(),
                    _iconAct(
                      context,
                      '✕',
                      s.remove,
                      () => act(.remove),
                      danger: true,
                    ),
                  ],
                ),
              // On a line of its own: its words are long.
              if (each case (final label, final what)? when picked)
                Align(
                  alignment: .centerLeft,
                  child: _small(label, () => act(what)),
                ),
            ],
          ),
        ),
      ),
    );
  }

  List<Widget> _menuBody(BuildContext context) {
    final s = S.current;
    return [
      Wrap(
        spacing: AppSpacing.sm,
        runSpacing: AppSpacing.sm,
        children: [
          _small(s.viewEdMenuAddPage, () => widget.onMenu(.addPage)),
          _small(s.viewEdMenuAddGroup, widget.onAddGroup),
        ],
      ),
      Gaps.md,
      if (vm.menu.isEmpty) _note(context, s.viewEdMenuEmpty),
      for (final m in vm.menu) _menuRow(context, m),
      Gaps.md,
      _note(context, s.viewEdMenuNote),
    ];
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
        for (final p in vm.pages) ...[_pageCard(context, p), Gaps.sm],
        Wrap(
          spacing: AppSpacing.xs,
          runSpacing: AppSpacing.xs,
          children: [
            for (final k in EditorPageKind.values)
              _small(k.add, () => widget.onAddPage(k)),
          ],
        ),
        Gaps.md,
        _note(context, s.viewEdPagesNote),
      ],
      .menu => _menuBody(context),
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
    if (vm.stageFile case final file?) {
      return Center(
        child: Column(
          mainAxisSize: .min,
          spacing: AppSpacing.sm,
          children: [
            Text(file, style: Theme.of(context).textTheme.titleMedium),
            _note(context, S.current.artifactInBuilder),
          ],
        ),
      );
    }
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
                onBox: (m) => widget.onPlace(
                  EditorPlaceDrag(m.id, x: m.x, y: m.y, w: m.w, h: m.h),
                ),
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

  /// One choice of a few: a chip, the chosen one in ember. [color] is the
  /// colour of its words when they stand for a state.
  Widget _choice(
    BuildContext context,
    String label, {
    required bool chosen,
    required VoidCallback onTap,
    Color? color,
    Key? key,
  }) {
    final c = context.colors;
    return Material(
      key: key,
      color: chosen ? c.emberTint : c.ground2,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.control,
        side: BorderSide(color: chosen ? c.emberLine : c.line1),
      ),
      clipBehavior: .antiAlias,
      child: InkWell(
        onTap: onTap,
        child: Padding(
          padding: Insets.viewEditorLayer,
          child: Text(
            label,
            style: TextStyle(
              fontSize: FontSizes.md,
              color: color ?? (chosen ? c.emberSoft : c.text2),
            ),
          ),
        ),
      ),
    );
  }

  /// *On press* of the picked part [id]: what it does and with what.
  List<Widget> _onPress(BuildContext context, String id, EditorActionVm a) {
    final s = S.current;
    Widget field(EditorActField f, String label, String text) => Padding(
      padding: Insets.viewEditorField,
      child: _PropField(
        key: ValueKey('$id/act/${f.name}'),
        vm: EditorPropVm(name: label, text: text),
        onDone: (t) => widget.onActField(f, t),
      ),
    );
    return [
      _label(context, s.viewEdOnPress),
      Gaps.sm,
      Wrap(
        spacing: AppSpacing.xs,
        runSpacing: AppSpacing.xs,
        children: [
          for (final k in EditorActKind.values)
            _choice(
              context,
              k.label,
              chosen: k == a.kind,
              onTap: () => widget.onActKind(k),
            ),
        ],
      ),
      Gaps.sm,
      ...switch (a.kind) {
        .none => const <Widget>[],
        .set => [
          field(.key, s.viewEdActKey, a.key),
          field(.value, s.viewEdActValue, a.value),
        ],
        .invoke => [
          field(.key, s.viewEdActNode, a.key),
          field(.action, s.viewEdActAction, a.action),
        ],
        .open => [
          Wrap(
            spacing: AppSpacing.xs,
            runSpacing: AppSpacing.xs,
            children: [
              for (final p in vm.pages)
                _choice(
                  context,
                  p.title,
                  chosen: p.id == a.page,
                  onTap: () => widget.onActField(.page, p.id),
                ),
            ],
          ),
          Gaps.sm,
        ],
      },
      if (a.asks && a.kind != .none) ...[
        field(.confirm, s.viewEdActAsk, a.confirm),
        _note(context, s.viewEdActAskNote),
        Gaps.sm,
        field(.enabledPath, s.viewEdActEnabled, a.enabledPath),
        field(.enabledEquals, s.viewEdActEquals, a.enabledEquals),
      ],
      if (a.kind != .none) _note(context, s.viewEdActNote),
      Gaps.md,
    ];
  }

  /// One condition of the picked part [id]: its key, then how it is
  /// compared and with what. [at] is its rule's place; null: *Show when*,
  /// whose comparison is asked for once it has a key.
  List<Widget> _condition(
    BuildContext context,
    String id,
    int? at,
    EditorCondVm cond, {
    required String keyLabel,
    Widget? end,
  }) {
    final s = S.current;
    final where = at == null ? 'show' : 'rule$at';
    return [
      Row(
        spacing: AppSpacing.xs,
        children: [
          Expanded(
            child: _PropField(
              key: ValueKey('$id/$where/key'),
              vm: EditorPropVm(name: keyLabel, text: cond.key, bound: true),
              onDone: (t) => widget.onRule(EditorRuleKey(at, t)),
            ),
          ),
          ?end,
        ],
      ),
      Gaps.sm,
      if (at != null || cond.key.isNotEmpty) ...[
        Row(
          spacing: AppSpacing.xs,
          children: [
            for (final k in EditorCompare.values)
              Tooltip(
                message: k.label,
                child: _choice(
                  context,
                  k.sign,
                  chosen: k == cond.compare,
                  onTap: () => widget.onRule(EditorRuleCompare(at, k)),
                ),
              ),
            Expanded(
              child: _PropField(
                key: ValueKey('$id/$where/value'),
                vm: EditorPropVm(name: s.viewEdActValue, text: cond.value),
                onDone: (t) => widget.onRule(EditorRuleValue(at, t)),
              ),
            ),
          ],
        ),
        Gaps.sm,
      ],
    ];
  }

  /// *Rules* of the picked part [id]: when it is shown, and the state its
  /// rules give it.
  List<Widget> _rules(BuildContext context, String id, EditorRulesVm r) {
    final s = S.current;
    final c = context.colors;
    return [
      _label(context, s.viewEdRules),
      Gaps.sm,
      ..._condition(context, id, null, r.show, keyLabel: s.viewEdShowWhen),
      _note(context, s.viewEdShowNote),
      Gaps.md,
      if (r.states) ...[
        _label(context, s.viewEdStateRules),
        Gaps.sm,
        for (final (i, rule) in r.rules.indexed) ...[
          ..._condition(
            context,
            id,
            i,
            rule.when,
            keyLabel: s.viewEdRuleWhen(i + 1),
            end: _iconAct(
              context,
              '✕',
              s.viewEdRemoveRule,
              () => widget.onRule(EditorRuleRemove(i)),
              danger: true,
            ),
          ),
          Wrap(
            spacing: AppSpacing.xs,
            runSpacing: AppSpacing.xs,
            children: [
              for (final st in EditorRuleState.values)
                _choice(
                  context,
                  st.label,
                  key: ValueKey('rule$i-${st.name}'),
                  chosen: st == rule.state,
                  color: st.state.of(c),
                  onTap: () => widget.onRule(EditorRuleStated(i, st)),
                ),
            ],
          ),
          Gaps.md,
        ],
        Align(
          alignment: .centerLeft,
          child: _small(
            s.viewEdAddRule,
            () => widget.onRule(const EditorRuleAdd()),
          ),
        ),
        Gaps.sm,
        _note(context, s.viewEdRulesNote),
        Gaps.md,
      ],
    ];
  }

  List<Widget> _declaration(BuildContext context, ArtifactDeclarationVm a) => [
    _label(context, S.current.viewEdArtifactStage),
    Gaps.sm,
    ArtifactDeclaration(vm: a, onAllow: widget.onAllowWrites),
  ];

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
            ? [
                if (vm.artifact case final a?)
                  ..._declaration(context, a)
                else
                  _note(context, s.viewEdNothingPicked),
              ]
            : [
                _label(context, p.type),
                Row(
                  spacing: AppSpacing.xs,
                  children: [
                    Expanded(
                      child: Text(
                        p.id,
                        maxLines: 1,
                        overflow: .ellipsis,
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                    ),
                    if (!p.root) ..._partActs(context),
                  ],
                ),
                Gaps.md,
                if (p.columns case final columns?) ...[
                  _label(context, s.viewEdPlace),
                  Gaps.sm,
                  _stepper(
                    context,
                    label: s.viewEdWidth,
                    value: s.viewEdCols(columns),
                    onLess: columns > 1
                        ? () => widget.onPlace(EditorPlaceColumns(columns - 1))
                        : null,
                    onMore: columns < 12
                        ? () => widget.onPlace(EditorPlaceColumns(columns + 1))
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
                        ? () =>
                              widget.onPlace(EditorPlaceRows((p.rows ?? 0) - 1))
                        : null,
                    onMore: () =>
                        widget.onPlace(EditorPlaceRows((p.rows ?? 0) + 1)),
                  ),
                  Gaps.md,
                ],
                if (p.box case final box?) ...[
                  _label(
                    context,
                    box.percent ? s.viewEdPlaceStack : s.viewEdPlaceCanvas,
                  ),
                  Gaps.sm,
                  for (final pair in const [
                    [EditorBoxSide.x, EditorBoxSide.y],
                    [EditorBoxSide.w, EditorBoxSide.h],
                  ]) ...[
                    Row(
                      spacing: AppSpacing.sm,
                      children: [
                        for (final side in pair)
                          Expanded(
                            child: _PropField(
                              key: ValueKey('${p.id}/box/${side.name}'),
                              vm: EditorPropVm(
                                name: side.label,
                                text: '${box.at(side)}',
                              ),
                              onDone: (t) {
                                if (int.tryParse(t.trim()) case final n?) {
                                  widget.onPlace(EditorPlaceBox(side, n));
                                }
                              },
                            ),
                          ),
                      ],
                    ),
                    Gaps.sm,
                  ],
                  _note(
                    context,
                    box.percent ? s.viewEdBoxNotePercent : s.viewEdBoxNote,
                  ),
                  Gaps.md,
                ],
                if (p.fields.isNotEmpty) ...[
                  _label(context, s.viewEdProperties),
                  Gaps.sm,
                  for (final f in p.fields) ...[
                    // As a field of the flow inspector: the field, then
                    // the link button beside it.
                    Row(
                      children: [
                        Expanded(
                          child: _PropField(
                            key: ValueKey('${p.id}/${f.name}'),
                            vm: f,
                            onDone: (text) => widget.onProp(f.name, text),
                          ),
                        ),
                        Gaps.hFlowInspectorButtons,
                        SizedBox(
                          width: AppSizes.flowInspectorButton,
                          height: AppSizes.flowControl,
                          child: IconButton(
                            key: ValueKey('bind-${f.name}'),
                            tooltip: s.viewEdBind,
                            padding: EdgeInsets.zero,
                            onPressed: () => widget.onBind(f.name),
                            icon: AppIconView(
                              AppIcon.uiBind,
                              size: AppSizes.flowInspectorIcon,
                              color: f.bound ? c.emberSoft : c.text3,
                            ),
                          ),
                        ),
                      ],
                    ),
                    Gaps.sm,
                  ],
                  _note(context, s.viewEdBindHint),
                  Gaps.md,
                ],
                if (vm.artifact case final a?) ...[
                  ..._declaration(context, a),
                  Gaps.md,
                ],
                if (p.action case final a?) ..._onPress(context, p.id, a),
                if (p.rules case final r?) ..._rules(context, p.id, r),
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
        fontSize: FontSizes.lg,
        color: widget.vm.bound ? c.emberSoft : c.text1,
      ),
      decoration: InputDecoration(
        labelText: widget.vm.name,
        contentPadding: Insets.formField,
      ),
    );
  }
}
