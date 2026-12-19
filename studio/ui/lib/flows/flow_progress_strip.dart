import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/quality_mark.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'flow_progress.dart';
import 'flow_step_bar.dart';
import 'flow_step_mark.dart';
import 'flow_step_pill.dart';

/// What [FlowProgressStrip] draws: the run, whether it is folded to its
/// header, the step whose block is selected and the repeat step that shows
/// its instances.
final class FlowProgressVm extends Equatable {
  const FlowProgressVm({
    required this.run,
    this.collapsed = false,
    this.selected,
    this.open,
  });

  final FlowRunVm run;

  /// Only the header shows, with the run as a bar.
  final bool collapsed;

  /// The id of the step whose block is selected on the canvas.
  final String? selected;

  /// The id of the repeat step that shows its instances.
  final String? open;

  @override
  List<Object?> get props => [run, collapsed, selected, open];
}

/// The progress strip of the flow editor, above the canvas (ADR 0076,
/// spec flow-progress.md §2): a header with the pipeline, the run number,
/// its state and time, and Cancel; under it the steps as pills, one column
/// per stage, parallel steps stacked as lanes, joined like the jobs of a
/// CI run. It scrolls sideways when the steps are wider than the canvas.
class FlowProgressStrip extends StatefulWidget {
  const FlowProgressStrip({
    required this.vm,
    this.onStep,
    this.onToggle,
    this.onCancel,
    super.key,
  });

  final FlowProgressVm vm;

  /// A pill picked, by its step's id: selects the step's block (and opens
  /// or closes a repeat step).
  final ValueChanged<String>? onStep;

  /// Folds the strip to its header, or opens it.
  final VoidCallback? onToggle;

  /// Cancels the run (`~act/cancel`); called only while it runs.
  final VoidCallback? onCancel;

  @override
  State<FlowProgressStrip> createState() => _FlowProgressStripState();
}

class _FlowProgressStripState extends State<FlowProgressStrip> {
  final _across = ScrollController();
  final _down = ScrollController();

  @override
  void dispose() {
    _across.dispose();
    _down.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.ground1,
        border: Border(bottom: BorderSide(color: c.line1)),
      ),
      child: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .stretch,
        children: [
          _header(c, vm),
          if (!vm.collapsed && vm.run.steps.isNotEmpty) _graph(vm),
        ],
      ),
    );
  }

  Widget _header(AppColors c, FlowProgressVm vm) {
    final run = vm.run;
    final look = run.state.look;
    final cancelOff = run.cancellable ? null : S.current.flowCancelRunOff;
    return SizedBox(
      height: AppSizes.flowStripHeader,
      child: Padding(
        padding: Insets.flowStripHead,
        child: Row(
          spacing: AppSpacing.sm,
          children: [
            // What is left of the line stays at its end, so Cancel keeps
            // to the right edge.
            Expanded(
              child: Row(
                spacing: AppSpacing.sm,
                children: [
                  Tooltip(
                    message: vm.collapsed
                        ? S.current.flowStripShow
                        : S.current.flowStripHide,
                    child: InkWell(
                      onTap: widget.onToggle,
                      borderRadius: Radii.segment,
                      child: Padding(
                        padding: Insets.flowBlockRowAction,
                        child: AppIconView(
                          vm.collapsed
                              ? AppIcon.uiChevronRight
                              : AppIcon.uiChevronDown,
                          size: AppSizes.flowStripChevron,
                          color: c.text3,
                        ),
                      ),
                    ),
                  ),
                  Flexible(
                    child: Text.rich(
                      TextSpan(
                        children: [
                          TextSpan(
                            text: '${S.current.flowPipeline} ',
                            style: TextStyle(
                              fontSize: FontSizes.sm,
                              color: c.text4,
                            ),
                          ),
                          TextSpan(
                            text: run.pipeline,
                            style: mono(weight: .w600, color: c.text1),
                          ),
                        ],
                      ),
                      maxLines: 1,
                      overflow: .ellipsis,
                    ),
                  ),
                  if (run.number case final n?)
                    Text(
                      S.current.flowRunNumber(n),
                      maxLines: 1,
                      style: TextStyle(fontSize: FontSizes.sm, color: c.text2),
                    ),
                  Row(
                    mainAxisSize: .min,
                    spacing: AppSpacing.flowRowParts,
                    children: [
                      FlowStepMark(state: look),
                      Text(
                        run.state.label,
                        maxLines: 1,
                        style: TextStyle(
                          fontSize: FontSizes.sm,
                          fontWeight: .w500,
                          color: toneColor(c, look.tone),
                        ),
                      ),
                    ],
                  ),
                  if (run.elapsed case final e?)
                    Text(
                      Formats.stepTime(e),
                      maxLines: 1,
                      style: mono(size: FontSizes.sm, color: c.text3),
                    ),
                  if (vm.collapsed && run.steps.isNotEmpty)
                    Flexible(
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(
                          maxWidth: AppSizes.flowStripBar,
                        ),
                        child: FlowStepBar(run: run, line: false),
                      ),
                    ),
                ],
              ),
            ),
            SizedBox(
              height: ButtonSize.small.height,
              child: Button.secondary(
                label: S.current.flowCancelRun,
                size: ButtonSize.small,
                fontSize: FontSizes.sm,
                disabledReason: cancelOff,
                onPressed: cancelOff == null ? widget.onCancel : null,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _graph(FlowProgressVm vm) {
    final stages = vm.run.stages;
    final heights = [
      for (final col in stages)
        [
          for (final s in col) FlowStepPill.heightOf(s, open: s.id == vm.open),
        ],
    ];
    double left(int i) => i * (AppSizes.flowStepPill + AppSpacing.flowStage);
    final tops = [
      for (final col in heights)
        [
          for (var j = 0; j < col.length; j++)
            col.take(j).fold<double>(0, (a, h) => a + h) +
                j * AppSpacing.flowLane,
        ],
    ];
    final mids = [
      for (var i = 0; i < stages.length; i++)
        [
          for (var j = 0; j < stages[i].length; j++)
            tops[i][j] + FlowStepPill.headHeightOf(stages[i][j]) / 2,
        ],
    ];
    final width = left(stages.length) - AppSpacing.flowStage;
    final height = [
      for (var i = 0; i < stages.length; i++)
        if (stages[i].isNotEmpty) tops[i].last + heights[i].last,
    ].fold<double>(0, (a, h) => h > a ? h : a);
    final c = context.colors;
    final graph = SizedBox(
      width: width,
      height: height,
      child: Stack(
        clipBehavior: .none,
        children: [
          Positioned.fill(
            child: CustomPaint(
              painter: _Wires(
                lefts: [for (var i = 0; i < stages.length; i++) left(i)],
                mids: mids,
                color: c.line3,
              ),
            ),
          ),
          for (var i = 0; i < stages.length; i++)
            for (var j = 0; j < stages[i].length; j++)
              Positioned(
                left: left(i),
                top: tops[i][j],
                child: FlowStepPill(
                  vm: stages[i][j],
                  selected: stages[i][j].id == vm.selected,
                  open: stages[i][j].id == vm.open,
                  onTap: switch (widget.onStep) {
                    final pick? => () => pick(stages[i][j].id),
                    null => null,
                  },
                ),
              ),
        ],
      ),
    );
    return ConstrainedBox(
      constraints: const BoxConstraints(maxHeight: AppSizes.flowStripMaxHeight),
      child: Scrollbar(
        controller: _down,
        thumbVisibility: true,
        child: SingleChildScrollView(
          controller: _down,
          child: Scrollbar(
            controller: _across,
            thumbVisibility: true,
            child: SingleChildScrollView(
              controller: _across,
              scrollDirection: .horizontal,
              padding: Insets.flowStrip,
              child: graph,
            ),
          ),
        ),
      ),
    );
  }
}

/// The lines between stages: from the middle of each step's head to a
/// line halfway to the next stage, along it, and into each step of the
/// next stage.
class _Wires extends CustomPainter {
  _Wires({required this.lefts, required this.mids, required this.color});

  /// The left edge of each stage, and the middle of each of its steps.
  final List<double> lefts;
  final List<List<double>> mids;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = .stroke
      ..strokeWidth = AppSizes.flowStepWire
      ..strokeCap = .round;
    for (var i = 0; i + 1 < lefts.length; i++) {
      final from = mids[i];
      final to = mids[i + 1];
      if (from.isEmpty || to.isEmpty) {
        continue;
      }
      final out = lefts[i] + AppSizes.flowStepPill;
      final into = lefts[i + 1];
      final bus = (out + into) / 2;
      final ys = [...from, ...to];
      final top = ys.reduce((a, b) => a < b ? a : b);
      final bottom = ys.reduce((a, b) => a > b ? a : b);
      final path = Path()
        ..moveTo(bus, top)
        ..lineTo(bus, bottom);
      for (final y in from) {
        path
          ..moveTo(out, y)
          ..lineTo(bus, y);
      }
      for (final y in to) {
        path
          ..moveTo(bus, y)
          ..lineTo(into, y);
      }
      canvas.drawPath(path, paint);
    }
  }

  @override
  bool shouldRepaint(_Wires old) =>
      old.color != color || old.lefts != lefts || old.mids != mids;
}
