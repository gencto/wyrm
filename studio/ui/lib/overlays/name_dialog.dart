import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// Asks for one name (a new page of a view): a title, a note, a field and
/// the two buttons. Nothing is confirmed with an empty name, or with one
/// that [accepts] refuses.
class NameDialog extends StatefulWidget {
  const NameDialog({
    required this.title,
    required this.message,
    required this.label,
    required this.confirm,
    required this.cancel,
    this.initial = '',
    this.accepts,
    super.key,
  });

  final String title;
  final String message;
  final String label;
  final String confirm;
  final String cancel;

  /// What the field holds at first.
  final String initial;

  /// Whether a name, trimmed, may be confirmed; null: any that is not
  /// empty.
  final TextAccepted? accepts;

  /// Shows it; the name as typed, trimmed, or null when cancelled.
  static Future<String?> ask(
    BuildContext context, {
    required String title,
    required String message,
    required String label,
    required String confirm,
    required String cancel,
    String initial = '',
    TextAccepted? accepts,
  }) => showDialog<String>(
    context: context,
    builder: (_) => NameDialog(
      title: title,
      message: message,
      label: label,
      confirm: confirm,
      cancel: cancel,
      initial: initial,
      accepts: accepts,
    ),
  );

  @override
  State<NameDialog> createState() => _NameDialogState();
}

class _NameDialogState extends State<NameDialog> {
  late final _text = TextEditingController(text: widget.initial);

  @override
  void initState() {
    super.initState();
    _text.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  bool get _named {
    final name = _text.text.trim();
    return name.isNotEmpty && (widget.accepts?.call(name) ?? true);
  }

  void _done() {
    if (_named) {
      Navigator.of(context).pop(_text.text.trim());
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Dialog(
      backgroundColor: c.ground1,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.panel,
        side: BorderSide(color: c.line2),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 440),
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
              Text(
                widget.message,
                style: TextStyle(fontSize: FontSizes.lg, color: c.text2),
              ),
              TextField(
                key: const ValueKey('name-dialog-field'),
                controller: _text,
                autofocus: true,
                onSubmitted: (_) => _done(),
                style: TextStyle(fontSize: FontSizes.lg, color: c.text1),
                decoration: InputDecoration(
                  labelText: widget.label,
                  contentPadding: Insets.formField,
                ),
              ),
              Gaps.sm,
              Row(
                mainAxisAlignment: .end,
                spacing: 10,
                children: [
                  Button.quiet(
                    label: widget.cancel,
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                  Button.primary(
                    label: widget.confirm,
                    onPressed: _named ? _done : null,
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
