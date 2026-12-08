import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/action_row.dart';
import '../buttons/button.dart';
import '../buttons/pill_tabs.dart';
import '../containers/detail_inspector.dart';
import '../containers/fact_grid.dart';
import '../containers/page_header.dart';
import '../indicators/app_icon.dart';
import '../indicators/status_pill.dart';
import '../models/tone.dart';
import '../tables/row_table.dart';
import '../theme/spacing.dart';

/// Which projects Views lists.
enum ViewsFilterTab {
  all,
  published,
  drafts;

  String get label => switch (this) {
    all => S.current.viewsFilterAll,
    published => S.current.viewsFilterPublished,
    drafts => S.current.viewsFilterDrafts,
  };
}

/// Where a project stands between its draft and its versions.
enum ViewStatusTag {
  neverPublished(Tone.neutral),
  published(Tone.good),
  draftChanged(Tone.ember),
  withdrawn(Tone.warn);

  const ViewStatusTag(this.tone);

  final Tone tone;

  /// `v4 published`, `v4 · draft changed`, `never published`.
  String label(int? version) => switch (this) {
    neverPublished => S.current.viewsNeverPublished,
    published => S.current.viewsPublished(version ?? 0),
    draftChanged => S.current.viewsDraftChanged(version ?? 0),
    withdrawn => S.current.viewsWithdrawn(version ?? 0),
  };

  StatusPillVm pill(int? version) =>
      StatusPillVm(label: label(version), tone: tone);
}

/// What the inspector of a project starts.
enum ViewsAction { open, edit, details, publish, unpublish, remove }

/// One published version, as the inspector lists it.
final class ViewVersionVm extends Equatable {
  const ViewVersionVm({
    required this.number,
    required this.who,
    required this.when,
  });

  final int number;
  final String who;
  final DateTime when;

  @override
  List<Object?> get props => [number, who, when];
}

/// One project Studio keeps, as Views draws it.
final class ViewProjectRowVm extends Equatable {
  const ViewProjectRowVm({
    required this.id,
    required this.name,
    required this.status,
    required this.changed,
    this.version,
    this.description = '',
    this.tags = const [],
    this.pages = const [],
    this.changedBy = '',
    this.groups = const [],
    this.legacyRoles = const [],
    this.style,
    this.versions = const [],
    this.writes = false,
  });

  final String id;
  final String name;
  final ViewStatusTag status;

  /// The last published version's number.
  final int? version;
  final String description;
  final List<String> tags;

  /// The titles of the draft's pages.
  final List<String> pages;
  final DateTime changed;
  final String changedBy;

  /// The company groups whose people may open it; empty: everyone who
  /// logs in. Admins always may.
  final List<String> groups;

  /// The roles it named before groups: until its details are saved, only
  /// admins open it.
  final List<String> legacyRoles;

  /// The style guide it names; null: Studio's.
  final String? style;

  /// The newest first.
  final List<ViewVersionVm> versions;

  /// The view may set values and run actions; off: it only shows.
  final bool writes;

  @override
  List<Object?> get props => [
    id,
    name,
    status,
    version,
    description,
    tags,
    pages,
    changed,
    changedBy,
    groups,
    legacyRoles,
    style,
    versions,
    writes,
  ];
}

/// What Views draws: the projects by the filter, the one picked, the time
/// "ago" is counted from.
final class ViewsVm extends Equatable {
  const ViewsVm({
    required this.filter,
    required this.projects,
    required this.now,
    this.total = 0,
    this.picked,
  });

  final ViewsFilterTab filter;
  final List<ViewProjectRowVm> projects;

  /// How many projects are kept, whatever the filter.
  final int total;
  final String? picked;
  final DateTime now;

  @override
  List<Object?> get props => [filter, projects, total, picked, now];
}

/// Board *Views · the list* (docs/design/specs/views-builder.md): the
/// projects Studio keeps with their state, and the inspector of the one
/// picked: Open, Edit, Publish, its versions, Remove.
class ViewsPage extends StatelessWidget {
  const ViewsPage({
    required this.vm,
    required this.onNew,
    required this.onFilter,
    required this.onRow,
    required this.onAction,
    super.key,
  });

  final ViewsVm vm;
  final VoidCallback onNew;
  final ValueChanged<ViewsFilterTab> onFilter;

  /// A project picked, by its id.
  final ValueChanged<String> onRow;

  /// An action of the picked project.
  final ValueChanged<ViewsAction> onAction;

  String _ago(DateTime at) => Formats.ago(at, now: vm.now);

  String _changed(ViewProjectRowVm p) => p.changedBy.isEmpty
      ? _ago(p.changed)
      : S.current.viewsChangedBy(p.changedBy, _ago(p.changed));

  List<RowVm<String>> get _rows => [
    for (final p in vm.projects)
      RowVm(
        id: p.id,
        selected: p.id == vm.picked,
        cells: [
          CellVm(
            title: p.name,
            subtitle: p.tags.isEmpty ? p.id : p.tags.join(' · '),
            strong: true,
          ),
          CellVm(title: p.status.label(p.version), tone: p.status.tone),
          CellVm(
            title: S.current.viewsPagesCount(p.pages.length),
            subtitle: p.pages.take(3).join(', '),
          ),
          CellVm(title: _changed(p)),
        ],
      ),
  ];

  DetailInspectorVm<ViewsAction>? get _inspector {
    final p = vm.projects.where((p) => p.id == vm.picked).firstOrNull;
    if (p == null) {
      return null;
    }
    final s = S.current;
    return DetailInspectorVm(
      eyebrow: s.viewsEyebrow,
      title: p.name,
      pill: p.status.pill(p.version),
      keyName: p.id,
      facts: [
        if (p.description.isNotEmpty)
          FactVm(label: s.factAbout, value: p.description),
        if (p.tags.isNotEmpty)
          FactVm(label: s.viewsFactTags, value: p.tags.join(', ')),
        FactVm(label: s.viewsFactPages, value: p.pages.join(', ')),
        FactVm(label: s.viewsFactChanged, value: _changed(p)),
        FactVm(
          label: s.viewsFactOpens,
          value: switch (p) {
            _ when p.legacyRoles.isNotEmpty => s.viewsAdminsOnly(
              p.legacyRoles.join(', '),
            ),
            _ when p.groups.isEmpty => s.viewsEveryone,
            _ => p.groups.join(', '),
          },
        ),
        FactVm(
          label: s.viewsFactWrites,
          value: p.writes ? s.viewsYes : s.viewsNo,
        ),
        FactVm(label: s.viewsFactStyle, value: p.style ?? s.viewsStudioStyle),
        if (p.versions.isNotEmpty)
          FactVm(
            label: s.viewsFactVersions,
            value: [
              for (final v in p.versions)
                s.viewsVersionLine(v.number, v.who, _ago(v.when)),
            ].join('\n'),
          ),
      ],
      groups: [
        ActionGroupVm(
          label: s.groupWork,
          actions: [
            ActionRowVm(
              id: ViewsAction.open,
              icon: AppIcon.uiView,
              title: s.viewsActOpen,
              description: s.viewsActOpenNote,
            ),
            ActionRowVm(
              id: ViewsAction.edit,
              icon: AppIcon.actionEdit,
              title: s.viewsActEdit,
              description: s.viewsActEditNote,
              tone: Tone.ember,
            ),
            ActionRowVm(
              id: ViewsAction.details,
              icon: AppIcon.uiProfile,
              title: s.viewsActDetails,
              description: s.viewsActDetailsNote,
            ),
            ActionRowVm(
              id: ViewsAction.publish,
              icon: AppIcon.actionUp,
              title: s.viewsActPublish,
              description: s.viewsActPublishNote,
              disabledReason: p.status == .published
                  ? s.viewsActPublishNothing
                  : null,
            ),
            ActionRowVm(
              id: ViewsAction.unpublish,
              icon: AppIcon.actionBlock,
              title: s.viewsActUnpublish,
              description: s.viewsActUnpublishNote,
              disabledReason:
                  p.status == .neverPublished || p.status == .withdrawn
                  ? s.viewsActUnpublishNothing
                  : null,
            ),
            ActionRowVm(
              id: ViewsAction.remove,
              icon: AppIcon.actionTrash,
              title: s.viewsActRemove,
              description: s.viewsActRemoveNote,
              tone: Tone.bad,
            ),
          ],
        ),
      ],
      footer: s.viewsFooter,
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final body = ListView(
      padding: Insets.workspace,
      children: [
        PageHeader(
          title: s.viewsTitle,
          subtitle: s.viewsSubtitle,
          trailing: Button.primary(
            label: s.viewsNew,
            icon: AppIcon.uiAdd,
            onPressed: onNew,
          ),
        ),
        Gaps.underHeader,
        Align(
          alignment: .centerLeft,
          child: PillTabs(
            tabs: [
              for (final f in ViewsFilterTab.values)
                PillTabVm(id: f.name, label: f.label),
            ],
            selected: vm.filter.name,
            onSelect: (id) => onFilter(ViewsFilterTab.values.byName(id)),
          ),
        ),
        Gaps.md,
        RowTable(
          columns: [
            ColumnVm(s.viewsColView, flex: 4),
            ColumnVm(s.viewsColState, flex: 3),
            ColumnVm(s.viewsColPages, flex: 4),
            ColumnVm(s.viewsColChanged, flex: 3),
          ],
          rows: _rows,
          onTap: onRow,
          empty: vm.total == 0 ? s.viewsNone : s.viewsNoneFiltered,
        ),
      ],
    );
    return LayoutBuilder(
      builder: (context, box) {
        final ins = _inspector;
        if (ins == null || box.maxWidth < 1000) {
          return body;
        }
        return Row(
          crossAxisAlignment: .stretch,
          children: [
            Expanded(child: body),
            DetailInspector(vm: ins, onAction: onAction),
          ],
        );
      },
    );
  }
}
