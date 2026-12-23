import 'dart:math' as math;

import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/pill_tabs.dart';
import '../containers/fact_grid.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import '../views/view_stage.dart';
import '../views/view_style.dart';
import '../views/view_surface.dart';

/// What a change of a draft is about.
enum DraftChangeKind {
  project,
  page,
  artifact,
  flow;

  String label({required bool isNew}) {
    final s = S.current;
    return switch (this) {
      project => isNew ? s.draftNewProject : s.draftChangedProject,
      page => isNew ? s.draftNewPage : s.draftChangedPage,
      artifact => isNew ? s.draftNewArtifact : s.draftChangedArtifact,
      flow => isNew ? s.draftNewFlow : s.draftChangedFlow,
    };
  }
}

/// Which text of a change is on screen.
enum DraftSideTab {
  now,
  proposed;

  String get label => switch (this) {
    now => S.current.draftNow,
    proposed => S.current.draftProposed,
  };
}

/// One change of the draft on screen.
final class DraftChangeVm extends Equatable {
  const DraftChangeVm({
    required this.kind,
    required this.name,
    required this.isNew,
  });

  final DraftChangeKind kind;

  /// The id of the page, the file or the flow; empty for the project.
  final String name;
  final bool isNew;

  String get label => [
    kind.label(isNew: isNew),
    if (name.isNotEmpty) name,
  ].join(' · ');

  @override
  List<Object?> get props => [kind, name, isNew];
}

/// A field of a project a draft changes.
enum DraftField {
  title,
  description,
  tags,
  style,
  home,
  menu;

  String get label => switch (this) {
    title => S.current.draftFieldTitle,
    description => S.current.draftFieldDescription,
    tags => S.current.draftFieldTags,
    style => S.current.draftFieldStyle,
    home => S.current.draftFieldHome,
    menu => S.current.draftFieldMenu,
  };
}

/// A field of the project before and after the draft.
final class DraftFieldVm extends Equatable {
  const DraftFieldVm({
    required this.field,
    required this.was,
    required this.now,
  });

  final DraftField field;
  final String was;
  final String now;

  @override
  List<Object?> get props => [field, was, now];
}

/// What the change picked looks like on the side picked: a page, the text
/// of an HTML file, or the project's fields. None of them: there is
/// nothing on this side ([hasPicture]) or the change has no picture.
final class DraftPictureVm extends Equatable {
  const DraftPictureVm({
    this.hasPicture = true,
    this.page,
    this.html,
    this.fields = const [],
    this.holdsHtml = false,
  });

  final bool hasPicture;
  final ViewStageVm? page;

  /// The text of the HTML file, and its size in bytes.
  final DraftHtmlVm? html;
  final List<DraftFieldVm> fields;

  /// The page holds HTML files: they do not run here.
  final bool holdsHtml;

  @override
  List<Object?> get props => [hasPicture, page, html, fields, holdsHtml];
}

/// An HTML file of a draft, as text.
final class DraftHtmlVm extends Equatable {
  const DraftHtmlVm({required this.text, required this.bytes});

  final String text;
  final int bytes;

  @override
  List<Object?> get props => [text, bytes];
}

/// The changes of the draft on screen and the picture of the one picked,
/// before or after the draft. The picture stands in a frame of its own
/// under Studio's line, so a page cannot pass for Studio. Composed by
/// `DraftsPage`.
class DraftChangeView extends StatelessWidget {
  const DraftChangeView({
    required this.changes,
    required this.picked,
    required this.side,
    required this.picture,
    required this.onChange,
    required this.onSide,
    super.key,
  });

  final List<DraftChangeVm> changes;
  final int picked;
  final DraftSideTab side;
  final DraftPictureVm picture;

  /// A change picked, by its place in the draft.
  final ValueChanged<int> onChange;
  final ValueChanged<DraftSideTab> onSide;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final sided = picture.hasPicture && picture.fields.isEmpty;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 12,
      children: [
        Wrap(
          spacing: 12,
          runSpacing: AppSpacing.sm,
          alignment: .spaceBetween,
          children: [
            PillTabs(
              label: s.draftDifference,
              tabs: [
                for (final (i, c) in changes.indexed)
                  PillTabVm(id: i.toString(), label: c.label),
              ],
              selected: '$picked',
              onSelect: (id) => onChange(int.parse(id)),
            ),
            if (sided)
              PillTabs(
                tabs: [
                  for (final t in DraftSideTab.values)
                    PillTabVm(id: t.name, label: t.label),
                ],
                selected: side.name,
                onSelect: (id) => onSide(DraftSideTab.values.byName(id)),
              ),
          ],
        ),
        Expanded(child: _picture(context)),
      ],
    );
  }

  Widget _picture(BuildContext context) {
    final s = S.current;
    if (!picture.hasPicture) {
      return _Empty(
        changes[picked].kind == .flow ? s.draftNoPicture : s.draftSame,
      );
    }
    if (picture.fields.isNotEmpty) {
      return _Fields(picture.fields);
    }
    if (picture.html case final html?) {
      return _Frame(
        title: s.draftHtmlNote(Formats.bytes(html.bytes)),
        child: _HtmlText(html.text),
      );
    }
    if (picture.page case final page?) {
      return _Frame(
        title: '${s.draftPreview} · ${side.label}. ${s.draftNoWrites}',
        note: picture.holdsHtml ? s.draftHtmlInside : null,
        child: _Page(page),
      );
    }
    return _Empty(s.draftNoPageNow);
  }
}

class _Empty extends StatelessWidget {
  const _Empty(this.text);

  final String text;

  @override
  Widget build(BuildContext context) => Center(
    child: Text(
      text,
      style: boardText(size: FontSizes.md, color: context.colors.text3),
    ),
  );
}

/// The frame around what somebody else made.
class _Frame extends StatelessWidget {
  const _Frame({required this.title, required this.child, this.note});

  final String title;
  final String? note;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      clipBehavior: .antiAlias,
      decoration: BoxDecoration(
        color: c.ground0,
        borderRadius: Radii.card,
        border: Border.all(color: c.line3),
      ),
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          Container(
            padding: Insets.cardRow,
            decoration: BoxDecoration(
              color: c.ground2,
              border: Border(bottom: BorderSide(color: c.line2)),
            ),
            child: Text(
              title,
              style: boardText(size: FontSizes.sm, color: c.text3),
            ),
          ),
          if (note case final note?)
            Padding(
              padding: Insets.sm,
              child: Notice(
                vm: NoticeVm(message: note, tone: .neutral),
              ),
            ),
          Expanded(child: child),
        ],
      ),
    );
  }
}

/// The page as the builder draws it: every part shown, also one whose
/// condition does not hold now, and no part acts. Nothing is read from an
/// address the page names: nobody accepted it yet.
class _Page extends StatelessWidget {
  const _Page(this.page);

  final ViewStageVm page;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => ViewSurface(
      key: ValueKey(page.surfaceId),
      surfaceId: page.surfaceId,
      messages: page.messages.unlockView,
      data: page.data.unlockView,
      density: ViewDensity.forWidth(box.maxWidth),
      format: page.format,
      network: false,
      onPick: (_) {},
      onAction: (_) {},
    ),
  );
}

class _HtmlText extends StatelessWidget {
  const _HtmlText(this.text);

  final String text;

  /// The longest line laid out as one: a page without line breaks is cut.
  static const _chunk = 2000;

  @override
  Widget build(BuildContext context) {
    final lines = [
      for (final line in text.split('\n'))
        if (line.length <= _chunk)
          line
        else
          for (var i = 0; i < line.length; i += _chunk)
            line.substring(i, math.min(i + _chunk, line.length)),
    ];
    return SelectionArea(
      child: ListView.builder(
        padding: Insets.md,
        itemCount: lines.length,
        itemBuilder: (context, i) => Text(
          lines[i],
          style: mono(size: FontSizes.sm, color: context.colors.text2),
        ),
      ),
    );
  }
}

class _Fields extends StatelessWidget {
  const _Fields(this.fields);

  final List<DraftFieldVm> fields;

  String _shown(String text) =>
      text.isEmpty ? S.current.draftFieldEmpty : '“$text”';

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return ListView.separated(
      itemCount: fields.length,
      separatorBuilder: (_, _) => Gaps.sm,
      itemBuilder: (context, i) {
        final f = fields[i];
        return Container(
          padding: Insets.card,
          decoration: BoxDecoration(
            color: c.ground2,
            borderRadius: Radii.control,
            border: Border.all(color: c.line1),
          ),
          child: Row(
            crossAxisAlignment: .start,
            children: [
              SizedBox(
                width: AppSizes.factLabel,
                child: Text(
                  f.field.label,
                  style: boardText(size: FontSizes.md, color: c.text3),
                ),
              ),
              Expanded(
                child: FactGrid(
                  facts: [
                    FactVm(
                      label: S.current.draftNow,
                      value: _shown(f.was),
                    ),
                    FactVm(
                      label: S.current.draftProposed,
                      value: _shown(f.now),
                    ),
                  ],
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}
