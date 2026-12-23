import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/button.dart';
import '../containers/command_card.dart';
import '../containers/section_label.dart';
import '../indicators/app_icon_view.dart';
import '../indicators/key_text.dart';
import '../inputs/switch_row.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';
import '../overlays/confirm_dialog.dart';
import '../overlays/panel_dialog.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// How a call of a client ended.
enum McpAnswer {
  answered,
  locked,
  loggedOut,
  notAllowed,
  notFound,
  tooBig,
  stale,
  invalid,
  busy,
  failed;

  String get text => switch (this) {
    answered => S.current.mcpAnswered,
    locked => S.current.mcpRefusedLocked,
    loggedOut => S.current.mcpRefusedLoggedOut,
    notAllowed => S.current.mcpRefusedNotAllowed,
    notFound => S.current.mcpRefusedNotFound,
    tooBig => S.current.mcpRefusedTooBig,
    stale => S.current.mcpRefusedStale,
    invalid => S.current.mcpRefusedInvalid,
    busy => S.current.mcpRefusedBusy,
    failed => S.current.mcpRefusedFailed,
  };
}

/// One call of a client: the [tool] by its name on the wire, the [project]
/// it named, how it ended.
final class McpCallVm extends Equatable {
  const McpCallVm({
    required this.tool,
    required this.at,
    required this.answer,
    this.project = '',
  });

  final String tool;
  final DateTime at;
  final McpAnswer answer;
  final String project;

  @override
  List<Object?> get props => [tool, at, answer, project];
}

/// A client that holds a token.
final class McpClientVm extends Equatable {
  const McpClientVm({
    required this.id,
    required this.name,
    this.lastUsed,
    this.maySee = false,
    this.calls = const [],
  });

  final String id;
  final String name;
  final DateTime? lastUsed;
  final bool maySee;

  /// The newest first.
  final List<McpCallVm> calls;

  @override
  List<Object?> get props => [id, name, lastUsed, maySee, calls];
}

/// Studio's MCP server and those who may use it.
final class StudioMcpVm extends Equatable {
  const StudioMcpVm({
    required this.address,
    required this.port,
    required this.now,
    required this.most,
    this.on = false,
    this.moved = false,
    this.fault = false,
    this.busy = false,
    this.clients = const [],
  });

  /// Where a client connects to (`http://127.0.0.1:8481/mcp`).
  final String address;

  /// The port that was asked for first.
  final int port;

  /// The time the ages are told at.
  final DateTime now;

  /// How many clients there may be.
  final int most;
  final bool on;

  /// [port] was taken.
  final bool moved;

  /// It is on and no port could be opened.
  final bool fault;

  /// A client is being added.
  final bool busy;
  final List<McpClientVm> clients;

  @override
  List<Object?> get props => [
    address,
    port,
    now,
    most,
    on,
    moved,
    fault,
    busy,
    clients,
  ];
}

/// *Studio for Claude* of System (ADR 0079): turns Studio's own MCP server
/// on, adds and removes its clients, and shows what each of them did. The
/// token of a new client is held by this dialog alone and goes with it.
class StudioMcpDialog extends StatefulWidget {
  const StudioMcpDialog({
    required this.vm,
    required this.onOn,
    required this.onAdd,
    required this.onRemove,
    required this.onToggleSees,
    required this.onCopy,
    super.key,
  });

  final StudioMcpVm vm;
  final ValueChanged<bool> onOn;
  final TokenAsked onAdd;
  final ValueChanged<String> onRemove;

  /// *May see pages* of the client (its id) was pressed.
  final ValueChanged<String> onToggleSees;
  final ValueChanged<String> onCopy;

  @override
  State<StudioMcpDialog> createState() => _StudioMcpDialogState();
}

class _StudioMcpDialogState extends State<StudioMcpDialog> {
  final _name = TextEditingController();

  /// The token just made; it is shown once.
  String? _token;

  static const _longestName = 40;

  @override
  void initState() {
    super.initState();
    _name.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  Future<void> _add() async {
    final token = await widget.onAdd(_name.text.trim());
    if (mounted && token != null) {
      _name.clear();
      setState(() => _token = token);
    }
  }

  Future<void> _remove(McpClientVm client) async {
    if (await ConfirmDialog.ask(
      context,
      title: S.current.mcpRemoveClient,
      message: S.current.mcpRemoveAsk(client.name),
      confirm: S.current.remove,
      cancel: S.current.cancel,
    )) {
      widget.onRemove(client.id);
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final vm = widget.vm;
    return PanelDialog(
      title: s.mcpTitle,
      note: s.mcpAbout,
      width: 640,
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.sm,
        children: [
          SwitchRow(
            title: s.mcpOn,
            description: s.mcpOnNote,
            keyName: vm.on && !vm.fault ? vm.address : null,
            vm: FieldVm(value: vm.on, onChanged: widget.onOn),
          ),
          if (vm.on && vm.fault)
            Notice(
              vm: NoticeVm(tone: Tone.bad, message: s.mcpFault),
            )
          else if (vm.on && vm.moved)
            Notice(
              vm: NoticeVm(tone: Tone.warn, message: s.mcpPortTaken(vm.port)),
            ),
          Gaps.xs,
          SectionLabel(s.mcpClients),
          if (vm.clients.isEmpty)
            Text(
              s.mcpNoClients,
              style: TextStyle(
                fontSize: FontSizes.md,
                color: context.colors.text3,
              ),
            ),
          for (final c in vm.clients)
            _Client(
              key: ValueKey('mcp-client-${c.id}'),
              vm: c,
              now: vm.now,
              onRemove: () => _remove(c),
              onMaySee: (_) => widget.onToggleSees(c.id),
            ),
          Gaps.xs,
          if (_token case final token?)
            ..._shown(token)
          else if (vm.clients.length >= vm.most)
            Notice(
              vm: NoticeVm(tone: .neutral, message: s.mcpMost(vm.most)),
            )
          else
            _adding(context),
        ],
      ),
    );
  }

  Widget _adding(BuildContext context) {
    final name = _name.text.trim();
    final ready =
        !widget.vm.busy && name.isNotEmpty && name.length <= _longestName;
    return Row(
      spacing: AppSpacing.md,
      children: [
        Expanded(
          child: TextField(
            key: const ValueKey('mcp-client-name'),
            controller: _name,
            onSubmitted: ready ? (_) => _add() : null,
            style: TextStyle(
              fontSize: FontSizes.lg,
              color: context.colors.text1,
            ),
            decoration: InputDecoration(
              labelText: S.current.mcpClientName,
              hintText: 'Claude Code',
              contentPadding: Insets.formField,
            ),
          ),
        ),
        Button.primary(
          label: S.current.mcpAddClient,
          onPressed: ready ? _add : null,
        ),
      ],
    );
  }

  /// Connects Claude Code at [address]. The token is in neither line: Claude
  /// Code fills in the variable each time it connects, and the second line
  /// asks for it without showing it. That line is the last one, for it takes
  /// what is pasted after it.
  static String _command(String address, {required bool windows}) {
    final add =
        'claude mcp add --transport http wyrm-studio $address '
        '--header '
        r"'Authorization: Bearer ${WYRM_STUDIO_TOKEN}'";
    const ask = 'read -rs WYRM_STUDIO_TOKEN && export WYRM_STUDIO_TOKEN';
    const askWindows =
        r'$env:WYRM_STUDIO_TOKEN = [Net.NetworkCredential]::new("", '
        '(Read-Host -AsSecureString)).Password';
    return '$add\n${windows ? askWindows : ask}';
  }

  /// The new client's [token], in the two ways a person hands it over.
  List<Widget> _shown(String token) {
    final s = S.current;
    final command = _command(
      widget.vm.address,
      windows: Theme.of(context).platform == .windows,
    );
    return [
      Notice(
        key: const ValueKey('mcp-token'),
        vm: NoticeVm(tone: Tone.warn, message: s.mcpTokenOnce),
      ),
      CommandCard(
        vm: CommandCardVm(
          title: s.mcpCommand,
          code: command,
          note: s.mcpCommandNote,
          copyLabel: s.sysCopyCommand(s.mcpCommand),
        ),
        onCopy: () => widget.onCopy(command),
      ),
      CommandCard(
        vm: CommandCardVm(
          title: s.mcpDesktop,
          code: token,
          note: s.mcpDesktopNote(widget.vm.address),
          copyLabel: s.sysCopyCommand(s.mcpDesktop),
        ),
        onCopy: () => widget.onCopy(token),
      ),
      Align(
        alignment: .centerRight,
        child: Button.secondary(
          label: s.mcpTokenDone,
          onPressed: () => setState(() => _token = null),
        ),
      ),
    ];
  }
}

/// One client: its name and when it was used, *May see pages*, its calls.
class _Client extends StatelessWidget {
  const _Client({
    required this.vm,
    required this.now,
    required this.onRemove,
    required this.onMaySee,
    super.key,
  });

  final McpClientVm vm;
  final DateTime now;
  final VoidCallback onRemove;
  final ValueChanged<bool> onMaySee;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    return Container(
      padding: Insets.cardBody,
      decoration: BoxDecoration(
        color: c.ground0,
        border: .all(color: c.line1),
        borderRadius: Radii.card,
      ),
      child: Column(
        crossAxisAlignment: .stretch,
        children: [
          Row(
            spacing: AppSpacing.md,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: .start,
                  spacing: 2,
                  children: [
                    Text(
                      vm.name,
                      overflow: .ellipsis,
                      style: TextStyle(
                        fontSize: FontSizes.lg,
                        fontWeight: .w600,
                        color: c.text1,
                      ),
                    ),
                    Text(
                      switch (vm.lastUsed) {
                        final at? => s.mcpLastUsed(Formats.ago(at, now: now)),
                        null => s.mcpNeverUsed,
                      },
                      style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
                    ),
                  ],
                ),
              ),
              Button.quiet(label: s.remove, onPressed: onRemove),
            ],
          ),
          SwitchRow(
            title: s.mcpMaySee,
            description: s.mcpMaySeeNote,
            vm: FieldVm(value: vm.maySee, onChanged: onMaySee),
          ),
          _Calls(calls: vm.calls),
        ],
      ),
    );
  }
}

/// *Last calls*, closed until it is asked for.
class _Calls extends StatefulWidget {
  const _Calls({required this.calls});

  final List<McpCallVm> calls;

  @override
  State<_Calls> createState() => _CallsState();
}

class _CallsState extends State<_Calls> {
  var _open = false;

  /// As many rows as are seen before the list scrolls.
  static const _seen = 160.0;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final calls = widget.calls;
    final small = TextStyle(fontSize: FontSizes.sm, color: c.text3);
    if (calls.isEmpty) {
      return Text(S.current.mcpNoCalls, style: small);
    }
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.xs,
      children: [
        InkWell(
          onTap: () => setState(() => _open = !_open),
          child: Semantics(
            button: true,
            expanded: _open,
            child: Row(
              spacing: AppSpacing.xs,
              children: [
                AppIconView(
                  _open ? .uiChevronDown : .uiChevronRight,
                  size: IconSizes.sm,
                  color: c.text3,
                ),
                Text('${S.current.mcpCalls} · ${calls.length}', style: small),
              ],
            ),
          ),
        ),
        if (_open)
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: _seen),
            child: ListView(
              shrinkWrap: true,
              children: [
                for (final call in calls)
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      vertical: AppSpacing.xs,
                    ),
                    child: Row(
                      spacing: AppSpacing.md,
                      children: [
                        Text(Formats.clock(call.at), style: small),
                        Expanded(
                          child: KeyText(
                            [
                              call.tool,
                              if (call.project.isNotEmpty) call.project,
                            ].join(' · '),
                            size: FontSizes.sm,
                            color: c.text2,
                          ),
                        ),
                        Text(
                          call.answer.text,
                          style: small.copyWith(
                            color: call.answer == .answered ? null : c.warn,
                          ),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          ),
      ],
    );
  }
}
