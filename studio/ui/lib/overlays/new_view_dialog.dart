import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../buttons/pill_tabs.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// What a new view starts from.
enum ViewTemplateChoice {
  empty,
  demoPlant;

  String get label => switch (this) {
    empty => S.current.viewsTemplateEmpty,
    demoPlant => S.current.viewsTemplateDemo,
  };
}

/// What *New view* asked for.
final class NewViewVm extends Equatable {
  const NewViewVm({
    required this.name,
    this.tags = const [],
    this.description = '',
    this.template = ViewTemplateChoice.empty,
  });

  final String name;
  final List<String> tags;
  final String description;
  final ViewTemplateChoice template;

  @override
  List<Object?> get props => [name, tags, description, template];
}

/// The id a project named so would get; null when the name gives none.
typedef ViewIdOf = String? Function(String name);

/// *New view* (docs/design/specs/views-builder.md): the name (its id is
/// shown as it would be), tags, a description and what to start from.
class NewViewDialog extends StatefulWidget {
  const NewViewDialog({required this.idOf, super.key});

  final ViewIdOf idOf;

  /// Shows it; what was asked for, or null when cancelled.
  static Future<NewViewVm?> ask(
    BuildContext context, {
    required ViewIdOf idOf,
  }) => showDialog<NewViewVm>(
    context: context,
    builder: (_) => NewViewDialog(idOf: idOf),
  );

  @override
  State<NewViewDialog> createState() => _NewViewDialogState();
}

class _NewViewDialogState extends State<NewViewDialog> {
  final _name = TextEditingController();
  final _tags = TextEditingController();
  final _description = TextEditingController();
  ViewTemplateChoice _template = .empty;

  @override
  void initState() {
    super.initState();
    _name.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _name.dispose();
    _tags.dispose();
    _description.dispose();
    super.dispose();
  }

  String? get _id => widget.idOf(_name.text);

  void _done() {
    if (_id == null) {
      return;
    }
    Navigator.of(context).pop(
      NewViewVm(
        name: _name.text.trim(),
        tags: [
          for (final t in _tags.text.split(','))
            if (t.trim().isNotEmpty) t.trim(),
        ],
        description: _description.text.trim(),
        template: _template,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final id = _id;
    InputDecoration field(String label, [String? hint]) =>
        InputDecoration(labelText: label, hintText: hint, isDense: true);
    final text = TextStyle(fontSize: FontSizes.lg, color: c.text1);
    return Dialog(
      backgroundColor: c.ground1,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.panel,
        side: BorderSide(color: c.line2),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: AppSizes.formDialog),
        child: Padding(
          padding: Insets.dialog,
          child: Column(
            mainAxisSize: .min,
            crossAxisAlignment: .stretch,
            spacing: 12,
            children: [
              Text(
                s.viewsNewTitle,
                style: Theme.of(context).textTheme.titleLarge,
              ),
              TextField(
                key: const ValueKey('new-view-name'),
                controller: _name,
                autofocus: true,
                onSubmitted: (_) => _done(),
                style: text,
                decoration: field(s.viewsNewName, s.viewsNewNameHint),
              ),
              Text(
                id == null ? s.viewsNewIdNone : s.viewsNewId(id),
                style: TextStyle(fontSize: FontSizes.md, color: c.text3),
              ),
              TextField(
                key: const ValueKey('new-view-tags'),
                controller: _tags,
                style: text,
                decoration: field(s.viewsNewTags, s.viewsNewTagsHint),
              ),
              TextField(
                key: const ValueKey('new-view-description'),
                controller: _description,
                minLines: 1,
                maxLines: 3,
                style: text,
                decoration: field(s.viewsNewDescription),
              ),
              PillTabs(
                label: s.viewsNewStart,
                tabs: [
                  for (final t in ViewTemplateChoice.values)
                    PillTabVm(id: t.name, label: t.label),
                ],
                selected: _template.name,
                onSelect: (t) => setState(
                  () => _template = ViewTemplateChoice.values.byName(t),
                ),
              ),
              Gaps.sm,
              Row(
                mainAxisAlignment: .end,
                spacing: 10,
                children: [
                  Button.quiet(
                    label: s.cancel,
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                  Button.primary(
                    label: s.viewsCreate,
                    onPressed: id == null ? null : _done,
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
