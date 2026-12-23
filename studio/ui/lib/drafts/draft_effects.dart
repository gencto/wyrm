import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../containers/section_card.dart';
import '../indicators/quality_mark.dart';
import '../theme/extensions/colors.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import '../views/view_checks.dart';

/// What a key of a draft is used for, in the order they are listed.
enum DraftUseTag {
  read,
  query,
  load,
  set,
  act,
  command;

  /// Reading shows; the others do something: a request to an address too.
  bool get does => index >= load.index;

  String get label => switch (this) {
    read => S.current.draftReadsNew,
    query => S.current.draftQueriesNew,
    load => S.current.draftLoadsNew,
    set => S.current.draftWritesNew,
    act => S.current.draftActsNew,
    command => S.current.draftCommandsNew,
  };
}

/// One thing a draft lets a project or a flow do that it did not before.
final class DraftUseVm extends Equatable {
  const DraftUseVm({
    required this.kind,
    required this.key,
    this.page,
    this.block,
    this.placed,
    this.file,
    this.off = false,
  });

  final DraftUseTag kind;

  /// The key, with its action for one (`…/pump/~act/start`).
  final String key;

  /// The id of the page it is on.
  final String? page;

  /// The block of the flow that does it.
  final String? block;

  /// The flow that does it, when a block of the draft's flow places it on
  /// a site (`wy/<site>/dataflows/<id>`): [block] is then the placing
  /// block and the block of that flow.
  final String? placed;

  /// The HTML file that does it; null for Studio's own parts.
  final String? file;

  /// It is not allowed yet: a person allows it in the builder.
  final bool off;

  @override
  List<Object?> get props => [kind, key, page, block, placed, file, off];
}

/// Names added, removed and changed.
final class DraftNamesVm extends Equatable {
  const DraftNamesVm({
    this.added = const [],
    this.removed = const [],
    this.changed = const [],
  });

  final List<String> added;
  final List<String> removed;
  final List<String> changed;

  @override
  List<Object?> get props => [added, removed, changed];
}

/// The difference and the access of the draft on screen.
final class DraftEffectsVm extends Equatable {
  const DraftEffectsVm({
    this.added = const [],
    this.removed = const [],
    this.changed = const [],
    this.wires = false,
    this.blocks = const DraftNamesVm(),
    this.fields = const [],
    this.rest = false,
    this.uses = const [],
    this.maxperm,
    this.maxpermWas,
    this.checks = const [],
    this.partly = false,
    this.known = true,
  });

  /// The parts of the page or the blocks of the flow, by their ids.
  final List<String> added;
  final List<String> removed;
  final List<String> changed;

  /// The wires between a flow's blocks change.
  final bool wires;

  /// The custom blocks a flow brings with it, by their names.
  final DraftNamesVm blocks;

  /// The other fields of a flow that change, by their names.
  final List<String> fields;

  /// Something changes that none of the lines above says.
  final bool rest;

  /// The new access, whole: Accept allows nothing that is not here.
  final List<DraftUseVm> uses;

  /// The most a flow may do, after and before; null when it stays, and
  /// [maxpermWas] null for a flow that is new.
  final String? maxperm;
  final String? maxpermWas;
  final List<ViewCheckVm> checks;

  /// The change picked has parts or blocks to compare.
  final bool partly;

  /// The access was worked out. When it was not (what the draft changes is
  /// not read, or it cannot be applied) nothing is said of it: an empty
  /// list would read as "no new access".
  final bool known;

  @override
  List<Object?> get props => [
    added,
    removed,
    changed,
    wires,
    blocks,
    fields,
    rest,
    uses,
    maxperm,
    maxpermWas,
    checks,
    partly,
    known,
  ];
}

/// What the draft on screen does: the access it gives first, then what the
/// checks found, then the parts of the change picked. Composed by
/// `DraftsPage`.
class DraftEffects extends StatelessWidget {
  const DraftEffects({required this.vm, super.key});

  final DraftEffectsVm vm;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 12,
      children: [
        if (vm.known)
          SectionCard(
            title: s.draftReach,
            description: s.draftReachNote,
            child: _Uses(vm),
          ),
        if (vm.checks.isNotEmpty)
          SectionCard(
            title: s.draftFaults(vm.checks.length),
            child: _Checks(vm.checks),
          ),
        if (vm.partly) SectionCard(title: s.draftDifference, child: _Parts(vm)),
      ],
    );
  }
}

class _Uses extends StatelessWidget {
  const _Uses(this.vm);

  final DraftEffectsVm vm;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final c = context.colors;
    final (level, was) = (vm.maxperm, vm.maxpermWas);
    if (vm.uses.isEmpty && level == null) {
      return Text(
        s.draftReachNone,
        style: boardText(size: FontSizes.md, color: c.text2),
      );
    }
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 12,
      children: [
        if (level != null)
          Text(
            was == null ? s.draftMaxperm(level) : s.draftMaxpermWas(level, was),
            style: boardText(size: FontSizes.md, color: c.warn),
          ),
        for (final kind in DraftUseTag.values)
          if (vm.uses.any((u) => u.kind == kind))
            Column(
              crossAxisAlignment: .stretch,
              spacing: AppSpacing.xs,
              children: [
                Text(
                  kind.label,
                  style: boardText(
                    size: FontSizes.md,
                    weight: .w600,
                    color: kind.does ? c.warn : c.text1,
                  ),
                ),
                for (final u in vm.uses)
                  if (u.kind == kind) _Use(u),
              ],
            ),
      ],
    );
  }
}

class _Use extends StatelessWidget {
  const _Use(this.use);

  final DraftUseVm use;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final c = context.colors;
    final note = [
      if (use.page case final page?) s.draftOnPage(page),
      if (use.placed case final placed?) s.draftByPlacedFlow(placed),
      if (use.block case final block?) s.draftInBlock(block),
      ?use.file,
      if (use.off) s.draftOff,
    ].join(' · ');
    return Column(
      crossAxisAlignment: .start,
      children: [
        Text(
          use.key,
          style: mono(size: FontSizes.sm, color: c.text1),
        ),
        if (note.isNotEmpty)
          Text(
            note,
            style: boardText(size: FontSizes.sm, color: c.text3),
          ),
      ],
    );
  }
}

class _Checks extends StatelessWidget {
  const _Checks(this.checks);

  final List<ViewCheckVm> checks;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        for (final check in checks)
          Row(
            crossAxisAlignment: .start,
            spacing: 10,
            children: [
              Padding(
                padding: Insets.viewCheckMark,
                child: StateMark(
                  mark: check.tone == .bad ? .cross : .ring,
                  color: toneColor(c, check.tone),
                ),
              ),
              Expanded(
                child: Text(
                  check.text,
                  style: boardText(
                    size: FontSizes.md,
                    height: LineHeights.meta,
                    color: c.text1,
                  ),
                ),
              ),
            ],
          ),
      ],
    );
  }
}

class _Parts extends StatelessWidget {
  const _Parts(this.vm);

  final DraftEffectsVm vm;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final c = context.colors;
    Widget line(String title, List<String> ids) => Column(
      crossAxisAlignment: .stretch,
      children: [
        Text(
          title,
          style: boardText(size: FontSizes.md, color: c.text1),
        ),
        Text(
          ids.join(', '),
          style: mono(size: FontSizes.sm, color: c.text3),
        ),
      ],
    );
    final lines = [
      if (vm.added.isNotEmpty)
        line(s.draftPartsAdded(vm.added.length), vm.added),
      if (vm.removed.isNotEmpty)
        line(s.draftPartsRemoved(vm.removed.length), vm.removed),
      if (vm.changed.isNotEmpty)
        line(s.draftPartsChanged(vm.changed.length), vm.changed),
      if (vm.blocks.added.isNotEmpty) line(s.draftBlocksAdded, vm.blocks.added),
      if (vm.blocks.removed.isNotEmpty)
        line(s.draftBlocksRemoved, vm.blocks.removed),
      if (vm.blocks.changed.isNotEmpty)
        line(s.draftBlocksChanged, vm.blocks.changed),
      if (vm.fields.isNotEmpty) line(s.draftFieldsChanged, vm.fields),
      if (vm.rest)
        Text(
          s.draftRest,
          style: boardText(size: FontSizes.md, color: c.text1),
        ),
      if (vm.wires)
        Text(
          s.draftWires,
          style: boardText(size: FontSizes.md, color: c.text1),
        ),
    ];
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: lines.isEmpty
          ? [
              Text(
                s.draftSame,
                style: boardText(size: FontSizes.md, color: c.text2),
              ),
            ]
          : lines,
    );
  }
}
