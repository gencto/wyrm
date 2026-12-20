import 'dart:math' as math;

import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/app_icon.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/quality_mark.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/shades.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'flow_progress.dart';
import 'flow_step_mark.dart';
import 'flow_step_pill.dart';

/// What [FlowPipelineView] draws: the last run, the step whose block is
/// selected on the canvas and the repeat step that shows its instances.
final class FlowPipelineVm extends Equatable {
  const FlowPipelineVm({required this.run, this.selected, this.open});

  final FlowRunVm run;

  /// The id of the step whose block is selected on the canvas.
  final String? selected;

  /// The id of the repeat step that shows its instances.
  final String? open;

  @override
  List<Object?> get props => [run, selected, open];
}

/// What the flow editor page needs of its pipeline (ADR 0076, spec
/// flow-progress.md §3): the popup's content, whether it shows, and what
/// the button, the popup's close and its pills do.
final class FlowPipelineHostVm extends Equatable {
  const FlowPipelineHostVm({
    required this.pipeline,
    this.open = false,
    this.onOpen,
    this.onClose,
    this.onStep,
    this.onRow,
  });

  final FlowPipelineVm pipeline;

  /// The popup shows over the editor.
  final bool open;

  /// The pipeline button pressed: the popup opens.
  final VoidCallback? onOpen;

  /// The popup's ×, Escape or a click beside it: the popup closes.
  final VoidCallback? onClose;

  /// A pill of the popup picked, by its step's id.
  final ValueChanged<String>? onStep;

  /// A row of a repeated step's instances picked: its block opens as that
  /// row runs it.
  final ValueChanged<StepRowRef>? onRow;

  @override
  List<Object?> get props => [pipeline, open, onOpen != null, onRow != null];
}

/// The pipeline popup of the flow editor (ADR 0076, spec flow-progress.md
/// §3): a header with the pipeline, the run number, its state and time;
/// the steps as pills, one column per stage (titled when the stage has a
/// name), parallel steps stacked as lanes, joined like the jobs of a CI
/// run; a line that says what a click does. It is as wide as its steps
/// up to [AppSizes.flowPipelineWidth] and scrolls beyond.
class FlowPipelineView extends StatefulWidget {
  const FlowPipelineView({
    required this.vm,
    required this.onClose,
    this.onStep,
    this.onRow,
    super.key,
  });

  final FlowPipelineVm vm;

  /// The × of the header (and Escape, the barrier, in the page).
  final VoidCallback onClose;

  /// A pill picked, by its step's id: a repeat step opens or closes,
  /// another step selects its block and the page closes the popup.
  final ValueChanged<String>? onStep;

  /// A line of an open repeat step picked, by the step's id and the row.
  final ValueChanged<StepRowRef>? onRow;

  @override
  State<FlowPipelineView> createState() => _FlowPipelineViewState();
}

class _FlowPipelineViewState extends State<FlowPipelineView> {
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
    final graph = _Graph.of(vm.run, open: vm.open);
    // The steps, their padding and the popup's border on both sides.
    final natural =
        graph.width +
        Insets.flowPipeline.horizontal +
        2 * AppSizes.flowStepRule;
    return Semantics(
      container: true,
      label: S.current.flowPipelineOpen,
      child: Material(
        type: .transparency,
        child: Container(
          width: math.max(natural, AppSizes.flowPipelineMin),
          decoration: BoxDecoration(
            color: c.ground1,
            borderRadius: Radii.panel,
            border: .all(color: c.line2),
            boxShadow: const [
              BoxShadow(
                color: Shades.dialogShadow,
                offset: Offset(0, AppSpacing.lg),
                blurRadius: AppSizes.flowPipelineShadow,
              ),
            ],
          ),
          clipBehavior: .antiAlias,
          child: Column(
            mainAxisSize: .min,
            crossAxisAlignment: .stretch,
            children: [
              _header(c, vm.run),
              Divider(height: AppSizes.flowStepRule, color: c.line1),
              Flexible(child: _steps(c, vm, graph)),
              Divider(height: AppSizes.flowStepRule, color: c.line1),
              Padding(
                padding: Insets.flowPipelineFoot,
                child: Text(
                  S.current.flowPipelineHint,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _header(AppColors c, FlowRunVm run) {
    final look = run.state.look;
    return SizedBox(
      height: AppSizes.flowPipelineHeader,
      child: Padding(
        padding: Insets.flowPipelineHead,
        child: Row(
          spacing: AppSpacing.sm,
          children: [
            Expanded(
              child: Row(
                spacing: AppSpacing.sm,
                children: [
                  Flexible(
                    child: Text.rich(
                      TextSpan(
                        children: [
                          TextSpan(
                            text: '${S.current.flowPipeline} ',
                            style: TextStyle(
                              fontSize: FontSizes.md,
                              color: c.text4,
                            ),
                          ),
                          TextSpan(
                            text: run.pipeline,
                            style: mono(
                              weight: .w600,
                              color: c.text1,
                            ),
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
                      style: TextStyle(fontSize: FontSizes.md, color: c.text2),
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
                          fontSize: FontSizes.md,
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
                      style: mono(color: c.text3),
                    ),
                ],
              ),
            ),
            IconButton(
              tooltip: S.current.closeLabel,
              onPressed: widget.onClose,
              icon: AppIconView(
                AppIcon.uiClose,
                size: IconSizes.lg,
                color: c.text3,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _steps(AppColors c, FlowPipelineVm vm, _Graph g) {
    final stages = g.stages;
    final pick = widget.onStep;
    final drawn = SizedBox(
      width: g.width,
      height: g.height,
      child: Stack(
        clipBehavior: .none,
        children: [
          Positioned.fill(
            child: CustomPaint(
              painter: _Wires(lefts: g.lefts, mids: g.mids, color: c.line3),
            ),
          ),
          for (var i = 0; i < stages.length; i++)
            if (g.titles[i] case final t?)
              Positioned(
                left: g.lefts[i],
                top: 0,
                width: AppSizes.flowStepPill,
                height: AppSizes.flowStageTitle,
                child: Text(
                  t,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: TextStyle(
                    fontSize: FontSizes.xs,
                    fontWeight: .w600,
                    color: c.text3,
                  ),
                ),
              ),
          for (var i = 0; i < stages.length; i++)
            for (var j = 0; j < stages[i].length; j++)
              Positioned(
                left: g.lefts[i],
                top: g.tops[i][j],
                child: FlowStepPill(
                  vm: stages[i][j],
                  selected: stages[i][j].id == vm.selected,
                  open: stages[i][j].id == vm.open,
                  onTap: pick == null ? null : () => pick(stages[i][j].id),
                  onRow: switch (widget.onRow) {
                    final row? => (n) => row(StepRowRef(stages[i][j].id, n)),
                    null => null,
                  },
                ),
              ),
        ],
      ),
    );
    // A scrollbar shows, and stays, only where the steps do not fit. Both
    // sit on the edges of the popup's view: the sideways one listens to
    // the inner scroll view (depth 1), so it is not scrolled away.
    return LayoutBuilder(
      builder: (context, box) => Scrollbar(
        controller: _across,
        thumbVisibility:
            g.width + Insets.flowPipeline.horizontal > box.maxWidth,
        notificationPredicate: (n) => n.depth == 1,
        child: Scrollbar(
          controller: _down,
          thumbVisibility:
              g.height + Insets.flowPipeline.vertical > box.maxHeight,
          child: SingleChildScrollView(
            controller: _down,
            child: SingleChildScrollView(
              controller: _across,
              scrollDirection: .horizontal,
              padding: Insets.flowPipeline,
              child: drawn,
            ),
          ),
        ),
      ),
    );
  }
}

/// Where the steps go: the columns (stages) with their titles, the top of
/// every pill and the middle of its head, where the wires meet it.
final class _Graph {
  const _Graph({
    required this.stages,
    required this.titles,
    required this.lefts,
    required this.tops,
    required this.mids,
    required this.width,
    required this.height,
  });

  factory _Graph.of(FlowRunVm run, {String? open}) {
    final stages = run.stages;
    final titles = run.stageTitles;
    final head = titles.any((t) => t != null)
        ? AppSizes.flowStageTitle + AppSpacing.flowStageTitle
        : 0.0;
    final heights = [
      for (final col in stages)
        [for (final s in col) FlowStepPill.heightOf(s, open: s.id == open)],
    ];
    final lefts = [
      for (var i = 0; i < stages.length; i++)
        i * (AppSizes.flowStepPill + AppSpacing.flowStage),
    ];
    final tops = [
      for (final col in heights)
        [
          for (var j = 0; j < col.length; j++)
            head +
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
    final height = [
      for (var i = 0; i < stages.length; i++)
        if (stages[i].isNotEmpty) tops[i].last + heights[i].last,
    ].fold<double>(0, math.max);
    return _Graph(
      stages: stages,
      titles: titles,
      lefts: lefts,
      tops: tops,
      mids: mids,
      width: stages.isEmpty
          ? 0
          : stages.length * AppSizes.flowStepPill +
                (stages.length - 1) * AppSpacing.flowStage,
      height: height,
    );
  }

  final List<List<FlowStepVm>> stages;
  final List<String?> titles;
  final List<double> lefts;
  final List<List<double>> tops;
  final List<List<double>> mids;
  final double width;
  final double height;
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
      final path = Path()
        ..moveTo(bus, ys.reduce(math.min))
        ..lineTo(bus, ys.reduce(math.max));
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
