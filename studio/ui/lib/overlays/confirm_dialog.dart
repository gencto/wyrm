import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// Asks before something that cannot be undone; the confirm button is the
/// danger one when [danger].
///
/// [unasked] is for a question the person did not start with a press of
/// their own: something else (the code of an HTML page) chose the moment it
/// appears and what it says. The confirm button then takes no press for
/// [settle] and is shown disabled meanwhile, a key that is held down
/// presses nothing, and the message has a box of one height, so that the
/// buttons stand in one place whatever the text is. A press that was meant
/// for what lay under the dialog can then not be a yes.
///
/// [lines] are things found for the person to read (the addresses in an
/// HTML page), shown under the message one per line, and [after] is what
/// is said under them. The lines scroll in a box of one height; the
/// message and [after] are Studio's own words and stand outside it.
class ConfirmDialog extends StatefulWidget {
  const ConfirmDialog({
    required this.title,
    required this.message,
    required this.confirm,
    required this.cancel,
    this.danger = true,
    this.unasked = false,
    this.lines = const [],
    this.after,
    super.key,
  });

  final String title;
  final String message;
  final String confirm;
  final String cancel;
  final bool danger;

  /// The person did not start the question themselves.
  final bool unasked;

  /// What was found, one per line; text of another author, made visible
  /// by the caller.
  final List<String> lines;

  /// What is said under [lines].
  final String? after;

  /// How long the confirm button of an [unasked] question takes no press:
  /// longer than it takes to see that a dialog came up and to stop a press
  /// that was on its way.
  static const settle = Duration(milliseconds: 700);

  /// Shows it; true when confirmed.
  static Future<bool> ask(
    BuildContext context, {
    required String title,
    required String message,
    required String confirm,
    required String cancel,
    bool danger = true,
    bool unasked = false,
    List<String> lines = const [],
    String? after,
  }) async =>
      await showDialog<bool>(
        context: context,
        builder: (_) => ConfirmDialog(
          title: title,
          message: message,
          confirm: confirm,
          cancel: cancel,
          danger: danger,
          unasked: unasked,
          lines: lines,
          after: after,
        ),
      ) ??
      false;

  @override
  State<ConfirmDialog> createState() => _ConfirmDialogState();
}

class _ConfirmDialogState extends State<ConfirmDialog> {
  /// The confirm button takes a press.
  late bool _armed = !widget.unasked;
  Timer? _wait;

  @override
  void initState() {
    super.initState();
    if (!_armed) {
      _wait = Timer(ConfirmDialog.settle, () => setState(() => _armed = true));
    }
  }

  @override
  void dispose() {
    _wait?.cancel();
    super.dispose();
  }

  /// A key that presses a button and is held down since before: its
  /// repeats press nothing here. (A press of the pointer that began before
  /// the button took one is none by itself: a button that takes no press
  /// follows no pointer.)
  KeyEventResult _onKey(FocusNode _, KeyEvent event) =>
      widget.unasked &&
          event is KeyRepeatEvent &&
          (event.logicalKey == LogicalKeyboardKey.enter ||
              event.logicalKey == LogicalKeyboardKey.numpadEnter ||
              event.logicalKey == LogicalKeyboardKey.space)
      ? .handled
      : .ignored;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final onConfirm = _armed ? () => Navigator.of(context).pop(true) : null;
    final said = TextStyle(fontSize: FontSizes.lg, color: c.text2);
    final message = Text(widget.message, style: said);
    // What was found is another author's text: it scrolls in a box of one
    // height, and what Studio says stands outside it, all in view.
    final found = widget.lines.isEmpty
        ? null
        : DecoratedBox(
            decoration: BoxDecoration(
              color: c.ground2,
              borderRadius: Radii.panel,
            ),
            child: SizedBox(
              height: AppSizes.unaskedMessage,
              child: Scrollbar(
                thumbVisibility: true,
                child: SingleChildScrollView(
                  primary: true,
                  padding: Insets.sm,
                  child: Column(
                    crossAxisAlignment: .stretch,
                    children: [
                      for (final line in widget.lines)
                        Text(line, style: mono(color: c.text1)),
                    ],
                  ),
                ),
              ),
            ),
          );
    final long = found != null || widget.after != null;
    return Dialog(
      backgroundColor: c.ground1,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.panel,
        side: BorderSide(color: c.line2),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 440),
        child: Focus(
          canRequestFocus: false,
          skipTraversal: true,
          onKeyEvent: _onKey,
          child: Padding(
            padding: Insets.dialog,
            child: Column(
              mainAxisSize: .min,
              crossAxisAlignment: .stretch,
              spacing: 12,
              children: [
                Text(
                  widget.title,
                  style: Theme.of(context).textTheme.titleLarge,
                ),
                if (long) ...[
                  message,
                  ?found,
                  if (widget.after case final after?) Text(after, style: said),
                ] else if (widget.unasked)
                  // All of it can be read; none of it moves a button.
                  SizedBox(
                    height: AppSizes.unaskedMessage,
                    child: Scrollbar(
                      thumbVisibility: true,
                      child: SingleChildScrollView(
                        primary: true,
                        // Room for the bar beside the text.
                        padding: const EdgeInsets.only(right: AppSpacing.md),
                        child: message,
                      ),
                    ),
                  )
                else
                  message,
                Gaps.sm,
                Row(
                  mainAxisAlignment: .end,
                  spacing: 10,
                  children: [
                    Button.quiet(
                      label: widget.cancel,
                      onPressed: () => Navigator.of(context).pop(false),
                    ),
                    if (widget.danger)
                      Button.danger(label: widget.confirm, onPressed: onConfirm)
                    else
                      Button.primary(
                        label: widget.confirm,
                        onPressed: onConfirm,
                      ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
