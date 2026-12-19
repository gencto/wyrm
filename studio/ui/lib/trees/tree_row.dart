import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/fail_chip.dart';
import '../indicators/node_state.dart';
import '../indicators/quality_mark.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// One row of the tree.
final class TreeRowVm extends Equatable {
  const TreeRowVm({
    required this.id,
    required this.name,
    required this.depth,
    this.icon = AppIcon.nodeSection,
    this.hasChildren = false,
    this.expanded = false,
    this.selected = false,
    this.staged = false,
    this.mode,
    this.state,
    this.count,
    this.draft = false,
    this.hasHistory = false,
    this.marked = false,
    this.tag,
    this.value,
    this.ember = false,
    this.drag,
    this.failed,
  });

  /// The node's key.
  final String id;
  final String name;
  final int depth;

  /// A `node_` icon.
  final AppIcon icon;

  /// A child node exists (spec 02 `has_nodes`): the triangle.
  final bool hasChildren;
  final bool expanded;
  final bool selected;

  /// An ember dot: a change waits to be applied.
  final bool staged;

  /// A link's run mode: its chip (`Process`).
  final LinkModeTag? mode;

  /// A link's or a flow's state: a dot, its word the tooltip.
  final NodeState? state;

  /// Right-aligned grey: the children shown under an open row…
  final int? count;

  /// …or `draft`, a flow never deployed.
  final bool draft;

  /// The point has a history store.
  final bool hasHistory;

  /// Added to the selection for Copy keys (⌘/Shift-click).
  final bool marked;

  /// A type tag in place of the kind icon (`.0`, `01`, `≡`, `Aa`, `ACT`):
  /// a value leaf or an action of the flow editor's Tree tab
  /// (flow-editor.md §18). The Explorer's tree has none.
  final String? tag;

  /// Right-aligned mono text: a leaf's live value, an action's `2 in`.
  final String? value;

  /// An action row: its tag and its value in ember.
  final bool ember;

  /// What a drag of this row carries (`key:<point>`, `act:<node>/<a>`);
  /// null: the row is not dragged.
  final String? drag;

  /// A read of the node failed (its list, its meta, its value): the chip
  /// `read failed` beside the name, the reason as its tooltip
  /// (docs/design/specs/errors.md §4).
  final FailChipVm? failed;

  @override
  List<Object?> get props => [
    id,
    name,
    depth,
    icon,
    hasChildren,
    expanded,
    selected,
    staged,
    mode,
    state,
    count,
    draft,
    hasHistory,
    marked,
    tag,
    value,
    ember,
    drag,
    failed,
  ];
}

/// 40 high (32 compact), indented 10 + 16 per level, radius 6: chevron 14,
/// the kind icon 16 (`AppIcon.nodeName`), the name in mono 13, then the run
/// mode chip, the meta and the state dot 8 (docs/design/specs/explorer.md
/// §2). Selected is the ember tint with the icon in ember and the name in
/// 600.
class TreeRow extends StatelessWidget {
  const TreeRow({
    required this.vm,
    this.onTap,
    this.onToggle,
    this.onMore,
    this.height = 40,
    super.key,
  });

  final TreeRowVm vm;
  final ValueChanged<String>? onTap;
  final ValueChanged<String>? onToggle;

  /// The `⋯` button of the selected row: the node menu at that point.
  final ItemAt<String>? onMore;
  final double height;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final sel = vm.selected;
    // The compact row of a side panel (the flow editor's Tree tab): less
    // indent, and a tagged leaf stands where its parent's icon does.
    final compact = height < 40;
    final leaf = compact && vm.tag != null && !vm.hasChildren;
    return InkWell(
      onTap: onTap == null ? null : () => onTap!(vm.id),
      borderRadius: Radii.segment,
      hoverColor: c.ground3,
      child: Container(
        height: height,
        padding: EdgeInsets.only(
          left: compact ? 6 + vm.depth * 12 : 10 + vm.depth * AppSpacing.md,
          right: compact ? AppSpacing.sm : 10,
        ),
        decoration: BoxDecoration(
          color: sel ? c.emberTint : (vm.marked ? c.ground3 : null),
          borderRadius: Radii.segment,
        ),
        child: Row(
          spacing: compact ? 6 : 8,
          children: [
            if (!leaf)
              SizedBox(
                width: 16,
                child: vm.hasChildren
                    ? GestureDetector(
                        onTap: onToggle == null ? null : () => onToggle!(vm.id),
                        child: AnimatedRotation(
                          turns: vm.expanded ? 0.25 : 0,
                          duration: const Duration(milliseconds: 120),
                          child: AppIconView(
                            AppIcon.uiChevronRight,
                            size: IconSizes.sm,
                            color: c.text4,
                          ),
                        ),
                      )
                    : null,
              ),
            if (vm.tag case final tag?)
              SizedBox(
                width: 24,
                child: Text(
                  tag,
                  maxLines: 1,
                  overflow: .clip,
                  style: mono(
                    size: FontSizes.xxs,
                    weight: vm.ember ? .w600 : .w400,
                    color: vm.ember ? c.emberSoft : c.text4,
                  ),
                ),
              )
            else
              AppIconView(
                vm.icon,
                size: IconSizes.md,
                color: sel ? c.ember : c.text4,
              ),
            Expanded(
              child: Row(
                spacing: 8,
                children: [
                  Flexible(
                    child: Text(
                      vm.name,
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: mono(
                        size: compact ? FontSizes.sm : FontSizes.md,
                        weight: sel ? .w600 : .w400,
                        color: sel ? c.text1 : c.text2,
                      ),
                    ),
                  ),
                  if (vm.failed case final f?) FailChip(vm: f),
                ],
              ),
            ),
            if (vm.staged)
              Container(
                width: 6,
                height: 6,
                decoration: BoxDecoration(shape: .circle, color: c.ember),
              ),
            if (vm.value case final v?)
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 72),
                child: Text(
                  v,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: mono(
                    size: FontSizes.xs,
                    color: vm.ember ? c.emberSoft : c.text3,
                  ),
                ),
              ),
            if (vm.hasHistory)
              AppIconView(
                AppIcon.actionHist,
                size: IconSizes.sm,
                color: c.text4,
              ),
            if (vm.mode case final m?) _Chip(m.label),
            if (vm.count != null || vm.draft)
              Text(
                vm.draft ? S.current.treeDraft : '${vm.count}',
                style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
              ),
            if (vm.state case final t?)
              Tooltip(
                message: t.label,
                child: StateMark(
                  // a state not known now is dashed, as a stale value
                  mark: t == NodeState.unknown ? Mark.dashed : Mark.dot,
                  color: toneColor(c, t.tone),
                ),
              ),
            if (sel && onMore != null)
              GestureDetector(
                onTapUp: (d) => onMore!(vm.id, d.globalPosition),
                child: Container(
                  width: 32,
                  height: 32,
                  alignment: .center,
                  decoration: BoxDecoration(
                    color: Color.lerp(c.emberTint, c.emberLine, 0.35),
                    borderRadius: Radii.segment,
                  ),
                  child: AppIconView(
                    AppIcon.uiMore,
                    size: IconSizes.md,
                    color: c.emberSoft,
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// The run mode of a link row: 11, padding 2 × 6, radius 4, ground/4 with
/// text/3: smaller than the shared tag chip, to sit in a 40 row.
class _Chip extends StatelessWidget {
  const _Chip(this.label);

  final String label;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: Insets.tag,
      decoration: BoxDecoration(color: c.ground4, borderRadius: Radii.chip),
      child: Text(
        label,
        style: TextStyle(fontSize: FontSizes.xs, color: c.text3),
      ),
    );
  }
}
