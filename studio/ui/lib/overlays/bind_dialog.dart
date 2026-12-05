import 'dart:async';

import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../inputs/switch_row.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// One node the *Bind* dialog lists.
final class BindNodeVm extends Equatable {
  const BindNodeVm({
    required this.key,
    required this.name,
    this.type,
    this.writable = false,
    this.opens = false,
  });

  /// Its full key.
  final String key;
  final String name;

  /// The type of its value as the broker names it; null: a node.
  final String? type;
  final bool writable;

  /// It has nodes below it.
  final bool opens;

  @override
  List<Object?> get props => [key, name, type, writable, opens];
}

/// Reads the nodes below a key.
typedef BindLoad = Future<List<BindNodeVm>> Function(String key);

/// A key written relative to the page's variable (`{device}/temp`); null
/// when no variable reaches it.
typedef BindRelative = String? Function(String key);

/// What the *Bind* dialog answered: the key to bind to as the document
/// writes it, or nothing ([remove]) to take the binding away.
final class BindAnswer {
  const BindAnswer.key(String this.key) : remove = false;
  const BindAnswer.remove() : key = null, remove = true;

  final String? key;
  final bool remove;
}

/// *Bind* (board *Editor · bind a property to a node*,
/// docs/design/specs/views-builder.md, phase 6): the tree of the site from
/// [root], read as the viewer may read it; a value picked there is what
/// the property reads.
class BindDialog extends StatefulWidget {
  const BindDialog({
    required this.title,
    required this.root,
    required this.load,
    this.relative,
    this.bound,
    super.key,
  });

  final String title;

  /// The key the tree starts under.
  final String root;
  final BindLoad load;
  final BindRelative? relative;

  /// The key bound now, as the document writes it; null: not bound.
  final String? bound;

  static Future<BindAnswer?> ask(
    BuildContext context, {
    required String title,
    required String root,
    required BindLoad load,
    BindRelative? relative,
    String? bound,
  }) => showDialog<BindAnswer>(
    context: context,
    builder: (_) => BindDialog(
      title: title,
      root: root,
      load: load,
      relative: relative,
      bound: bound,
    ),
  );

  @override
  State<BindDialog> createState() => _BindDialogState();
}

class _BindDialogState extends State<BindDialog> {
  /// Key → what is below it: null while it is read, empty when it failed
  /// or has nothing.
  final _below = <String, List<BindNodeVm>?>{};
  final _failed = <String>{};
  final _open = <String>{};
  BindNodeVm? _picked;
  var _relative = true;

  @override
  void initState() {
    super.initState();
    unawaited(_read(widget.root));
  }

  Future<void> _read(String key) async {
    _open.add(key);
    if (_below.containsKey(key)) {
      setState(() {});
      return;
    }
    setState(() => _below[key] = null);
    try {
      final nodes = await widget.load(key);
      if (mounted) {
        setState(() => _below[key] = nodes);
      }
    } on Object {
      if (mounted) {
        setState(() {
          _below[key] = const [];
          _failed.add(key);
        });
      }
    }
  }

  void _tap(BindNodeVm n) {
    if (n.type != null) {
      setState(() => _picked = n);
    } else if (_open.contains(n.key)) {
      setState(() => _open.remove(n.key));
    } else {
      unawaited(_read(n.key));
    }
  }

  /// The key as the document will write it.
  String? get _key {
    final key = _picked?.key;
    if (key == null) {
      return null;
    }
    return (_relative ? widget.relative?.call(key) : null) ?? key;
  }

  List<Widget> _rows(BuildContext context, String key, int depth) {
    final c = context.colors;
    final s = S.current;
    final nodes = _below[key];
    Widget line(String text) => Padding(
      padding: Insets.viewEditorLayer.add(
        Insets.viewEditorNested * depth.toDouble(),
      ),
      child: Text(
        text,
        style: TextStyle(fontSize: FontSizes.md, color: c.text3),
      ),
    );
    if (nodes == null) {
      return [line(s.bindReading)];
    }
    if (nodes.isEmpty) {
      return [line(_failed.contains(key) ? s.bindFailed : s.bindNothing)];
    }
    return [
      for (final n in nodes) ...[
        Material(
          color: n.key == _picked?.key ? c.emberTint : Colors.transparent,
          borderRadius: Radii.segment,
          clipBehavior: .antiAlias,
          child: InkWell(
            onTap: () => _tap(n),
            child: Padding(
              padding: Insets.viewEditorLayer.add(
                Insets.viewEditorNested * depth.toDouble(),
              ),
              child: Row(
                spacing: AppSpacing.sm,
                children: [
                  Text(
                    n.type != null
                        ? '·'
                        : _open.contains(n.key)
                        ? '▾'
                        : '▸',
                    style: TextStyle(fontSize: FontSizes.md, color: c.text3),
                  ),
                  Expanded(
                    child: Text(
                      n.name,
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: TextStyle(
                        fontSize: FontSizes.md,
                        color: n.key == _picked?.key ? c.emberSoft : c.text1,
                      ),
                    ),
                  ),
                  if (n.type case final type?)
                    Text(
                      n.writable ? '$type · ${s.bindWritable}' : type,
                      style: mono(size: FontSizes.sm, color: c.text3),
                    ),
                ],
              ),
            ),
          ),
        ),
        if (n.type == null && _open.contains(n.key))
          ..._rows(context, n.key, depth + 1),
      ],
    ];
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final key = _key;
    final relative = switch (_picked) {
      final p? => widget.relative?.call(p.key),
      null => null,
    };
    return Dialog(
      backgroundColor: c.ground1,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.panel,
        side: BorderSide(color: c.line2),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(
          maxWidth: AppSizes.dialog,
          maxHeight: AppSizes.dialogMaxHeight,
        ),
        child: Padding(
          padding: Insets.dialog,
          child: Column(
            mainAxisSize: .min,
            crossAxisAlignment: .stretch,
            spacing: AppSpacing.md,
            children: [
              Text(
                widget.title,
                style: Theme.of(context).textTheme.titleLarge,
              ),
              Text(
                s.bindNote,
                style: TextStyle(fontSize: FontSizes.md, color: c.text3),
              ),
              SizedBox(
                height: AppSizes.bindTree,
                child: Material(
                  color: c.ground0,
                  shape: RoundedRectangleBorder(
                    borderRadius: Radii.control,
                    side: BorderSide(color: c.line1),
                  ),
                  clipBehavior: .antiAlias,
                  child: ListView(
                    padding: Insets.viewEditorTile,
                    children: _rows(context, widget.root, 0),
                  ),
                ),
              ),
              if (key != null)
                Text(
                  '${s.bindKey}: $key',
                  key: const ValueKey('bind-key'),
                  style: mono(color: c.emberSoft),
                ),
              if (relative != null)
                SwitchRow(
                  title: s.bindRelative,
                  vm: FieldVm(
                    value: _relative,
                    onChanged: (on) => setState(() => _relative = on),
                  ),
                ),
              Row(
                spacing: AppSpacing.sm,
                children: [
                  if (widget.bound != null)
                    Button.quiet(
                      label: s.bindRemove,
                      onPressed: () => Navigator.of(
                        context,
                      ).pop(const BindAnswer.remove()),
                    ),
                  const Spacer(),
                  Button.quiet(
                    label: s.cancel,
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                  Button.primary(
                    label: s.bindDo,
                    onPressed: key == null
                        ? null
                        : () => Navigator.of(context).pop(BindAnswer.key(key)),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
