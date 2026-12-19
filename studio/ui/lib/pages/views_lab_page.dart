import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../buttons/pill_tabs.dart';
import '../buttons/theme_switcher.dart';
import '../indicators/wyrm_loader.dart';
import '../inputs/switch_row.dart';
import '../models/value_changed.dart';
import '../shell/window_bar.dart';
import '../theme/common.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import '../views/view_checks.dart';
import '../views/view_project_shell.dart';
import '../views/view_result_vm.dart';
import '../views/view_stage.dart';
import '../views/view_surface.dart';
import 'views_lab_data.dart';

/// The views lab (docs/design/specs/genui-views.md §4): a sample or pasted
/// A2UI document on the left, its surface in the middle at the width of a
/// desktop, a 10" panel or a phone, and what Studio found on the right
/// (checks, the messages as sent, the data model). An experiment page: it
/// answers whether genui can draw WYRM views, it is not the final screen.
class ViewsLabPage extends StatelessWidget {
  const ViewsLabPage({
    required this.onBack,
    required this.theme,
    required this.samples,
    required this.sample,
    required this.onRefine,
    required this.project,
    required this.draft,
    required this.onShowDraft,
    required this.result,
    required this.width,
    required this.density,
    required this.stage,
    required this.onAction,
    required this.onItem,
    required this.onCrumb,
    required this.onPageBack,
    required this.tab,
    required this.checks,
    required this.problems,
    this.onSaveProject,
    this.pasted,
    this.window = const WindowBarVm(),
    super.key,
  });

  final VoidCallback onBack;

  /// The frameless window's side of the top bar.
  final WindowBarVm window;
  final FieldVm<ThemeMode> theme;

  /// The names of the samples to pick from.
  final List<String> samples;

  /// The name pasted text goes by while it is shown; null while a sample
  /// or a project is (the tab is drawn only then).
  final String? pasted;
  final FieldVm<String> sample;

  /// Applies the sample's refine turn; null when it has none or it is
  /// applied.
  final VoidCallback? onRefine;

  /// The *Project* switch; disabled for a sample without a manifest.
  final FieldVm<bool> project;

  /// *Save to Studio*: keeps the project on screen among Studio's projects
  /// (docs/studio.md §7.9); null with the switch off.
  final VoidCallback? onSaveProject;

  /// The JSONL being pasted, and *Show* for it.
  final FieldVm<String?> draft;
  final VoidCallback? onShowDraft;

  /// What the last action did; null before the first one.
  final ViewResultVm? result;

  final FieldVm<LabWidth> width;
  final FieldVm<LabDensity> density;

  /// The page on the stage, and the project around it with the switch
  /// on.
  final ViewStageVm stage;
  final ValueChanged<ViewActionVm> onAction;
  final ValueChanged<String> onItem;
  final ValueChanged<int> onCrumb;
  final VoidCallback? onPageBack;

  final FieldVm<LabTab> tab;
  final List<ViewCheckVm> checks;

  /// How many checks are not passed: the dot on the Checks tab.
  final int problems;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    return Scaffold(
      backgroundColor: c.ground0,
      body: SafeArea(
        child: Column(
          crossAxisAlignment: .stretch,
          children: [
            Container(
              height: 56,
              decoration: BoxDecoration(
                color: c.ground1,
                border: Border(bottom: BorderSide(color: c.line1)),
              ),
              // The window's title bar, as on every page of its own: the
              // room for the window buttons, and the drag area.
              child: WindowBar(
                vm: window,
                padding: 16,
                child: Row(
                  spacing: 12,
                  children: [
                    SizedBox(
                      height: AppSizes.smallButton,
                      child: Button.quiet(
                        label: s.viewsBack,
                        onPressed: onBack,
                        size: .small,
                        fontSize: FontSizes.md,
                        inset: 12,
                      ),
                    ),
                    Expanded(
                      child: Text(
                        s.viewsLab,
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                    ),
                    ThemeSwitcher(vm: theme),
                  ],
                ),
              ),
            ),
            Expanded(
              child: Row(
                crossAxisAlignment: .stretch,
                children: [
                  SizedBox(
                    width: AppSizes.viewsLabSource,
                    child: _source(context),
                  ),
                  Expanded(child: _stage(context)),
                  SizedBox(
                    width: AppSizes.viewsLabFindings,
                    child: _findings(context),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _source(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final theme = Theme.of(context);
    Widget label(String text) => Text(
      text.toUpperCase(),
      style: boardText(
        size: FontSizes.xs,
        weight: .w600,
        color: c.text4,
        tracking: Trackings.smallLabel,
      ),
    );
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(right: BorderSide(color: c.line1)),
      ),
      child: ListView(
        padding: Insets.md,
        children: [
          label(s.viewsSample),
          Gaps.sm,
          PillTabs(
            tabs: [
              for (final name in samples) PillTabVm(id: name, label: name),
              if (pasted case final id?)
                PillTabVm(id: id, label: s.viewsPasted),
            ],
            selected: sample.value,
            onSelect: sample.onChanged,
            equal: true,
          ),
          Gaps.viewsLabGroup,
          Button.secondary(
            label: s.viewsRefine,
            onPressed: onRefine,
            expand: true,
            size: .compact,
            fontSize: FontSizes.md,
          ),
          Gaps.xs,
          SwitchRow(title: s.viewsProject, vm: project),
          if (onSaveProject case final save?) ...[
            Gaps.xs,
            Button.secondary(
              label: s.viewsSaveProject,
              onPressed: save,
              expand: true,
              size: .compact,
              fontSize: FontSizes.md,
            ),
          ],
          Gaps.viewsLabGroup,
          label(s.viewsPaste),
          Gaps.sm,
          TextFormField(
            initialValue: draft.value,
            minLines: 6,
            maxLines: 10,
            style: mono(size: FontSizes.sm, color: c.text1),
            decoration: const InputDecoration().applyDefaults(
              inputDecorationThemeFrom(
                theme.inputDecorationTheme,
                theme.colorScheme,
              ),
            ),
            onChanged: (v) => draft.onChanged(v.isEmpty ? null : v),
          ),
          Gaps.sm,
          Button.secondary(
            label: s.viewsShow,
            onPressed: onShowDraft,
            expand: true,
            size: .compact,
            fontSize: FontSizes.md,
          ),
          if (result case final done?) ...[
            Gaps.md,
            label(s.viewsResult),
            Gaps.caption,
            Text(
              done.text,
              style: boardText(size: FontSizes.md, color: c.text2),
            ),
          ],
        ],
      ),
    );
  }

  Widget _stage(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    return Column(
      crossAxisAlignment: .stretch,
      children: [
        Padding(
          padding: Insets.viewsLabBar,
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              PillTabs(
                tabs: [
                  for (final w in LabWidth.values)
                    PillTabVm(id: w.name, label: w.label),
                ],
                selected: width.value.name,
                onSelect: (id) => width.onChanged(LabWidth.values.byName(id)),
              ),
              PillTabs(
                label: s.viewsDensity,
                tabs: [
                  for (final d in LabDensity.values)
                    PillTabVm(id: d.name, label: d.label),
                ],
                selected: density.value.name,
                onSelect: (id) =>
                    density.onChanged(LabDensity.values.byName(id)),
              ),
            ],
          ),
        ),
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) {
              if (stage.opening) {
                return Center(
                  child: WyrmLoader(
                    size: .large,
                    label: s.viewsOpening,
                  ),
                );
              }
              final room = box.maxWidth - AppSpacing.xl;
              final frame = switch (width.value.frame) {
                final w? => w.clamp(0.0, room),
                null => room,
              };
              final d = density.value.at(frame);
              final surface = ViewSurface(
                // Another surface, another state: its controller starts
                // again.
                key: ValueKey(stage.surfaceId),
                surfaceId: stage.surfaceId,
                messages: stage.messages.unlockView,
                data: stage.data.unlockView,
                density: d,
                format: stage.format,
                onAction: onAction,
                busy: stage.busy,
              );
              return Align(
                alignment: .topCenter,
                child: Container(
                  width: frame,
                  margin: Insets.viewsLabFrame,
                  // One shape owns the fill, the radius and the border: the
                  // child is clipped to it and the border is drawn over the
                  // child. (A `BoxDecoration` border is drawn under the
                  // child, whose square corner then shows inside the curve.)
                  child: Material(
                    key: const ValueKey('view-frame'),
                    color: c.ground0,
                    clipBehavior: .antiAlias,
                    shape: RoundedRectangleBorder(
                      borderRadius: Radii.panel,
                      side: BorderSide(color: c.line2),
                    ),
                    child: switch (stage.shell) {
                      final vm? => ViewProjectShell(
                        vm: vm,
                        density: d,
                        onItem: onItem,
                        onCrumb: onCrumb,
                        onBack: onPageBack,
                        child: surface,
                      ),
                      null => surface,
                    },
                  ),
                ),
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _findings(BuildContext context) {
    final c = context.colors;
    final messages = stage.messages;
    final rows = stage.data.entries.toList()
      ..sort((a, b) => a.key.compareTo(b.key));
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(left: BorderSide(color: c.line1)),
      ),
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          Padding(
            padding: Insets.viewsLabTabs,
            child: PillTabs(
              tabs: [
                for (final t in LabTab.values)
                  PillTabVm(
                    id: t.name,
                    label: t.label,
                    dot: t == .checks && problems > 0 ? .bad : null,
                  ),
              ],
              selected: tab.value.name,
              onSelect: (id) => tab.onChanged(LabTab.values.byName(id)),
              equal: true,
            ),
          ),
          Expanded(
            child: switch (tab.value) {
              .a2ui => ListView.separated(
                padding: Insets.md,
                itemCount: messages.length,
                separatorBuilder: (_, _) => Gaps.viewsLabGroup,
                itemBuilder: (context, i) => SelectableText(
                  messages[i],
                  style: mono(size: FontSizes.xs, color: c.text2),
                ),
              ),
              .data => ListView.builder(
                padding: Insets.md,
                itemCount: rows.length,
                itemBuilder: (context, i) => Padding(
                  padding: Insets.viewsLabDataRow,
                  child: Column(
                    crossAxisAlignment: .start,
                    children: [
                      Text(
                        rows[i].key,
                        style: mono(size: FontSizes.xs, color: c.text4),
                      ),
                      Text(
                        '${rows[i].value}',
                        style: mono(color: c.text1),
                      ),
                    ],
                  ),
                ),
              ),
              .checks => ViewChecks(checks: checks),
            },
          ),
        ],
      ),
    );
  }
}
