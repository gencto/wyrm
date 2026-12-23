import 'dart:async';

import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../dialogs/error_dialog.dart' show ToneColors, errorTone;
import '../dialogs/error_said.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/shades.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'system_toast.dart';

/// One toast: a quiet failure, or something that went well (`good`).
///
/// [id] is what the composer gets back in its callbacks; the handlers are
/// the stack's, one for all toasts.
final class ToastVm extends Equatable {
  const ToastVm({
    required this.id,
    required this._title,
    this.tone = Tone.warn,
    this._line = '',
    this.details = false,
    this.retry = false,
    this.undo = false,
    this.seconds = 8,
    this._stays,
  }) : words = null,
       failure = null;

  /// A failure nobody was waiting for ([failure]), worded here when it is
  /// drawn: 8 s; one of a stream that is down stays until the stream is
  /// back.
  ToastVm.failure(ErrorSaid this.failure)
    : id = failure.id,
      tone = failure.kind.tone,
      details = true,
      retry = failure.offersRetry,
      undo = false,
      seconds = 8,
      _title = '',
      _line = '',
      _stays = null,
      words = null;

  /// A toast of System, worded here from [words], in `good`, gone after
  /// 3 s.
  const ToastVm.system({
    required this.id,
    required SysToastVm this.words,
  }) : _title = '',
       _line = '',
       tone = Tone.good,
       details = false,
       retry = false,
       undo = false,
       seconds = 3,
       _stays = null,
       failure = null;

  /// Something was copied (`Key copied`, `3 keys copied`): a toast in
  /// `good` for 3 s.
  factory ToastVm.copied(int id, Copied what, {int count = 1}) => ToastVm(
    id: id,
    tone: Tone.good,
    seconds: 3,
    title: switch (what) {
      Copied.key => S.current.keyCopied,
      Copied.keys => S.current.keysCopied(count),
      Copied.value => S.current.valueCopied,
      Copied.details || Copied.report => S.current.errCopied,
      Copied.draft => S.current.draftCopied,
    },
    line: switch (what) {
      Copied.details => S.current.errDetailsCopied,
      Copied.report => S.current.errReportCopied,
      Copied.key || Copied.keys || Copied.value || Copied.draft => '',
    },
  );

  /// The session's rights changed (ADR 0062): a toast in `good` for 5 s.
  factory ToastVm.rightsChanged(int id) => ToastVm(
    id: id,
    tone: Tone.good,
    seconds: 5,
    title: S.current.rightsChanged,
    line: S.current.rightsChangedLine,
  );

  /// [client] of Studio's MCP server changed a setting (ADR 0079): a toast
  /// in `good` for 8 s, with *Undo*.
  factory ToastVm.settingChanged(
    int id, {
    required String client,
    required SettingSaid setting,
  }) => ToastVm(
    id: id,
    tone: Tone.good,
    undo: true,
    title: S.current.mcpSettingChanged(client, setting.text),
  );

  /// A flow the assistant proposed was not opened: flow [flow] changed
  /// since. A toast in `warn`.
  factory ToastVm.proposalOutdated(int id, {required String flow}) => ToastVm(
    id: id,
    title: S.current.proposalOutdated(flow),
    line: S.current.proposalOutdatedLine,
  );

  /// A task's plan was saved as the file [path], without the arguments in
  /// [leftOut] (secret ones are never written): a toast in `good` for 3 s.
  factory ToastVm.planSaved(
    int id, {
    required String path,
    List<LeftOutVm> leftOut = const [],
  }) => ToastVm(
    id: id,
    tone: Tone.good,
    seconds: 3,
    title: S.current.planSaved(path),
    line: leftOut.isEmpty
        ? ''
        : S.current.planSavedSecrets(
            [
              for (final l in leftOut)
                S.current.planSavedStep(l.step, l.names.join(', ')),
            ].join('; '),
          ),
  );

  /// The answer of a node's action was saved as the file [path]: a toast
  /// in `good` for 3 s.
  factory ToastVm.answerSaved(int id, {required String path}) => ToastVm(
    id: id,
    tone: Tone.good,
    seconds: 3,
    title: S.current.answerSaved(path),
  );

  /// It could not be written, and why ([fault]): a toast in `bad` for 8 s.
  factory ToastVm.answerNotSaved(int id, SysWriteFault? fault) => ToastVm(
    id: id,
    tone: Tone.bad,
    title: S.current.answerNotSaved,
    line: fault?.text ?? '',
  );

  final int id;
  final String _title;
  final String _line;

  /// What a toast of System says, typed (worded by [title] and [line]).
  final SysToastVm? words;

  /// A failure, typed (worded by [title], [line] and [stays]).
  final ErrorSaid? failure;

  String get title => words?.title ?? failure?.title ?? _title;

  /// The tone of the mark: `warn`, `bad`, `neutral`, or `good` for a
  /// success.
  final Tone tone;

  /// One line under the title: `timeout: the device did not answer.`
  String get line => words?.line ?? failure?.toastLine ?? _line;

  /// It has a *Details* link (a failure does, a success does not).
  final bool details;

  /// It has a *Try again* link.
  final bool retry;

  /// It has an *Undo* link.
  final bool undo;

  /// How long it stays; ignored when [stays] is set.
  final int seconds;

  /// A toast that does not hide by itself says why (`stays until edge is
  /// back`): a stream that is down. Its border is the tone's line.
  String? get stays => switch (failure?.stream) {
    final site? => S.current.toastStays(site),
    null => _stays,
  };
  final String? _stays;

  @override
  List<Object?> get props => [
    id,
    _title,
    tone,
    _line,
    words,
    details,
    retry,
    undo,
    seconds,
    _stays,
    failure,
  ];
}

/// What a copy toast says was copied: a key, keys, a value, an error's
/// details or report, the assistant's draft.
enum Copied { key, keys, value, details, report, draft }

/// A setting of Studio that a client of its MCP server may change.
enum SettingSaid {
  theme,
  language,
  density,
  panel,
  preview;

  String get text => switch (this) {
    theme => S.current.mcpSettingTheme,
    language => S.current.mcpSettingLanguage,
    density => S.current.mcpSettingDensity,
    panel => S.current.mcpSettingPanel,
    preview => S.current.mcpSettingPreview,
  };
}

/// The arguments of plan step [step] a saved plan left out, by name.
final class LeftOutVm extends Equatable {
  const LeftOutVm({required this.step, required this.names});

  final int step;
  final List<String> names;

  @override
  List<Object?> get props => [step, names];
}

/// The toasts of quiet failures and of successes (boards `ErrorQuiet`,
/// docs/design/specs/errors.md §4): 380 wide, the newest at the bottom, at
/// most [max] at once (older ones wait in Problems, behind the counter).
/// The composer places it (bottom right, 20 from the edges).
///
/// A toast counts its own seconds and reports [onExpire] when they are up;
/// one that [ToastVm.stays] does not count.
class ToastStack extends StatelessWidget {
  const ToastStack({
    required this.toasts,
    required this.onDismiss,
    this.onExpire,
    this.onDetails,
    this.onRetry,
    this.onUndo,
    super.key,
  });

  /// Oldest first.
  final List<ToastVm> toasts;
  final ValueChanged<int> onDismiss;

  /// The toast's time is up; [onDismiss] when null.
  final ValueChanged<int>? onExpire;
  final ValueChanged<int>? onDetails;
  final ValueChanged<int>? onRetry;
  final ValueChanged<int>? onUndo;

  /// How many are drawn at once.
  static const max = 3;

  /// The width of a toast.
  static const width = 380.0;

  @override
  Widget build(BuildContext context) {
    final shown = toasts.length > max
        ? toasts.sublist(toasts.length - max)
        : toasts;
    if (shown.isEmpty) {
      return const SizedBox.shrink();
    }
    return Semantics(
      container: true,
      liveRegion: true,
      label: S.current.toastNotifications,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: width),
        child: Column(
          mainAxisSize: .min,
          crossAxisAlignment: .stretch,
          spacing: 10,
          children: [
            for (final t in shown)
              _Toast(
                key: ValueKey(t.id),
                vm: t,
                onDismiss: () => onDismiss(t.id),
                onExpire: () => (onExpire ?? onDismiss)(t.id),
                onDetails: onDetails == null ? null : () => onDetails!(t.id),
                onRetry: onRetry == null ? null : () => onRetry!(t.id),
                onUndo: onUndo == null ? null : () => onUndo!(t.id),
              ),
          ],
        ),
      ),
    );
  }
}

/// One toast of the stack, with its own clock.
class _Toast extends StatefulWidget {
  const _Toast({
    required this.vm,
    required this.onDismiss,
    required this.onExpire,
    required this.onDetails,
    required this.onRetry,
    required this.onUndo,
    super.key,
  });

  final ToastVm vm;
  final VoidCallback onDismiss;
  final VoidCallback onExpire;
  final VoidCallback? onDetails;
  final VoidCallback? onRetry;
  final VoidCallback? onUndo;

  @override
  State<_Toast> createState() => _ToastState();
}

class _ToastState extends State<_Toast> {
  late int _left = widget.vm.seconds;
  Timer? _tick;

  @override
  void initState() {
    super.initState();
    _arm();
  }

  @override
  void didUpdateWidget(_Toast old) {
    super.didUpdateWidget(old);
    // The stream came back or went down: the clock follows.
    if ((old.vm.stays == null) != (widget.vm.stays == null)) {
      _left = widget.vm.seconds;
      _arm();
    }
  }

  void _arm() {
    _tick?.cancel();
    _tick = null;
    if (widget.vm.stays != null) {
      return;
    }
    _tick = Timer.periodic(const Duration(seconds: 1), (_) {
      if (_left <= 1) {
        _tick?.cancel();
        widget.onExpire();
        return;
      }
      setState(() => _left--);
    });
  }

  @override
  void dispose() {
    _tick?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vm = widget.vm;
    final c = context.colors;
    final ToneColors(mark: fg, ground: bg) = errorTone(c, vm.tone);
    final line = switch (vm.tone) {
      .warn => c.warnLine,
      .bad => c.badLine,
      .good => c.goodLine,
      .ember => c.emberLine,
      .neutral => c.line3,
    };
    Widget link(String label, VoidCallback onTap, Key key) => InkWell(
      key: key,
      onTap: onTap,
      child: Text(
        label,
        style: boardText(size: FontSizes.sm, color: c.emberSoft).copyWith(
          decoration: .underline,
          decorationColor: c.emberSoft,
        ),
      ),
    );
    return Semantics(
      container: true,
      child: Material(
        type: .transparency,
        child: Container(
          padding: Insets.cardBody,
          decoration: BoxDecoration(
            color: c.ground3,
            border: .all(color: vm.stays == null ? c.line2 : line),
            borderRadius: Radii.card,
            boxShadow: const [
              BoxShadow(
                color: Shades.popupShadow,
                offset: Offset(0, 12),
                blurRadius: 32,
              ),
            ],
          ),
          child: Row(
            crossAxisAlignment: .start,
            children: [
              Container(
                width: 28,
                height: 28,
                decoration: BoxDecoration(
                  color: bg,
                  borderRadius: Radii.button,
                ),
                alignment: .center,
                child: AppIconView(
                  vm.tone == .good ? AppIcon.errOk : AppIcon.errMark,
                  size: IconSizes.sm,
                  color: fg,
                ),
              ),
              Gaps.hToastParts,
              Expanded(
                child: Column(
                  crossAxisAlignment: .start,
                  spacing: 4,
                  children: [
                    Text(
                      vm.title,
                      style: boardText(
                        size: FontSizes.md,
                        weight: .w600,
                        color: c.text1,
                      ),
                    ),
                    if (vm.line.isNotEmpty)
                      Text(
                        vm.line,
                        maxLines: 3,
                        overflow: .ellipsis,
                        style: boardText(
                          size: FontSizes.sm,
                          height: LineHeights.row,
                          color: c.text3,
                        ),
                      ),
                    Padding(
                      padding: Insets.messageLinks,
                      child: Row(
                        spacing: 14,
                        children: [
                          if (widget.onDetails case final f? when vm.details)
                            link(
                              S.current.errDetails,
                              f,
                              ValueKey('toast-details-${vm.id}'),
                            ),
                          if (widget.onRetry case final f? when vm.retry)
                            link(
                              S.current.errTryAgain,
                              f,
                              ValueKey('toast-retry-${vm.id}'),
                            ),
                          if (widget.onUndo case final f? when vm.undo)
                            link(
                              S.current.mcpUndo,
                              f,
                              ValueKey('toast-undo-${vm.id}'),
                            ),
                          Expanded(
                            child: Text(
                              vm.stays ?? S.current.toastHidesIn(_left),
                              textAlign: .end,
                              maxLines: 1,
                              overflow: .ellipsis,
                              style: boardText(
                                size: FontSizes.sm,
                                color: c.muted,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              Gaps.hToastParts,
              Transform.translate(
                offset: const Offset(4, -4),
                child: Semantics(
                  button: true,
                  label: S.current.toastDismiss,
                  child: InkWell(
                    key: ValueKey('toast-dismiss-${vm.id}'),
                    onTap: widget.onDismiss,
                    borderRadius: Radii.segment,
                    child: SizedBox.square(
                      dimension: AppSizes.toastClose,
                      child: Center(
                        child: AppIconView(
                          AppIcon.errClose,
                          size: IconSizes.xs,
                          color: c.text4,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
