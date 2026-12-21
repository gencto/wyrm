import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'suggest_field.dart';

/// One column of a [RowsEditor]: the key it writes in each row, its label,
/// and its choices (a dropdown) or none (a text).
final class RowsColumnVm extends Equatable {
  const RowsColumnVm(
    this.key,
    this.label, {
    this.choices = const [],
    this.suggest = false,
    this.required = false,
    this.about = '',
  });

  final String key;
  final String label;

  /// Every row must have it: its header carries the mark.
  final bool required;

  /// What the key is, shown over its header; empty: nothing.
  final String about;
  final List<String> choices;

  /// [choices] are the usual values (the columns of a live table), not the
  /// only ones: the cell is a text with them in a menu.
  final bool suggest;

  @override
  List<Object?> get props => [key, label, choices, suggest, required, about];
}

/// What [RowsEditor] draws: a list parameter of maps (`table_map_columns`
/// `mapping`: `{name, from}`; `aggregates`: `{column, method, as}`) as rows
/// of [columns].
final class RowsEditorVm extends Equatable {
  const RowsEditorVm({
    required this.id,
    required this.columns,
    required this.rows,
  });

  final String id;
  final List<RowsColumnVm> columns;

  /// Each row: a text per column key.
  final List<Map<String, String>> rows;

  @override
  List<Object?> get props => [id, columns, rows];
}

/// The list editor of the flow inspector (flow-editor.md §6): a header of
/// the column labels, then one line per row with a field per column and a
/// remove button, then `Add a row`. Every change hands the whole list to
/// [onChanged]; a row whose fields are all empty is still a row until it
/// is removed.
class RowsEditor extends StatefulWidget {
  const RowsEditor({
    required this.vm,
    required this.decoration,
    required this.onChanged,
    super.key,
  });

  final RowsEditorVm vm;
  final BoxDecoration decoration;
  final ValueChanged<List<Map<String, String>>> onChanged;

  @override
  State<RowsEditor> createState() => _RowsEditorState();
}

class _RowsEditorState extends State<RowsEditor> {
  late List<Map<String, String>> _rows = _copy(widget.vm.rows);

  /// One controller per cell, by row and column key.
  final _cells = <(int, String), TextEditingController>{};
  final _focus = FocusScopeNode();

  static List<Map<String, String>> _copy(List<Map<String, String>> r) => [
    for (final x in r) {...x},
  ];

  @override
  void didUpdateWidget(RowsEditor old) {
    super.didUpdateWidget(old);
    // It keeps what is typed while one of its fields has the focus, else
    // follows the value.
    if (!_focus.hasFocus && old.vm.rows != widget.vm.rows) {
      _rows = _copy(widget.vm.rows);
      for (final MapEntry(key: (r, k), value: ctl) in _cells.entries) {
        final v = r < _rows.length ? _rows[r][k] ?? '' : '';
        if (ctl.text != v) {
          ctl.text = v;
        }
      }
    }
  }

  @override
  void dispose() {
    for (final c in _cells.values) {
      c.dispose();
    }
    _focus.dispose();
    super.dispose();
  }

  void _set(int row, String key, String value) {
    setState(() => _rows[row][key] = value);
    widget.onChanged(_copy(_rows));
  }

  void _add() {
    setState(() => _rows.add({for (final c in widget.vm.columns) c.key: ''}));
    widget.onChanged(_copy(_rows));
  }

  void _remove(int row) {
    setState(() {
      _rows.removeAt(row);
      // The cells below move up: their controllers take the new texts.
      for (final MapEntry(key: (r, k), value: ctl) in _cells.entries) {
        final v = r < _rows.length ? _rows[r][k] ?? '' : '';
        if (ctl.text != v) {
          ctl.text = v;
        }
      }
    });
    widget.onChanged(_copy(_rows));
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final cols = widget.vm.columns;
    Widget cell(int row, RowsColumnVm col) {
      final v = _rows[row][col.key] ?? '';
      if (col.suggest && col.choices.isNotEmpty) {
        // The cell's field, named by its row and its key.
        final field = 'rows-${widget.vm.id}-$row-${col.key}';
        return SuggestField(
          key: ValueKey(field),
          vm: SuggestFieldVm(
            id: field,
            value: v,
            choices: col.choices,
            menuLabel: S.current.suggestPick,
          ),
          decoration: widget.decoration,
          onChanged: (x) => _set(row, col.key, x),
        );
      }
      if (col.choices.isNotEmpty) {
        return Container(
          height: AppSizes.flowControl,
          decoration: widget.decoration,
          padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
          child: DropdownButtonHideUnderline(
            child: DropdownButton<String>(
              key: ValueKey('rows-${widget.vm.id}-$row-${col.key}'),
              value: col.choices.contains(v) ? v : null,
              isExpanded: true,
              isDense: true,
              dropdownColor: c.ground3,
              icon: AppIconView(
                AppIcon.uiChevronDown,
                size: AppSizes.flowDropChevron,
                color: c.text4,
              ),
              style: mono(size: FontSizes.sm, color: c.text1),
              items: [
                for (final ch in col.choices)
                  DropdownMenuItem(
                    value: ch,
                    child: Text(ch, maxLines: 1, overflow: .ellipsis),
                  ),
              ],
              onChanged: (x) => _set(row, col.key, x ?? ''),
            ),
          ),
        );
      }
      final ctl = _cells.putIfAbsent(
        (row, col.key),
        () => TextEditingController(text: v),
      );
      return Container(
        height: AppSizes.flowControl,
        decoration: widget.decoration,
        padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
        alignment: .centerLeft,
        child: TextField(
          key: ValueKey('rows-${widget.vm.id}-$row-${col.key}'),
          controller: ctl,
          onChanged: (x) => _set(row, col.key, x),
          autocorrect: false,
          enableSuggestions: false,
          style: mono(size: FontSizes.sm, color: c.text1),
          decoration: const InputDecoration.collapsed(hintText: '').copyWith(
            enabledBorder: InputBorder.none,
            focusedBorder: InputBorder.none,
            filled: false,
          ),
        ),
      );
    }

    return FocusScope(
      node: _focus,
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.flowLines,
        children: [
          if (_rows.isEmpty)
            Text(
              S.current.rowsEmpty,
              style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
            )
          else
            Row(
              spacing: AppSpacing.flowRowParts,
              children: [
                for (final col in cols)
                  Expanded(
                    child: Tooltip(
                      key: ValueKey('rows-${widget.vm.id}-head-${col.key}'),
                      message: [
                        if (col.required) S.current.requiredField,
                        if (col.about.isNotEmpty) col.about,
                      ].join('\n'),
                      child: Text.rich(
                        TextSpan(
                          text: col.label,
                          children: [
                            if (col.required)
                              TextSpan(
                                text: S.current.rowsRequiredMark,
                                style: TextStyle(color: c.ember),
                              ),
                          ],
                        ),
                        maxLines: 1,
                        overflow: .ellipsis,
                        style: TextStyle(
                          fontSize: FontSizes.xs,
                          color: c.text4,
                        ),
                      ),
                    ),
                  ),
                Gaps.hLg,
              ],
            ),
          for (var r = 0; r < _rows.length; r++)
            Row(
              spacing: AppSpacing.flowRowParts,
              children: [
                for (final col in cols) Expanded(child: cell(r, col)),
                SizedBox(
                  width: AppSizes.flowRowsRemove,
                  height: AppSizes.flowControl,
                  child: Tooltip(
                    message: S.current.rowsRemove,
                    child: InkWell(
                      key: ValueKey('rows-${widget.vm.id}-remove-$r'),
                      borderRadius: const BorderRadius.all(
                        Radius.circular(AppRadii.chip),
                      ),
                      onTap: () => _remove(r),
                      child: Center(
                        child: AppIconView(
                          AppIcon.uiClose,
                          size: AppSizes.flowRowsRemoveIcon,
                          color: c.text4,
                        ),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          Align(
            alignment: .centerLeft,
            child: TextButton.icon(
              key: ValueKey('rows-${widget.vm.id}-add'),
              onPressed: _add,
              icon: Text('+', style: mono(color: c.ember)),
              label: Text(
                S.current.rowsAdd,
                style: TextStyle(fontSize: FontSizes.sm, color: c.ember),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
