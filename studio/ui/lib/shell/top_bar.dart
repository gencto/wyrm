import 'dart:math' as math;

import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/problems_pill.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/quality_mark.dart';
import '../models/tone.dart';
import '../overlays/account_menu.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'window_bar.dart';
import 'wyrm_logo.dart';

/// What the switcher knows of a site's broker (docs/design/specs/offline.md
/// §2): its mark's shape and tone.
enum SiteMark {
  /// It answers.
  up(Mark.dot, Tone.good),

  /// It does not answer: the word *offline* beside it.
  away(Mark.ring, Tone.bad),

  /// Nothing says now: the gateway is lost, or its state was never read.
  unknown(Mark.dashed, Tone.neutral);

  const SiteMark(this.mark, this.tone);

  final Mark mark;
  final Tone tone;
}

/// A site of the switcher.
final class SiteItemVm extends Equatable {
  const SiteItemVm({
    required this.site,
    this.detail,
    this.current = false,
    this.state = SiteMark.up,
  });

  final String site;

  /// `this broker`, `via edge`, `upstream`.
  final String? detail;
  final bool current;

  /// Whether its broker answers.
  final SiteMark state;

  /// Its broker does not answer.
  bool get away => state == SiteMark.away;

  @override
  List<Object?> get props => [site, detail, current, state];
}

/// What the top bar shows.
final class TopBarVm extends Equatable {
  const TopBarVm({
    required this.site,
    required this.sites,
    required this.connected,
    required this.changes,
    required this.user,
    required this.role,
    this.siteAway = false,
    this.siteDetail,
    this.reviewReason,
    this.locale = 'en',
    this.theme = ThemeMode.dark,
    this.problems,
  });

  /// The count of problems not yet looked at, before Review and apply;
  /// null when there is nothing to show (docs/design/specs/errors.md §4).
  final ProblemsPillVm? problems;

  /// The site on screen.
  final String site;

  /// `via edge · central`: how it is reached.
  final String? siteDetail;
  final List<SiteItemVm> sites;
  final bool connected;

  /// The broker of the site on screen does not answer, while the gateway
  /// does: what the screens show of it is the last that was read.
  final bool siteAway;

  /// Staged changes waiting for Review and apply.
  final int changes;

  /// Why Review and apply is disabled (nothing staged).
  final String? reviewReason;
  final String user;
  final String role;

  /// The language code and the theme in use, for the account menu.
  final String locale;
  final ThemeMode theme;

  @override
  List<Object?> get props => [
    locale,
    theme,
    site,
    siteDetail,
    sites,
    connected,
    siteAway,
    changes,
    reviewReason,
    user,
    role,
    problems,
  ];
}

/// Board *Studio · Explorer* top bar: logo, site switcher, search (⌘K),
/// Review and apply with the staged count, account.
class TopBar extends StatelessWidget {
  const TopBar({
    required this.vm,
    required this.onSite,
    required this.onSearch,
    required this.onReview,
    required this.onLogOut,
    this.onProblems,
    this.onLanguage,
    this.onTheme,
    this.onSecurity,
    this.compact = false,
    this.labels = const TopBarLabels(),
    this.window = const WindowBarVm(),
    super.key,
  });

  final TopBarVm vm;
  final ValueChanged<String> onSite;
  final VoidCallback onSearch;
  final VoidCallback onReview;
  final VoidCallback onLogOut;

  /// The problems pill: opens or closes the Problems drawer.
  final VoidCallback? onProblems;

  /// A language or a theme picked in the account menu.
  final ValueChanged<String>? onLanguage;
  final ValueChanged<ThemeMode>? onTheme;

  /// `Security` in the account menu (ADR 0050, board `UnlockApp`).
  final VoidCallback? onSecurity;

  /// Below 800 px: no search field (the icon opens it), no wordmark text.
  final bool compact;
  final TopBarLabels labels;

  /// The frameless window's side of the bar: room for its buttons, and
  /// the bar as its drag area (docs/studio.md §7.1).
  final WindowBarVm window;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final switcher = _SiteSwitcher(
      vm: vm,
      onSite: onSite,
      compact: compact,
      offline: labels.offline,
    );
    final gap = compact ? 10.0 : 20.0;
    return Container(
      height: 56,
      decoration: BoxDecoration(
        color: c.ground0,
        border: Border(bottom: BorderSide(color: c.line1)),
      ),
      child: WindowBar(
        vm: window,
        padding: 16,
        child: Row(
          spacing: gap,
          children: [
            WyrmLogo(showStudio: !compact),
            // Site names and the route are user text: the switcher gives
            // way before the buttons do. It has the room between the logo
            // and the buttons, less the search box's, and no more.
            if (compact)
              Expanded(
                child: Align(
                  alignment: .centerLeft,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      maxWidth: AppSizes.siteSwitcher,
                    ),
                    child: switcher,
                  ),
                ),
              )
            else
              Expanded(
                child: LayoutBuilder(
                  builder: (context, middle) => Row(
                    spacing: gap,
                    children: [
                      ConstrainedBox(
                        constraints: BoxConstraints(
                          maxWidth: math.max(
                            0,
                            math.min(
                              AppSizes.siteSwitcher,
                              middle.maxWidth -
                                  AppSizes.topBarSearchMin * 2 -
                                  gap * 2,
                            ),
                          ),
                        ),
                        child: switcher,
                      ),
                      Flexible(
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 520),
                          child: _SearchBox(
                            onTap: onSearch,
                            hint: labels.search,
                          ),
                        ),
                      ),
                      const Spacer(),
                    ],
                  ),
                ),
              ),
            if (compact)
              IconButton(
                onPressed: onSearch,
                icon: AppIconView(AppIcon.uiSearch, color: c.text3),
              ),
            if (vm.problems case final p?)
              ProblemsPill(vm: p, onTap: onProblems ?? () {}),
            _ReviewButton(
              count: vm.changes,
              label: compact ? labels.reviewShort : labels.review,
              reason: vm.reviewReason,
              onTap: onReview,
            ),
            _Account(
              vm: vm,
              onLogOut: onLogOut,
              onLanguage: onLanguage ?? (_) {},
              onTheme: onTheme ?? (_) {},
              onSecurity: onSecurity,
            ),
          ],
        ),
      ),
    );
  }
}

/// The words of the top bar, localized by the connector.
final class TopBarLabels {
  const TopBarLabels({
    this.search = 'Go to a node, action or link',
    this.review = 'Review and apply',
    this.reviewShort = 'Review',
    this.offline = 'offline',
  });

  final String search;
  final String review;
  final String reviewShort;

  /// The state of a site whose broker does not answer.
  final String offline;
}

/// The site on screen, and under it the list of the sites to go to.
///
/// A site's name and its route are user text, so the box has a bounded
/// width: the name keeps its room first, the route takes what is left or
/// is left out, and the state word is never cut. What is cut or left out
/// is in the tooltip.
class _SiteSwitcher extends StatelessWidget {
  const _SiteSwitcher({
    required this.vm,
    required this.onSite,
    required this.compact,
    required this.offline,
  });

  final TopBarVm vm;
  final ValueChanged<String> onSite;
  final bool compact;

  /// The word for a site whose broker does not answer.
  final String offline;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final nameStyle = mono(size: FontSizes.lg, color: c.text1);
    final routeStyle = AppText.sm.copyWith(color: c.text4);
    final stateStyle = AppText.sm.copyWith(color: c.bad);
    // The gateway first: without it nothing about the site is known, and
    // the banner under the bar says so.
    final state = vm.connected && vm.siteAway ? offline : null;
    final route = vm.siteDetail;
    final border = BorderSide(color: c.line2);
    return LayoutBuilder(
      builder: (context, box) {
        double width(String text, TextStyle style) =>
            _textWidth(context, text, style);
        const gap = AppSpacing.siteParts;
        // What the name, the route and the state share: the box less its
        // padding, its mark and its chevron.
        final inner =
            box.maxWidth -
            Insets.field.horizontal -
            border.width * 2 -
            MarkSize.regular.side -
            IconSizes.md -
            gap * 2;
        if (inner < -gap) {
          // A bar this narrow has no room for the box itself.
          return const SizedBox.shrink();
        }
        // The state word gives way only when the name would have no room
        // beside it: the ring still says it, and the tooltip the word.
        final stateRoom = state == null ? 0 : width(state, stateStyle) + gap;
        final showState =
            state != null && inner - stateRoom >= AppSizes.siteNameMin;
        final room = showState ? inner - stateRoom : inner;
        // No room for a name: the mark and the chevron alone.
        final bare = room < AppSizes.siteNameMin;
        final name = width(vm.site, nameStyle);
        final routeRoom = room - name - gap;
        final showRoute =
            !compact && route != null && routeRoom >= AppSizes.siteRoute;
        final whole =
            !bare &&
            name <= room &&
            (state == null || showState) &&
            (route == null ||
                (showRoute && width(route, routeStyle) <= routeRoom));
        return PopupMenuButton<String>(
          tooltip: whole ? '' : [vm.site, ?route, ?state].join(' · '),
          onSelected: onSite,
          color: c.ground2,
          shadowColor: c.ground0,
          position: .under,
          offset: const Offset(0, AppSpacing.xs),
          menuPadding: Insets.menu,
          constraints: const BoxConstraints.tightFor(width: AppSizes.menu),
          shape: RoundedRectangleBorder(
            borderRadius: Radii.card,
            side: BorderSide(color: c.line3),
          ),
          itemBuilder: (_) => [
            for (final s in vm.sites)
              PopupMenuItem(
                value: s.site,
                height: AppSizes.siteRow,
                padding: Insets.menuItem,
                child: _SiteRow(vm: s, offline: offline),
              ),
          ],
          child: Container(
            height: 40,
            padding: Insets.field,
            decoration: BoxDecoration(
              color: c.ground2,
              border: .fromBorderSide(border),
              borderRadius: Radii.control,
            ),
            child: Row(
              mainAxisSize: .min,
              spacing: gap,
              children: [
                StateMark(
                  mark: vm.connected && !vm.siteAway ? Mark.dot : Mark.ring,
                  color: !vm.connected
                      ? c.warn
                      : vm.siteAway
                      ? c.bad
                      : c.good,
                ),
                if (!bare)
                  Flexible(
                    child: Text(
                      vm.site,
                      maxLines: 1,
                      softWrap: false,
                      overflow: .ellipsis,
                      style: nameStyle,
                    ),
                  ),
                if (showRoute)
                  ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: routeRoom),
                    child: Text(
                      route,
                      maxLines: 1,
                      softWrap: false,
                      overflow: .ellipsis,
                      style: routeStyle,
                    ),
                  ),
                if (showState)
                  Text(state, maxLines: 1, softWrap: false, style: stateStyle),
                AppIconView(
                  AppIcon.uiChevronDown,
                  size: IconSizes.md,
                  color: c.text3,
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// A site of the list: its mark, its name and, when its broker does not
/// answer, the word for it; under the name, how the site is reached. The
/// name and the route are cut with `…`, the word never; a row that cuts
/// one has the whole of it in its tooltip.
class _SiteRow extends StatelessWidget {
  const _SiteRow({required this.vm, required this.offline});

  final SiteItemVm vm;
  final String offline;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final nameStyle = mono(
      weight: vm.current ? .w600 : .w400,
      color: vm.current ? c.text1 : c.text2,
    );
    final routeStyle = AppText.sm.copyWith(color: c.text4);
    final stateStyle = AppText.sm.copyWith(color: c.bad);
    final route = vm.detail;
    // The menu has one width, so what a row cuts is known without a
    // layout pass (a menu measures its rows, which a LayoutBuilder
    // cannot answer).
    final line =
        AppSizes.menu - Insets.menuItem.horizontal - Insets.siteRoute.left;
    final nameRoom =
        line -
        (vm.away
            ? _textWidth(context, offline, stateStyle) + AppSpacing.siteParts
            : 0);
    final whole =
        _textWidth(context, vm.site, nameStyle) <= nameRoom &&
        (route == null || _textWidth(context, route, routeStyle) <= line);
    final row = Column(
      mainAxisSize: .min,
      crossAxisAlignment: .start,
      spacing: AppSpacing.siteLines,
      children: [
        Row(
          spacing: AppSpacing.siteParts,
          children: [
            StateMark(
              mark: vm.state.mark,
              color: toneColor(c, vm.state.tone),
            ),
            Expanded(
              child: Text(
                vm.site,
                maxLines: 1,
                softWrap: false,
                overflow: .ellipsis,
                style: nameStyle,
              ),
            ),
            if (vm.away)
              Text(offline, maxLines: 1, softWrap: false, style: stateStyle),
          ],
        ),
        if (route != null)
          Padding(
            padding: Insets.siteRoute,
            child: Text(
              route,
              maxLines: 1,
              softWrap: false,
              overflow: .ellipsis,
              style: routeStyle,
            ),
          ),
      ],
    );
    return whole
        ? row
        : Tooltip(
            message: [vm.site, ?route, if (vm.away) offline].join(' · '),
            child: row,
          );
  }
}

/// The width of [text] on one line in [style], as the bar draws it.
double _textWidth(BuildContext context, String text, TextStyle style) {
  final painter = TextPainter(
    text: TextSpan(
      text: text,
      style: DefaultTextStyle.of(context).style.merge(style),
    ),
    textDirection: Directionality.of(context),
    textScaler: MediaQuery.textScalerOf(context),
    maxLines: 1,
  )..layout();
  final width = painter.width;
  painter.dispose();
  return width;
}

class _SearchBox extends StatelessWidget {
  const _SearchBox({required this.onTap, required this.hint});

  final VoidCallback onTap;
  final String hint;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return InkWell(
      onTap: onTap,
      borderRadius: Radii.control,
      child: Container(
        height: 40,
        padding: Insets.field,
        decoration: BoxDecoration(
          color: c.ground2,
          border: .all(color: c.line1),
          borderRadius: Radii.control,
        ),
        // A narrow box drops the key cap, then the hint, then the glyph,
        // never overflows.
        child: LayoutBuilder(
          builder: (context, box) => Row(
            spacing: 10,
            children: [
              if (box.maxWidth >= IconSizes.md)
                AppIconView(
                  AppIcon.uiSearch,
                  size: IconSizes.md,
                  color: c.text3,
                ),
              if (box.maxWidth >= 60)
                Expanded(
                  child: Text(
                    hint,
                    maxLines: 1,
                    overflow: .ellipsis,
                    style: TextStyle(fontSize: FontSizes.lg, color: c.text4),
                  ),
                ),
              if (box.maxWidth >= 140)
                Container(
                  padding: Insets.tag,
                  decoration: BoxDecoration(
                    border: .all(color: c.line2),
                    borderRadius: Radii.chip,
                  ),
                  child: Text(
                    '⌘K',
                    style: mono(size: FontSizes.sm, color: c.text3),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _ReviewButton extends StatelessWidget {
  const _ReviewButton({
    required this.count,
    required this.label,
    required this.reason,
    required this.onTap,
  });

  final int count;
  final String label;
  final String? reason;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final enabled = count > 0;
    final button = Material(
      color: enabled ? c.ember : c.ground2,
      shape: RoundedRectangleBorder(
        borderRadius: Radii.button,
        side: BorderSide(color: enabled ? c.ember : c.line1),
      ),
      child: InkWell(
        onTap: enabled ? onTap : null,
        borderRadius: Radii.button,
        child: Container(
          height: 40,
          padding: const EdgeInsets.symmetric(horizontal: AppSpacing.md),
          child: Row(
            spacing: 10,
            children: [
              Text(
                label,
                style: TextStyle(
                  fontSize: FontSizes.lg,
                  fontWeight: .w600,
                  color: enabled ? c.onEmber : c.muted,
                ),
              ),
              Container(
                constraints: const BoxConstraints(minWidth: 22),
                height: 22,
                padding: Insets.badge,
                alignment: .center,
                decoration: BoxDecoration(
                  color: enabled ? c.ground0 : c.ground4,
                  borderRadius: BorderRadius.circular(AppRadii.toggle),
                ),
                child: Text(
                  '$count',
                  style: TextStyle(
                    fontSize: FontSizes.sm,
                    color: enabled ? c.emberSoft : c.muted,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
    return enabled || reason == null
        ? button
        : Tooltip(message: reason, child: button);
  }
}

/// The avatar: the user's initials; a tap opens the [AccountMenu] under
/// it (owner decision 2026-11-09: the language and the theme live there).
class _Account extends StatelessWidget {
  const _Account({
    required this.vm,
    required this.onLogOut,
    required this.onLanguage,
    required this.onTheme,
    this.onSecurity,
  });

  final TopBarVm vm;
  final VoidCallback onLogOut;
  final ValueChanged<String> onLanguage;
  final ValueChanged<ThemeMode> onTheme;
  final VoidCallback? onSecurity;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final initials = vm.user.isEmpty
        ? '?'
        : vm.user
              .replaceFirst(RegExp('^user:'), '')
              .characters
              .take(2)
              .toString()
              .toUpperCase();
    return Tooltip(
      message: '${vm.user}, ${vm.role}',
      child: InkWell(
        customBorder: const CircleBorder(),
        onTap: () {
          final box = context.findRenderObject()! as RenderBox;
          AccountMenu.show(
            context,
            at: box.localToGlobal(box.size.bottomRight(Offset.zero)),
            vm: AccountMenuVm(
              user: vm.user,
              role: vm.role,
              locale: vm.locale,
              theme: vm.theme,
            ),
            onLanguage: onLanguage,
            onTheme: onTheme,
            onLogOut: onLogOut,
            onSecurity: onSecurity,
          ).ignore();
        },
        child: Container(
          width: 40,
          height: 40,
          alignment: .center,
          decoration: BoxDecoration(
            shape: .circle,
            color: c.ground4,
            border: .all(color: c.line2),
          ),
          child: Text(
            initials,
            style: TextStyle(
              fontSize: FontSizes.md,
              fontWeight: .w600,
              color: c.text1,
            ),
          ),
        ),
      ),
    );
  }
}
