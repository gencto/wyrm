import 'dart:async';
import 'dart:convert';

import 'package:equatable/equatable.dart';
import 'package:flutter/foundation.dart';
import 'package:genui/genui.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../charts/trend.dart';
import '../containers/refresh_frame.dart';
import '../indicators/sweep_bar.dart';
import '../models/view_callbacks.dart';
import '../overlays/confirm_dialog.dart';
import '../theme/extensions/colors.dart';
import '../theme/motion.dart';
import '../theme/typography.dart';
import 'catalog/bind.dart';
import 'catalog/part_data.dart' show ViewAsk, a2uiMessageOf;
import 'catalog/wyrm_catalog.dart';
import 'view_edit_scope.dart';
import 'view_style.dart';
import 'view_withheld.dart';

/// The actions of a WYRM view (docs/design/specs/genui-views.md §3.1), by
/// their event names.
enum ViewEventKind {
  set('wyrm.set'),
  invoke('wyrm.invoke'),
  open('wyrm.open');

  const ViewEventKind(this.wire);

  /// The event name.
  final String wire;

  /// The action [name] names; null for one Studio does not run.
  static ViewEventKind? fromWire(String name) =>
      values.where((k) => k.wire == name).firstOrNull;
}

/// One action of a surface, as Studio took it: its name (`wyrm.set`,
/// `wyrm.invoke`, `wyrm.open`) and its context with every path resolved.
final class ViewActionVm extends Equatable {
  const ViewActionVm({
    required this.name,
    required this.context,
    required this.part,
  });

  final String name;
  final Map<String, Object?> context;

  /// What [name] stands for; null for an action Studio does not run.
  ViewEventKind? get kind => ViewEventKind.fromWire(name);

  /// The id of the component that fired it.
  final String part;

  @override
  List<Object?> get props => [name, context, part];
}

/// One WYRM view: a genui surface drawn from stored A2UI messages with the
/// catalog `wyrm:views/0.1`, no model and no conversation behind it
/// (docs/design/specs/genui-views.md).
///
/// - [messages] are the document's lines (JSON text, `version: v0.9`).
///   While a new list starts with the one already applied, only the lines
///   added reach the surface (a refine turn); any other list starts the
///   surface again.
/// - [data] is the surface's data model as path → value. Each entry that
///   changed is one `DataModel.update`; a path that is gone is written
///   null. Only the parts bound to a written path rebuild.
/// - Every action is taken by this widget's [ActionDelegate] before genui
///   sees it: a write asks first, then [onAction] is called; nothing goes
///   to `SurfaceController.onSubmit`.
class ViewSurface extends StatefulWidget {
  const ViewSurface({
    required this.surfaceId,
    required this.messages,
    required this.data,
    required this.density,
    required this.format,
    required this.onAction,
    this.padding,
    this.confirm,
    this.busy = false,
    this.picked,
    this.onPick,
    this.onBox,
    this.network = true,
    this.withheld = const {},
    super.key,
  });

  final String surfaceId;
  final List<String> messages;
  final Map<String, Object?> data;
  final ViewDensity density;
  final TrendFormat format;
  final ValueChanged<ViewActionVm> onAction;

  /// Around the surface; the density's padding when null.
  final EdgeInsetsGeometry? padding;

  /// Asks before a write (tests answer without a dialog); the confirm
  /// dialog of the design system when null.
  final ViewConfirm<ViewActionVm>? confirm;

  /// An action of this view is running: a strip sweeps along the top edge,
  /// and the surface starts no other action until it ended, so a second
  /// tap does not send the same write again.
  final bool busy;

  /// With [onPick] the surface is in the builder: a press picks a part (a
  /// press on none, the root), the one named by [picked] is outlined, and
  /// no part acts.
  final String? picked;
  final ValueChanged<String>? onPick;

  /// In the builder: a part of a canvas or of a stack was dragged to
  /// this box.
  final ValueChanged<ViewBoxMove>? onBox;

  /// Parts may read the addresses the document names ([ViewScope.network]).
  final bool network;

  /// The parts, by id, whose values are not shown ([ViewWithheldScope]).
  final Set<String> withheld;

  @override
  State<ViewSurface> createState() => ViewSurfaceState();
}

@visibleForTesting
class ViewSurfaceState extends State<ViewSurface> implements ActionDelegate {
  late SurfaceController _controller;
  late Widget _surface;
  StreamSubscription<ChatMessage>? _submitted;
  var _applied = <String>[];
  var _written = <String, Object?>{};

  /// What genui reported to the model side: validation errors and, if an
  /// action ever got past the delegate, that action. Shown by the lab.
  final submitted = <String>[];

  /// How many `DataModel.update` calls were made (the lab's Data tab).
  var writes = 0;

  @visibleForTesting
  SurfaceController get controller => _controller;

  @override
  void initState() {
    super.initState();
    _start();
  }

  void _start() {
    _controller = SurfaceController(catalogs: [wyrmCatalog()]);
    _submitted = _controller.onSubmit.listen((m) {
      submitted.addAll([
        for (final p in m.parts)
          if (p is DataPart) utf8.decode(p.bytes, allowMalformed: true),
      ]);
    });
    _applied = [];
    _written = {};
    // One widget per controller: a rebuild of this state (every batch of
    // values) then leaves the surface alone, and only the parts bound to a
    // written path build again.
    _surface = Surface(
      surfaceContext: _controller.contextFor(widget.surfaceId),
      actionDelegate: this,
      defaultBuilder: (context) => Text(
        S.current.viewsEmpty,
        style: boardText(size: FontSizes.md, color: context.colors.text4),
      ),
    );
    _apply(widget.messages);
    _write(widget.data);
  }

  void _stop() {
    unawaited(_submitted?.cancel());
    _controller.dispose();
  }

  void _apply(List<String> lines) {
    for (final line in lines.skip(_applied.length)) {
      try {
        _controller.handleMessage(a2uiMessageOf(line));
      } on Object catch (e) {
        submitted.add('$e');
      }
    }
    _applied = List.of(lines);
  }

  void _write(Map<String, Object?> data) {
    if (!_controller.registry.hasSurface(widget.surfaceId)) {
      return;
    }
    final model = _controller.contextFor(widget.surfaceId).dataModel;
    void put(String path, Object? value) {
      try {
        model.update(DataPath(path), value);
        writes++;
      } on Object catch (e) {
        // A node with a value and with children that have values: the
        // model keeps a leaf at `/a/b` and cannot hold `/a/b/c` too.
        submitted.add('$path: $e');
      }
    }

    for (final MapEntry(key: path, :value) in data.entries) {
      if (!_written.containsKey(path) || _written[path] != value) {
        put(path, value);
      }
    }
    for (final path in _written.keys) {
      if (!data.containsKey(path)) {
        put(path, null);
        // An instance whose last entry went leaves an empty map, which a
        // template would still draw: take the empty parents out too.
        var parent = DataPath(path).dirname;
        while (parent.segments.isNotEmpty) {
          final Object? at;
          try {
            at = model.getValue<Object?>(parent);
          } on Object {
            break;
          }
          if (at is! Map || at.isNotEmpty) {
            break;
          }
          put(parent.toString(), null);
          parent = parent.dirname;
        }
      }
    }
    _written = Map.of(data);
  }

  @override
  void didUpdateWidget(ViewSurface oldWidget) {
    super.didUpdateWidget(oldWidget);
    final lines = widget.messages;
    final grows =
        widget.surfaceId == oldWidget.surfaceId &&
        lines.length >= _applied.length &&
        listEquals(lines.sublist(0, _applied.length), _applied);
    if (!grows) {
      _stop();
      _start();
      return;
    }
    _apply(lines);
    _write(widget.data);
  }

  @override
  void dispose() {
    _stop();
    super.dispose();
  }

  @override
  bool handleEvent(
    BuildContext context,
    UiEvent event,
    SurfaceContext genUiContext,
    Widget Function(SurfaceDefinition, Catalog, String, DataContext)
    buildWidget,
  ) {
    if (event.isUserAction && !widget.busy && widget.onPick == null) {
      final action = UserActionEvent.fromMap(event.toMap());
      unawaited(
        _run(
          ViewActionVm(
            name: action.name,
            context: action.context,
            part: action.sourceComponentId,
          ),
        ),
      );
    }
    // Nothing of a WYRM view goes to a model.
    return true;
  }

  Future<void> _run(ViewActionVm action) async {
    if (action.kind != .open) {
      final ask = widget.confirm ?? _ask;
      if (!await ask(context, action) || !mounted || widget.busy) {
        return;
      }
    }
    widget.onAction(
      ViewActionVm(
        name: action.name,
        part: action.part,
        context: {...action.context}
          ..remove(confirmEntry)
          ..remove(dangerEntry),
      ),
    );
  }

  static Future<bool> _ask(BuildContext context, ViewActionVm action) {
    final s = S.current;
    final c = ViewAsk.of(
      action.context,
      confirmEntry: confirmEntry,
      dangerEntry: dangerEntry,
    );
    final invoke = action.kind == .invoke;
    return ConfirmDialog.ask(
      context,
      title: invoke ? s.viewsConfirmRunTitle : s.viewsConfirmSetTitle,
      message:
          c.confirm ??
          (invoke
              ? s.viewsConfirmRun(c.action, c.key)
              : s.viewsConfirmSet(c.value, c.key)),
      confirm: invoke ? s.viewsRun : s.viewsWrite,
      cancel: s.viewsCancel,
      danger: c.danger,
    );
  }

  final _picker = ViewPicker((_) {});

  Widget _scroll(Widget child) => SingleChildScrollView(
    padding: widget.padding ?? EdgeInsets.all(widget.density.pad),
    child: child,
  );

  @override
  Widget build(BuildContext context) => widget.withheld.isEmpty
      ? _drawn(context)
      : ViewWithheldScope(parts: widget.withheld, child: _drawn(context));

  Widget _drawn(BuildContext context) => ViewScope(
    density: widget.density,
    format: widget.format,
    network: widget.network,
    child: Stack(
      children: [
        switch (widget.onPick) {
          null => _scroll(
            ViewWithheld(id: ViewPickable.root, child: _surface),
          ),
          final onPick => Listener(
            behavior: .opaque,
            onPointerDown: (e) => (_picker..onPick = onPick).pick(
              ViewPickable.root,
              e,
            ),
            child: _scroll(
              ViewEditScope(
                picker: _picker..onPick = onPick,
                picked: widget.picked,
                onBox: widget.onBox,
                child: _surface,
              ),
            ),
          ),
        },
        if (widget.busy)
          Positioned(
            top: 0,
            left: 0,
            right: 0,
            child: IgnorePointer(
              child: Semantics(
                label: S.current.viewsActionRunning,
                liveRegion: true,
                child: reduceMotion(context)
                    ? Container(
                        height: RefreshFrame.height,
                        color: context.colors.ember.withValues(alpha: .6),
                      )
                    : SweepBar.strip(
                        color: context.colors.ember,
                        height: RefreshFrame.height,
                      ),
              ),
            ),
          ),
      ],
    ),
  );
}
