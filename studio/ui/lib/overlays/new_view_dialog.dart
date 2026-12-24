import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/button.dart';
import '../buttons/pill_tabs.dart';
import '../indicators/tag_chip.dart';
import '../inputs/switch_row.dart';
import '../models/value_changed.dart';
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
    this.groups = const [],
    this.legacyRoles = const [],
    this.writes = false,
    this.artifactsInBrowser,
  });

  final String name;
  final List<String> tags;
  final String description;
  final ViewTemplateChoice template;

  /// The company groups whose people may open it; empty: everyone who
  /// logs in. Admins always may.
  final List<String> groups;

  /// The roles a view kept before groups named: until it is saved, only
  /// admins open it, and the dialog says so.
  final List<String> legacyRoles;

  /// The view may set values and run actions; off: it only shows.
  final bool writes;

  /// Its HTML pages are drawn in a browser too; off: only in Studio.
  final bool? artifactsInBrowser;

  @override
  List<Object?> get props => [
    name,
    tags,
    description,
    template,
    groups,
    legacyRoles,
    writes,
    artifactsInBrowser,
  ];
}

/// The id a project named so would get; null when the name gives none.
typedef ViewIdOf = String? Function(String name);

/// *New view* and *Details…* (docs/design/specs/views-builder.md): the
/// name (a new view's id is shown as it would be), tags, a description,
/// who may open it and whether it may set values; a new view also picks
/// what to start from.
class NewViewDialog extends StatefulWidget {
  const NewViewDialog({
    required this.idOf,
    this.editing,
    this.knownGroups = const [],
    super.key,
  });

  final ViewIdOf idOf;

  /// The groups *Who may open* offers under its field (a tap adds one):
  /// the account's own company groups and those other views name.
  final List<String> knownGroups;

  /// The view whose details are edited; null: a new view.
  final NewViewVm? editing;

  /// Shows it; what was asked for, or null when cancelled. With [editing]
  /// it is that view's details, and nothing is started from.
  static Future<NewViewVm?> ask(
    BuildContext context, {
    required ViewIdOf idOf,
    NewViewVm? editing,
    List<String> knownGroups = const [],
  }) => showDialog<NewViewVm>(
    context: context,
    builder: (_) =>
        NewViewDialog(idOf: idOf, editing: editing, knownGroups: knownGroups),
  );

  @override
  State<NewViewDialog> createState() => _NewViewDialogState();
}

class _NewViewDialogState extends State<NewViewDialog> {
  late final _name = TextEditingController(text: widget.editing?.name);
  late final _tags = TextEditingController(
    text: widget.editing?.tags.join(', '),
  );
  late final _description = TextEditingController(
    text: widget.editing?.description,
  );
  late final _groups = TextEditingController(
    text: widget.editing?.groups.join(', '),
  );
  late bool _writes = widget.editing?.writes ?? false;
  // null for a new view, which shows no switch: the app decides
  late bool? _artifacts = widget.editing?.artifactsInBrowser;
  ViewTemplateChoice _template = .empty;

  bool get _new => widget.editing == null;

  @override
  void initState() {
    super.initState();
    _name.addListener(() => setState(() {}));
    _groups.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _name.dispose();
    _tags.dispose();
    _description.dispose();
    _groups.dispose();
    super.dispose();
  }

  /// A new view needs a name that gives an id; an edited one any name.
  String? get _id => _new
      ? widget.idOf(_name.text)
      : _name.text.trim().isEmpty
      ? null
      : '';

  static List<String> _list(String text) => [
    for (final t in text.split(','))
      if (t.trim().isNotEmpty) t.trim(),
  ];

  /// Adds [group] to the end of the groups field, once.
  void _addGroup(String group) {
    final now = _list(_groups.text);
    if (now.contains(group)) {
      return;
    }
    _groups.text = [...now, group].join(', ');
  }

  void _done() {
    if (_id == null) {
      return;
    }
    Navigator.of(context).pop(
      NewViewVm(
        name: _name.text.trim(),
        tags: _list(_tags.text),
        description: _description.text.trim(),
        template: _template,
        groups: _list(_groups.text),
        writes: _writes,
        artifactsInBrowser: _artifacts,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final id = _id;
    // Room above and below the text: the caret does not fill the field.
    InputDecoration field(String label, [String? hint]) => InputDecoration(
      labelText: label,
      hintText: hint,
      alignLabelWithHint: true,
      contentPadding: Insets.formField,
    );
    final text = TextStyle(fontSize: FontSizes.lg, color: c.text1);
    return Dialog(
      backgroundColor: c.ground1,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.panel,
        side: BorderSide(color: c.line2),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: AppSizes.formDialog),
        // A short window scrolls the form; the buttons stay at its end.
        child: SingleChildScrollView(
          padding: Insets.dialog,
          child: Column(
            mainAxisSize: .min,
            crossAxisAlignment: .stretch,
            spacing: 12,
            children: [
              Text(
                _new ? s.viewsNewTitle : s.viewsDetailsTitle,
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
              if (_new)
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
                // a memo: several lines, Enter makes a new one
                minLines: 3,
                maxLines: 6,
                keyboardType: TextInputType.multiline,
                style: text,
                decoration: field(s.viewsNewDescription),
              ),
              if (widget.editing?.legacyRoles case final roles?
                  when roles.isNotEmpty)
                Notice(
                  key: const ValueKey('new-view-legacy-roles'),
                  vm: NoticeVm(
                    tone: .warn,
                    message: s.viewsOpensLegacy(roles.join(', ')),
                  ),
                ),
              TextField(
                key: const ValueKey('new-view-groups'),
                controller: _groups,
                style: text,
                decoration: field(s.viewsOpens, s.viewsOpensHint),
              ),
              if (widget.knownGroups.isNotEmpty)
                _KnownGroups(
                  groups: widget.knownGroups,
                  named: _list(_groups.text).toSet(),
                  onAdd: _addGroup,
                ),
              Text(
                s.viewsOpensNote,
                style: TextStyle(fontSize: FontSizes.md, color: c.text3),
              ),
              SwitchRow(
                title: s.viewsMayWrite,
                description: s.viewsMayWriteNote,
                vm: FieldVm(
                  value: _writes,
                  onChanged: (on) => setState(() => _writes = on),
                ),
              ),
              if (!_new)
                SwitchRow(
                  key: const ValueKey('view-artifacts-in-browser'),
                  title: s.viewsArtifactsInBrowser,
                  description: s.viewsArtifactsInBrowserNote,
                  vm: FieldVm(
                    value: _artifacts ?? false,
                    onChanged: (on) => setState(() => _artifacts = on),
                  ),
                ),
              if (_new)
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
                    label: _new ? s.viewsCreate : s.viewsSave,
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

/// The groups Studio knows, under *Who may open*: a tap adds one to the
/// field; one already named is marked.
class _KnownGroups extends StatelessWidget {
  const _KnownGroups({
    required this.groups,
    required this.named,
    required this.onAdd,
  });

  final List<String> groups;
  final Set<String> named;
  final ValueChanged<String> onAdd;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Column(
      crossAxisAlignment: .start,
      spacing: AppSpacing.xs,
      children: [
        Text(
          S.current.viewsOpensKnown,
          style: TextStyle(fontSize: FontSizes.md, color: c.text3),
        ),
        Wrap(
          spacing: AppSpacing.xs,
          runSpacing: AppSpacing.xs,
          children: [
            for (final g in groups)
              Semantics(
                button: true,
                selected: named.contains(g),
                child: InkWell(
                  key: ValueKey('new-view-group-$g'),
                  onTap: () => onAdd(g),
                  borderRadius: Radii.chip,
                  child: TagChip(
                    vm: TagChipVm(
                      label: g,
                      tone: named.contains(g) ? .ember : .neutral,
                    ),
                  ),
                ),
              ),
          ],
        ),
      ],
    );
  }
}
