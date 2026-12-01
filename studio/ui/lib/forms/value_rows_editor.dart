import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../inputs/switch_row.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'param_form.dart';

/// What the value of one row of a [ValueRowsEditor] is: the kind its own
/// field edits, picked per row.
enum RowKind {
  text,
  number,
  flag,
  list,
  map,
  none;

  /// The kind [v] is edited as.
  static RowKind of(ParamValue v) => switch (v) {
    NumberValue() => number,
    FlagValue() => flag,
    ListValue() => list,
    MapValue() => map,
    NoValue() || ClearedValue() => none,
    TextValue() || FileValue() => text,
  };

  /// [v] as a value of this kind: kept where it is one, else the kind's
  /// empty value (a text keeps what it showed).
  ParamValue from(ParamValue v) => switch (this) {
    _ when of(v) == this => v,
    text => TextValue(v.shown ?? ''),
    number => switch (num.tryParse(v.shown ?? '')) {
      final n? => NumberValue(n),
      null => const NoValue(),
    },
    flag => const FlagValue(on: false),
    list => const ListValue(IListConst([])),
    map => const MapValue(IListConst([])),
    none => const NoValue(),
  };

  String get label => switch (this) {
    text => S.current.rowsKindText,
    number => S.current.rowsKindNumber,
    flag => S.current.rowsKindFlag,
    list => S.current.rowsKindList,
    map => S.current.rowsKindMap,
    none => S.current.rowsKindNone,
  };
}

/// The editor of a list or a map parameter (#181): one row per item, or
/// per field with its key; each row picks the kind of its value and edits
/// it in a field of that kind; ✕ removes it, Add appends a text row. A
/// map's row with no key, or with a key another row has, says so under it
/// and makes the value not [ParamValue.sendable]: the form holds its
/// submit until each row has a key of its own; no row is ever dropped (a
/// map that came with a field keyed `""` shows that row so, to be named).
/// An
/// item that is a list or a map is edited by the same rows inside, up to
/// [maxDepth] levels; one nested deeper is kept as it came and only named.
///
/// Uncontrolled, as [ParamForm] is: [value] seeds the rows once, and every
/// change hands the whole [ListValue] or [MapValue] to [onChanged].
class ValueRowsEditor extends StatefulWidget {
  const ValueRowsEditor({
    required this.value,
    required this.map,
    required this.onChanged,
    this.enabled = true,
    this.depth = 0,
    super.key,
  });

  /// The rows' first value: a [ListValue] or a [MapValue]; anything else
  /// starts with no rows.
  final ParamValue value;

  /// The rows are a map's fields, each with its key.
  final bool map;
  final ValueChanged<ParamValue> onChanged;
  final bool enabled;

  /// How deep these rows sit in the value (0: the field's own).
  final int depth;

  /// The deepest level whose rows can hold a list or a map.
  static const maxDepth = 4;

  @override
  State<ValueRowsEditor> createState() => _ValueRowsEditorState();
}

/// One row as the editor holds it: [id] keeps its fields while rows above
/// it come and go.
final class _Row {
  _Row(this.id, this.key, this.kind, this.value);

  final int id;
  String key;
  RowKind kind;
  ParamValue value;
}

class _ValueRowsEditorState extends State<ValueRowsEditor> {
  var _next = 0;
  late final List<_Row> _rows = switch (widget.value) {
    ListValue(:final items) => [
      for (final v in items) _Row(_next++, '', RowKind.of(v), v),
    ],
    MapValue(:final fields) => [
      for (final f in fields)
        _Row(_next++, f.key, RowKind.of(f.value), f.value),
    ],
    _ => [],
  };

  void _changed() {
    widget.onChanged(
      widget.map
          // every row, a bad key too: the value is not sendable then, and
          // the form holds its submit; no row is dropped
          ? MapValue([for (final r in _rows) MapField(r.key, r.value)].lock)
          : ListValue([for (final r in _rows) r.value].lock),
    );
  }

  void _edit(VoidCallback change) {
    setState(change);
    _changed();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        if (_rows.isEmpty)
          Text(
            widget.map ? s.rowsEmptyMap : s.rowsEmptyList,
            style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
          ),
        for (final r in _rows) _row(r, c),
        Align(
          alignment: .centerLeft,
          child: Button.quiet(
            label: widget.map ? s.rowsAddField : s.rowsAddItem,
            icon: AppIcon.uiAdd,
            size: ButtonSize.small,
            fontSize: FontSizes.sm,
            onPressed: widget.enabled
                ? () => _edit(
                    () => _rows.add(
                      _Row(_next++, '', RowKind.text, const TextValue('')),
                    ),
                  )
                : null,
          ),
        ),
      ],
    );
  }

  /// What is wrong with the key of [r]; null when it is a key of its own.
  String? _keyError(_Row r) => !widget.map
      ? null
      : r.key.isEmpty
      ? S.current.rowsKeyMissing
      : _rows.where((x) => x.key == r.key).length > 1
      ? S.current.rowsKeyTwice(r.key)
      : null;

  Widget _row(_Row r, AppColors c) {
    final nested = r.kind == RowKind.list || r.kind == RowKind.map;
    final keyError = _keyError(r);
    final deep = widget.depth >= ValueRowsEditor.maxDepth;
    return Column(
      key: ValueKey(r.id),
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        Row(
          spacing: AppSpacing.sm,
          children: [
            if (widget.map)
              Expanded(
                child: _text(
                  c,
                  key: ValueKey('${r.id}/key'),
                  initial: r.key,
                  hint: S.current.rowsKey,
                  bad: keyError != null,
                  onChanged: (k) => _edit(() => r.key = k),
                ),
              ),
            _kind(r, c, deep: deep),
            if (!nested) Expanded(child: _value(r, c)),
            if (nested) const Spacer(),
            Tooltip(
              message: S.current.rowsRemove,
              child: Button.quiet(
                label: '',
                icon: AppIcon.uiClose,
                size: ButtonSize.small,
                onPressed: widget.enabled
                    ? () => _edit(() => _rows.remove(r))
                    : null,
              ),
            ),
          ],
        ),
        if (keyError != null)
          Text(
            keyError,
            style: TextStyle(fontSize: FontSizes.sm, color: c.bad),
          ),
        if (nested)
          Padding(
            padding: Insets.nestedRows,
            child: deep
                ? Text(
                    S.current.rowsTooDeep,
                    style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
                  )
                : ValueRowsEditor(
                    key: ValueKey('${r.id}/${r.kind.name}'),
                    value: r.value,
                    map: r.kind == RowKind.map,
                    enabled: widget.enabled,
                    depth: widget.depth + 1,
                    onChanged: (v) => _edit(() => r.value = v),
                  ),
          ),
      ],
    );
  }

  /// The kind of [r]'s value; past [ValueRowsEditor.maxDepth] a row holds
  /// no new list or map.
  Widget _kind(_Row r, AppColors c, {required bool deep}) =>
      DropdownButton<RowKind>(
        value: r.kind,
        isDense: true,
        underline: const SizedBox.shrink(),
        icon: AppIconView(
          AppIcon.uiChevronDown,
          size: IconSizes.sm,
          color: c.text3,
        ),
        dropdownColor: c.ground3,
        style: mono(size: FontSizes.sm, color: c.text2),
        items: [
          for (final k in RowKind.values)
            if (!deep || k == r.kind || (k != RowKind.list && k != .map))
              DropdownMenuItem(value: k, child: Text(k.label)),
        ],
        onChanged: widget.enabled
            ? (k) {
                if (k != null && k != r.kind) {
                  _edit(() {
                    r
                      ..kind = k
                      ..value = k.from(r.value);
                  });
                }
              }
            : null,
      );

  Widget _value(_Row r, AppColors c) => switch (r.kind) {
    RowKind.flag => Align(
      alignment: .centerLeft,
      child: AppSwitch(
        value: r.value == const FlagValue(on: true),
        onChanged: widget.enabled
            ? (on) => _edit(() => r.value = FlagValue(on: on))
            : null,
      ),
    ),
    // null has nothing to type
    RowKind.none => const SizedBox.shrink(),
    RowKind.number => _text(
      c,
      key: ValueKey('${r.id}/number'),
      initial: r.value.shown ?? '',
      number: true,
      // what is typed so far and is no number yet is no value
      onChanged: (t) => _edit(
        () => r.value = switch (num.tryParse(t)) {
          final n? => NumberValue(n),
          null => const NoValue(),
        },
      ),
    ),
    RowKind.text || RowKind.list || RowKind.map => _text(
      c,
      key: ValueKey('${r.id}/text'),
      initial: r.value.shown ?? '',
      onChanged: (t) => _edit(() => r.value = TextValue(t)),
    ),
  };

  Widget _text(
    AppColors c, {
    required Key key,
    required String initial,
    required ValueChanged<String> onChanged,
    String? hint,
    bool number = false,
    bool bad = false,
  }) => TextFormField(
    key: key,
    initialValue: initial,
    enabled: widget.enabled,
    keyboardType: number
        ? const TextInputType.numberWithOptions(decimal: true, signed: true)
        : null,
    style: mono(color: c.text1),
    decoration: InputDecoration(
      hintText: hint,
      isDense: true,
      filled: true,
      fillColor: c.ground3,
      contentPadding: Insets.rowField,
      hintStyle: TextStyle(fontSize: FontSizes.md, color: c.text4),
      border: _border(c.line2),
      enabledBorder: _border(bad ? c.bad : c.line2),
      disabledBorder: _border(c.line1),
      focusedBorder: _border(c.ember),
    ),
    onChanged: onChanged,
  );

  static OutlineInputBorder _border(Color color) => OutlineInputBorder(
    borderRadius: Radii.segment,
    borderSide: BorderSide(color: color),
  );
}
