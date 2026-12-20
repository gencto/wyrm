import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/action_row.dart';
import '../buttons/button.dart';
import '../buttons/segmented_tabs.dart';
import '../containers/fact_grid.dart';
import '../containers/section_label.dart';
import '../forms/param_form.dart';
import '../indicators/access_meter.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/check_list.dart';
import '../indicators/level_badge.dart';
import '../indicators/progress_list.dart';
import '../indicators/quality_mark.dart';
import '../indicators/status_pill.dart';
import '../indicators/step_list.dart';
import '../indicators/tag_chip.dart';
import '../inputs/switch_row.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import '../trees/tree_row.dart';

/// The design system as one page (boards *Design system* and *Icons*): every
/// token and part of `ui`, drawn with the canvas's own sample data. Dev
/// builds only; the golden tests draw the same sections.
class GalleryPage extends StatelessWidget {
  const GalleryPage({super.key});

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('Design gallery')),
    body: SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(24, 24, 24, 64),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1200),
          child: const Column(
            crossAxisAlignment: .stretch,
            spacing: 48,
            children: [
              GallerySection(
                number: '02',
                title: 'A cool graphite ground, one warm accent',
                child: ColorSwatches(),
              ),
              GallerySection(
                number: '03',
                title: 'Plex for reading, Mono for anything a machine reads',
                child: TypeScale(),
              ),
              GallerySection(
                number: '05',
                title: 'The same words the broker uses',
                child: StatusLanguage(),
              ),
              GallerySection(
                number: '06',
                title: 'The kit the screens are built from',
                child: ComponentKit(),
              ),
              GallerySection(
                number: 'Icons',
                title: '24 px grid, 1.8 px stroke, round caps',
                child: IconGrid(),
              ),
            ],
          ),
        ),
      ),
    ),
  );
}

/// A numbered section of the gallery.
class GallerySection extends StatelessWidget {
  const GallerySection({
    required this.number,
    required this.title,
    required this.child,
    super.key,
  });

  final String number;
  final String title;
  final Widget child;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: .stretch,
    spacing: 8,
    children: [
      Text(number, style: mono(color: context.colors.text4)),
      Text(
        title,
        style: const TextStyle(
          fontSize: FontSizes.headline,
          fontWeight: .w600,
        ),
      ),
      const SizedBox(height: 14),
      child,
    ],
  );
}

/// A panel of the gallery (radius 12, ground/1 on line/1).
class _Panel extends StatelessWidget {
  const _Panel({required this.title, required this.child});

  final String title;
  final Widget child;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.all(20),
    decoration: BoxDecoration(
      color: context.colors.ground1,
      border: .all(color: context.colors.line1),
      borderRadius: Radii.panel,
    ),
    child: Column(
      crossAxisAlignment: .stretch,
      spacing: 14,
      children: [
        Text(
          title,
          style: TextStyle(
            fontSize: FontSizes.lg,
            fontWeight: .w600,
            color: context.colors.text2,
          ),
        ),
        child,
      ],
    ),
  );
}

/// Board *Design system* §02.
class ColorSwatches extends StatelessWidget {
  const ColorSwatches({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final groups = <String, List<_Swatch>>{
      'Ground': [
        _Swatch('ground/0', c.ground0, 'App background, workspace'),
        _Swatch('ground/1', c.ground1, 'Panels: tree, inspector'),
        _Swatch('ground/2', c.ground2, 'Cards, flow blocks'),
        _Swatch('ground/3', c.ground3, 'Inputs, hover, selected row'),
        _Swatch('ground/4', c.ground4, 'Chips, active rail item'),
        _Swatch('line/1', c.line1, 'Panel borders, dividers'),
        _Swatch('line/2', c.line2, 'Input borders'),
        _Swatch('line/3', c.line3, 'Secondary button border'),
      ],
      'Text': [
        _Swatch('text/1', c.text1, 'Primary text, values'),
        _Swatch('text/2', c.text2, 'Body in tables'),
        _Swatch('text/3', c.text3, 'Secondary, labels'),
        _Swatch('text/4', c.text4, 'Captions, keys'),
      ],
      'Accent': [
        _Swatch('ember', c.ember, 'Primary action, selection, staged'),
        _Swatch('ember/soft', c.emberSoft, 'Staged text, hover links'),
        _Swatch('ember/new', c.emberNew, 'New value in a diff'),
        _Swatch('ember/tint', c.emberTint, 'Selected tree row, OUT tag'),
      ],
      'State': [
        _Swatch('good', c.good, 'Good quality, connected, wires'),
        _Swatch('good/tint', c.goodTint, 'Good chip ground'),
        _Swatch('uncertain', c.warn, 'Uncertain, connecting, quarantine'),
        _Swatch('uncertain/tint', c.warnTint, 'Uncertain chip ground'),
        _Swatch('bad', c.bad, 'Bad, failed, invalid field'),
        _Swatch('bad/tint', c.badTint, 'Bad chip and notice ground'),
      ],
    };
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 16,
      children: [
        for (final MapEntry(:key, :value) in groups.entries) ...[
          Text(key, style: const TextStyle(fontWeight: .w600)),
          Wrap(
            spacing: 10,
            runSpacing: 10,
            children: value,
          ),
        ],
      ],
    );
  }
}

class _Swatch extends StatelessWidget {
  const _Swatch(this.name, this.color, this.use);

  final String name;
  final Color color;
  final String use;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final rgb = color.toARGB32() & 0xFFFFFF;
    final hex = '#${rgb.toRadixString(16).padLeft(6, '0').toUpperCase()}';
    return Container(
      width: 162,
      decoration: BoxDecoration(
        color: c.ground1,
        border: .all(color: c.line1),
        borderRadius: Radii.card,
      ),
      clipBehavior: .antiAlias,
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          Container(height: 64, color: color),
          Padding(
            padding: const EdgeInsets.all(10),
            child: Column(
              crossAxisAlignment: .start,
              spacing: 2,
              children: [
                Text(
                  name,
                  style: TextStyle(fontSize: FontSizes.sm, color: c.text1),
                ),
                Text(
                  hex,
                  style: mono(size: FontSizes.sm, color: c.text4),
                ),
                Text(
                  use,
                  style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// Board *Design system* §03.
class TypeScale extends StatelessWidget {
  const TypeScale({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = Theme.of(context).textTheme;
    final rows = <_TypeRow>[
      _TypeRow(
        'display',
        Text('WYRM Studio', style: wordmark(size: FontSizes.display)),
        'Unbounded 700 · 32',
      ),
      _TypeRow(
        'title/page',
        Text('Links on plant', style: t.headlineSmall),
        'Plex Sans 600 · 26/1.2',
      ),
      _TypeRow(
        'title/panel',
        Text('3 staged changes', style: t.titleLarge),
        'Plex Sans 600 · 20/1.3',
      ),
      _TypeRow(
        'body',
        Text(
          'Values update live. Nothing is written until you apply.',
          style: t.bodyLarge,
        ),
        'Plex Sans 400 · 14/1.5',
      ),
      _TypeRow(
        'label',
        Text('REGISTER', style: t.labelMedium?.copyWith(color: c.text1)),
        'Plex Sans 600 · 12 · caps +6%',
      ),
      _TypeRow(
        'mono/key',
        Text('wy/plant/downstream/modbus/tcp-boiler/plc1', style: mono()),
        'Plex Mono 400 · 13/1.5',
      ),
      _TypeRow(
        'mono/value',
        Text('64.1 °C', style: mono(size: FontSizes.figure)),
        'Plex Mono 400 · 22 · inspector value',
      ),
    ];
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.ground1,
        border: .all(color: c.line1),
        borderRadius: Radii.panel,
      ),
      child: Column(
        children: [
          ...rows,
        ],
      ),
    );
  }
}

/// One row of the type scale: the style's [name], a [sample] in it and its
/// [spec].
class _TypeRow extends StatelessWidget {
  const _TypeRow(this.name, this.sample, this.spec);

  final String name;
  final Widget sample;
  final String spec;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: 20,
        vertical: 14,
      ),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: c.line1)),
      ),
      child: Row(
        children: [
          SizedBox(
            width: 160,
            child: Text(
              name,
              style: TextStyle(
                fontSize: FontSizes.sm,
                color: c.text4,
              ),
            ),
          ),
          Expanded(child: sample),
          Text(
            spec,
            style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
          ),
        ],
      ),
    );
  }
}

/// Board *Design system* §05.
class StatusLanguage extends StatelessWidget {
  const StatusLanguage({super.key});

  @override
  Widget build(BuildContext context) => const Wrap(
    spacing: 16,
    runSpacing: 16,
    children: [
      SizedBox(
        width: AppSizes.galleryTile,
        child: _Panel(
          title: 'Value quality',
          child: Column(
            crossAxisAlignment: .start,
            spacing: 14,
            children: [
              Wrap(
                spacing: 10,
                runSpacing: 10,
                children: [
                  StatusPill(
                    vm: StatusPillVm(label: 'good', tone: .good),
                  ),
                  StatusPill(
                    vm: StatusPillVm(
                      label: 'uncertain',
                      tone: .warn,
                      mark: .ring,
                    ),
                  ),
                  StatusPill(
                    vm: StatusPillVm(label: 'bad', tone: .bad, mark: .cross),
                  ),
                  StatusPill(
                    vm: StatusPillVm(
                      label: 'stale',
                      tone: .neutral,
                      mark: .dashed,
                    ),
                  ),
                ],
              ),
              SectionLabel('Edit state'),
              Wrap(
                spacing: 16,
                children: [
                  QualityMark(
                    vm: QualityMarkVm(label: 'staged · was 1 s', tone: .ember),
                  ),
                  QualityMark(
                    vm: QualityMarkVm(
                      label: 'not applied',
                      tone: .neutral,
                      mark: .ring,
                    ),
                  ),
                  QualityMark(
                    vm: QualityMarkVm(
                      label: 'read back',
                      tone: .good,
                      mark: .check,
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
      SizedBox(
        width: AppSizes.galleryTile,
        child: _Panel(
          title: 'Connection, device and point state',
          child: Column(
            crossAxisAlignment: .start,
            spacing: 14,
            children: [
              Wrap(
                spacing: 24,
                runSpacing: 10,
                children: [
                  QualityMark(
                    vm: QualityMarkVm(
                      label: 'New',
                      tone: .neutral,
                      mark: .ring,
                    ),
                  ),
                  QualityMark(
                    vm: QualityMarkVm(
                      label: 'Connecting',
                      tone: .warn,
                      mark: .ring,
                    ),
                  ),
                  QualityMark(
                    vm: QualityMarkVm(label: 'Connected', tone: .good),
                  ),
                  QualityMark(
                    vm: QualityMarkVm(label: 'Stopped', tone: .neutral),
                  ),
                  QualityMark(
                    vm: QualityMarkVm(label: 'Failed', tone: .bad),
                  ),
                  QualityMark(
                    vm: QualityMarkVm(
                      label: 'StoppedByParent',
                      tone: .neutral,
                      mark: .ring,
                    ),
                  ),
                ],
              ),
              SectionLabel('Run mode'),
              Wrap(
                spacing: 8,
                children: [
                  TagChip(vm: TagChipVm(label: 'Embedded')),
                  TagChip(vm: TagChipVm(label: 'WASM')),
                  TagChip(vm: TagChipVm(label: 'Process')),
                  TagChip(vm: TagChipVm(label: 'External')),
                ],
              ),
            ],
          ),
        ),
      ),
      SizedBox(
        width: AppSizes.galleryTile,
        child: _Panel(
          title: 'Access level',
          child: AccessMeter(level: AccessLevel.write),
        ),
      ),
    ],
  );
}

/// Board *Design system* §06.
class ComponentKit extends StatelessWidget {
  const ComponentKit({super.key});

  @override
  Widget build(BuildContext context) {
    void none(Object? _) {}
    return Wrap(
      spacing: 16,
      runSpacing: 16,
      children: [
        SizedBox(
          width: AppSizes.galleryTile,
          child: _Panel(
            title: 'Buttons',
            child: Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                Button.primary(label: 'Primary', onPressed: () {}),
                Button.secondary(label: 'Secondary', onPressed: () {}),
                Button.quiet(label: 'Quiet', onPressed: () {}),
                Button.danger(label: 'Remove', onPressed: () {}),
                Button.secondary(
                  label: '',
                  icon: AppIcon.uiAdd,
                  onPressed: () {},
                ),
                const Button.secondary(
                  label: 'Stop',
                  onPressed: null,
                  disabledReason: 'done on the device',
                ),
              ],
            ),
          ),
        ),
        SizedBox(
          width: AppSizes.galleryTile,
          child: _Panel(
            title: 'Fields',
            child: ParamForm(
              columns: 2,
              fields: [
                ParamFieldVm(
                  id: _DemoField.text.name,
                  label: 'Text',
                  kind: .text,
                  value: const TextValue('Return temp'),
                  onChanged: none,
                ),
                ParamFieldVm(
                  id: _DemoField.num.name,
                  label: 'Number with unit',
                  kind: .number,
                  value: const NumberValue(1500),
                  unit: 'ms',
                  onChanged: none,
                ),
                ParamFieldVm(
                  id: _DemoField.choice.name,
                  label: 'Choice',
                  kind: .choice,
                  value: const TextValue('float32'),
                  choices: const ['float32', 'uint16', 'bool'],
                  onChanged: none,
                ),
                ParamFieldVm(
                  id: _DemoField.addr.name,
                  label: 'Address',
                  kind: .number,
                  error: 'out of range',
                  onChanged: none,
                ),
                ParamFieldVm(
                  id: _DemoField.secret.name,
                  label: 'Secret',
                  kind: .secret,
                  description: 'sealed, never shown again',
                  onChanged: none,
                ),
                ParamFieldVm(
                  id: _DemoField.zip.name,
                  label: 'Package',
                  kind: .file,
                  hint: 'Choose a .zip',
                  onChanged: none,
                ),
              ],
            ),
          ),
        ),
        SizedBox(
          width: AppSizes.galleryTile,
          child: _Panel(
            title: 'Toggles and choices',
            child: Column(
              crossAxisAlignment: .stretch,
              spacing: 12,
              children: [
                SwitchRow(
                  title: 'Hold unknown connections',
                  description: 'New devices wait in Quarantine',
                  keyName: 'sys/enable_quarantine',
                  vm: FieldVm(value: true, onChanged: none),
                ),
                SwitchRow(
                  title: 'Allow all links',
                  keyName: 'sys/allow_all_links',
                  vm: FieldVm(value: false, onChanged: none),
                ),
                SegmentedTabs(
                  tabs: const [
                    TabItemVm(id: _DemoTab.points, label: 'Points', count: '9'),
                    TabItemVm(id: _DemoTab.params, label: 'Parameters'),
                    TabItemVm(id: _DemoTab.history, label: 'History'),
                  ],
                  selected: _DemoTab.points,
                  onSelect: none,
                ),
              ],
            ),
          ),
        ),
        SizedBox(
          width: AppSizes.galleryTile,
          child: _Panel(
            title: 'Tree rows',
            child: Column(
              spacing: 6,
              children: [
                TreeRow(
                  vm: TreeRowVm(
                    id: _DemoNode.modbus.name,
                    name: 'modbus',
                    depth: 0,
                    icon: AppIcon.nodeLink,
                    hasChildren: true,
                    expanded: true,
                    mode: .process,
                    state: .connected,
                  ),
                ),
                TreeRow(
                  vm: TreeRowVm(
                    id: _DemoNode.plc1.name,
                    name: 'plc1',
                    depth: 1,
                    icon: AppIcon.nodeDevice,
                    hasChildren: true,
                    selected: true,
                    count: 9,
                  ),
                ),
                TreeRow(
                  vm: TreeRowVm(
                    id: _DemoNode.plc2.name,
                    name: 'plc2',
                    depth: 1,
                    icon: AppIcon.nodeDevice,
                    hasChildren: true,
                    staged: true,
                    count: 14,
                  ),
                ),
                TreeRow(
                  vm: TreeRowVm(
                    id: _DemoNode.boilerGuard.name,
                    name: 'boiler-guard',
                    depth: 0,
                    icon: AppIcon.nodeFlow,
                    draft: true,
                  ),
                  onTap: none,
                ),
              ],
            ),
          ),
        ),
        SizedBox(
          width: AppSizes.galleryTile,
          child: _Panel(
            title: 'Actions and facts',
            child: Column(
              crossAxisAlignment: .stretch,
              spacing: 12,
              children: [
                const FactGrid(
                  facts: [
                    FactVm(label: 'Driver', value: 'modbus', mono: true),
                    FactVm(label: 'Mode', value: 'Process'),
                    FactVm(label: 'Version', value: '0.1.0', mono: true),
                  ],
                ),
                ActionRow(
                  vm: const ActionRowVm(
                    id: _DemoAct.start,
                    title: 'Start',
                    icon: AppIcon.actionPlay,
                    description: 'Run the link again',
                    code: 'start',
                  ),
                  onTap: none,
                ),
                ActionRow(
                  vm: const ActionRowVm(
                    id: _DemoAct.remove,
                    title: 'Remove',
                    icon: AppIcon.actionTrash,
                    description: 'Its id is retired',
                    code: 'remove',
                    tone: .bad,
                  ),
                  onTap: none,
                ),
                ActionRow(
                  vm: const ActionRowVm(
                    id: _DemoAct.upgrade,
                    title: 'Upgrade',
                    icon: AppIcon.actionUp,
                    code: 'install_repo',
                    disabledReason: 'needs config on sys',
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(
          width: AppSizes.galleryTile,
          child: _Panel(
            title: 'Change card and notices',
            child: Column(
              crossAxisAlignment: .stretch,
              spacing: 12,
              children: [
                Notice(
                  vm: NoticeVm(
                    message:
                        'bacnet stopped: fuel limit reached on start. The '
                        'component was stopped; the broker keeps running.',
                    tone: .bad,
                  ),
                ),
                Notice(
                  vm: NoticeVm(
                    message: '2 changes applied and read back.',
                    detail: 'sys/audit/modbus',
                    tone: .good,
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(
          width: AppSizes.galleryTile,
          child: _Panel(
            title: 'Steps, progress and checks',
            child: Column(
              crossAxisAlignment: .stretch,
              spacing: 16,
              children: [
                StepList(
                  steps: ['Choose', 'Where it runs', 'Install'],
                  current: 2,
                ),
                ProgressList(
                  rows: [
                    ProgressRowVm(label: 'Download', state: .done),
                    ProgressRowVm(
                      label: 'Check',
                      state: .now,
                      detail: 'wyrm-link.json',
                    ),
                    ProgressRowVm(label: 'Start', state: .waiting),
                  ],
                ),
                CheckList(
                  rows: [
                    CheckRowVm(
                      title: 'Manifest',
                      result: .ok,
                      detail: 'wyrm_link 1',
                    ),
                    CheckRowVm(
                      title: 'Binary for this host',
                      result: .failed,
                      detail: 'no linux-aarch64 asset',
                    ),
                    CheckRowVm(title: 'Signature', result: .skipped),
                  ],
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

/// Board *Icons*: every icon of `ui/assets/svg/icons` with its name.
class IconGrid extends StatelessWidget {
  const IconGrid({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Wrap(
      spacing: 10,
      runSpacing: 10,
      children: [
        for (final n in AppIcon.canvas)
          Container(
            width: 132,
            height: 84,
            decoration: BoxDecoration(
              color: c.ground1,
              border: .all(color: c.line1),
              borderRadius: Radii.card,
            ),
            child: Column(
              mainAxisAlignment: .center,
              spacing: 10,
              children: [
                AppIconView(n, size: IconSizes.xxl, color: c.text1),
                // A long name (a block's sign) stays on one line, smaller.
                Padding(
                  padding: const .symmetric(horizontal: AppSpacing.sm),
                  child: FittedBox(
                    fit: .scaleDown,
                    child: Text(
                      n.asset ?? '',
                      style: mono(size: FontSizes.xs, color: c.text3),
                    ),
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}

/// The tabs of the gallery's tab bar.
enum _DemoTab { points, params, history }

/// The fields of the gallery's form.
enum _DemoField { text, num, choice, addr, secret, zip }

/// The nodes of the gallery's tree rows.
enum _DemoNode { modbus, plc1, plc2, boilerGuard }

/// The actions of the gallery's action rows.
enum _DemoAct { start, remove, upgrade }
