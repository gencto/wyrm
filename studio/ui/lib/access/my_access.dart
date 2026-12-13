import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../containers/page_header.dart';
import '../containers/section_card.dart';
import '../indicators/level_badge.dart';
import '../shell/studio_frame.dart';
import '../theme/extensions/colors.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// One section of the site as the session reaches it (ADR 0062): [any] is
/// the highest level of some part of it, [all] the level of all of it.
final class ReachRowVm extends Equatable {
  const ReachRowVm({
    required this.section,
    required this.any,
    required this.all,
  });

  /// The section's own name (`downstream`, `sys`).
  final String section;
  final AccessLevel any;
  final AccessLevel all;

  @override
  List<Object?> get props => [section, any, all];
}

/// One grant of the session: a key pattern and its level.
final class MyGrantVm extends Equatable {
  const MyGrantVm({required this.key, required this.level});

  final String key;
  final AccessLevel level;

  @override
  List<Object?> get props => [key, level];
}

/// A workspace that is not in the rail, and what it needs: [level] on some
/// part of [section].
final class HiddenWorkspaceVm extends Equatable {
  const HiddenWorkspaceVm({
    required this.tab,
    required this.section,
    required this.level,
  });

  final WorkspaceTab tab;
  final String section;
  final AccessLevel level;

  @override
  List<Object?> get props => [tab, section, level];
}

/// What [MyAccess] draws.
final class MyAccessVm extends Equatable {
  const MyAccessVm({
    required this.user,
    required this.site,
    this.roles = const IListConst([]),
    this.max,
    this.reach = const IListConst([]),
    this.grants = const IListConst([]),
    this.hidden = const IListConst([]),
  });

  final String user;
  final String site;
  final IList<String> roles;

  /// The highest level of the session (`/api/me` `max`).
  final AccessLevel? max;
  final IList<ReachRowVm> reach;
  final IList<MyGrantVm> grants;
  final IList<HiddenWorkspaceVm> hidden;

  @override
  List<Object?> get props => [user, site, roles, max, reach, grants, hidden];
}

/// "My access" (ADR 0062): Access for a session that does not manage
/// users. What the session's roles reach, from what the gateway told at
/// log-in or since; nothing here is read from the broker. The workspaces
/// that left the rail are named with what each needs, so the reasons are
/// in one place (the exception to rule 8, docs/studio.md §2).
class MyAccess extends StatelessWidget {
  const MyAccess({required this.vm, super.key});

  final MyAccessVm vm;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final c = context.colors;
    final text = AppText.md.copyWith(color: c.text2);
    final code = mono(size: FontSizes.sm, color: c.text1);
    Widget row(Widget lead, List<Widget> tail) => Padding(
      padding: Insets.sm,
      child: Row(
        spacing: AppSpacing.sm,
        children: [
          Expanded(child: lead),
          ...tail,
        ],
      ),
    );
    return SingleChildScrollView(
      padding: Insets.lg,
      child: Column(
        crossAxisAlignment: .start,
        spacing: AppSpacing.md,
        children: [
          PageHeader(
            title: s.myAccessTitle,
            subtitle: s.myAccessSubtitle(vm.user, vm.site),
          ),
          SectionCard(
            title: s.myAccessRoles,
            description: s.myAccessRolesNote,
            child: row(
              Text(
                vm.roles.isEmpty ? s.myAccessNoRole : vm.roles.join(', '),
                style: text,
              ),
              [
                if (vm.max case final m?) ...[
                  Text(s.myAccessMax, style: text),
                  LevelBadge.of(m),
                ],
              ],
            ),
          ),
          SectionCard(
            title: s.myAccessReach,
            description: s.myAccessReachNote,
            child: Column(
              children: [
                for (final r in vm.reach)
                  row(Text(r.section, style: code), [
                    Text(s.myAccessSome, style: text),
                    LevelBadge.of(r.any),
                    Text(s.myAccessAll, style: text),
                    LevelBadge.of(r.all),
                  ]),
              ],
            ),
          ),
          SectionCard(
            title: s.myAccessGrants,
            description: s.myAccessGrantsNote,
            child: Column(
              children: [
                for (final g in vm.grants)
                  row(Text(g.key, style: code), [LevelBadge.of(g.level)]),
              ],
            ),
          ),
          if (vm.hidden.isNotEmpty)
            SectionCard(
              title: s.myAccessHidden,
              description: s.myAccessHiddenNote,
              child: Column(
                children: [
                  for (final h in vm.hidden)
                    row(Text(h.tab.label, style: text), [
                      Text(
                        s.myAccessNeeds(h.level.label, h.section),
                        style: text,
                      ),
                    ]),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
