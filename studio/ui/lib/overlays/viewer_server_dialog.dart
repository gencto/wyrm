import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/button.dart';
import '../containers/fact_grid.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'panel_dialog.dart';

/// What stands in the way of this computer's record at the gateway.
enum ViewerServerFault {
  /// The gateway has it no more, or another admin disabled it.
  refused,

  /// The gateway no longer vouches for [ViewerServerRecordVm.refusedName].
  nameRefused,
  expired,

  /// The computer has none of the record's addresses any more.
  address,

  /// The views are served on another port than the record's.
  port,
}

/// This computer's record at the gateway, as the dialog draws it.
final class ViewerServerRecordVm extends Equatable {
  const ViewerServerRecordVm({
    required this.name,
    required this.names,
    required this.port,
    required this.until,
    required this.caFingerprint,
    this.enabled = true,
    this.fault,
    this.refusedName = '',
  });

  final String name;
  final List<String> names;
  final int port;

  /// The certificate's end.
  final DateTime until;

  /// SHA-256 of the site CA (`AB:CD:…`).
  final String caFingerprint;
  final bool enabled;
  final ViewerServerFault? fault;
  final String refusedName;

  @override
  List<Object?> get props => [
    name,
    names,
    port,
    until,
    caFingerprint,
    enabled,
    fault,
    refusedName,
  ];
}

/// This computer as a viewer server of [site]'s gateway (ADR 0078).
final class ViewerServerDialogVm extends Equatable {
  const ViewerServerDialogVm({
    required this.site,
    required this.port,
    this.record,
    this.proposed = const [],
    this.admin = false,
    this.network = true,
    this.busy = false,
  });

  final String site;

  /// The port the views are served on, by the setting.
  final int port;
  final ViewerServerRecordVm? record;

  /// The names a registration proposes: the computer's addresses, its name.
  final List<String> proposed;

  /// The person logged in administers the gateway.
  final bool admin;

  /// *Open to the network* is on.
  final bool network;

  /// A change of the record is on its way.
  final bool busy;

  @override
  List<Object?> get props => [
    site,
    port,
    record,
    proposed,
    admin,
    network,
    busy,
  ];
}

/// The names of a registration, as the person gave them.
final class ViewerServerForm extends Equatable {
  const ViewerServerForm({required this.name, required this.names});

  final String name;
  final List<String> names;

  @override
  List<Object?> get props => [name, names];
}

/// *Viewer server…* of Views (docs/design/specs/views-builder.md): what the
/// gateway knows of this computer, its certificate and the CA the viewers'
/// computers are to trust; an administrator registers, disables and
/// removes it here, anybody else reads who can.
class ViewerServerDialog extends StatefulWidget {
  const ViewerServerDialog({
    required this.vm,
    required this.onRegister,
    required this.onEnabled,
    required this.onRemove,
    required this.onSaveCa,
    super.key,
  });

  final ViewerServerDialogVm vm;
  final ValueChanged<ViewerServerForm> onRegister;
  final ValueChanged<bool> onEnabled;
  final VoidCallback onRemove;
  final VoidCallback onSaveCa;

  @override
  State<ViewerServerDialog> createState() => _ViewerServerDialogState();
}

class _ViewerServerDialogState extends State<ViewerServerDialog> {
  late final _name = TextEditingController(text: _proposedName);
  late final _names = TextEditingController(text: _proposedNames);

  /// *Register again…* was pressed: the form in the place of the record.
  var _again = false;

  /// An address or a name of a computer; the gateway checks the rest.
  static final _computer = RegExp(
    r'^[A-Za-z0-9]([A-Za-z0-9.-]{0,251}[A-Za-z0-9])?$',
  );
  static final _address = RegExp(r'^\d+(\.\d+){3}$');
  static const _mostNames = 16;
  static const _longestName = 64;

  String get _proposedNames => widget.vm.proposed.join(', ');

  String get _proposedName => switch (widget.vm.proposed
      .where((n) => !_address.hasMatch(n))
      .firstOrNull) {
    final host? => 'WYRM Studio, $host',
    null => 'WYRM Studio',
  };

  @override
  void initState() {
    super.initState();
    _name.addListener(_typed);
    _names.addListener(_typed);
  }

  void _typed() => setState(() {});

  @override
  void didUpdateWidget(ViewerServerDialog old) {
    super.didUpdateWidget(old);
    final (was, now) = (old.vm.proposed, widget.vm.proposed);
    // the computer's addresses came while the form still had the old ones
    if (was != now && _names.text == was.join(', ')) {
      _names.text = _proposedNames;
      _name.text = _proposedName;
    }
    if (old.vm.record?.until != widget.vm.record?.until) {
      _again = false;
    }
  }

  @override
  void dispose() {
    _name.dispose();
    _names.dispose();
    super.dispose();
  }

  List<String> get _list => [
    for (final n in _names.text.split(RegExp(r'[\s,;]+')))
      if (n.isNotEmpty) n,
  ];

  /// What is wrong with the names; null: they may be sent.
  String? get _wrong {
    final names = _list;
    final bad = names.where((n) => !_computer.hasMatch(n)).firstOrNull;
    return switch (names.length) {
      0 => S.current.viewerServerNamesNone,
      > _mostNames => S.current.viewerServerNamesMany(_mostNames),
      _ when bad != null => S.current.viewerServerNamesBad(bad),
      _ => null,
    };
  }

  void _register() => widget.onRegister(
    ViewerServerForm(name: _name.text.trim(), names: _list),
  );

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final vm = widget.vm;
    final record = vm.record;
    final form = vm.admin && (record == null || _again);
    final free = !vm.busy;
    return PanelDialog(
      title: s.viewerServerTitle,
      note: s.viewerServerNote(vm.site),
      actions: [
        if (form) ...[
          if (record != null)
            Button.quiet(
              label: s.cancel,
              onPressed: () => setState(() => _again = false),
            ),
          Button.primary(
            label: s.viewerServerRegister,
            onPressed: free && _wrong == null && _named ? _register : null,
          ),
        ] else if (record != null && vm.admin) ...[
          Button.danger(
            label: s.viewerServerRemove,
            onPressed: free ? widget.onRemove : null,
          ),
          if (record.fault != ViewerServerFault.refused)
            Button.quiet(
              label: record.enabled
                  ? s.viewerServerDisable
                  : s.viewerServerEnable,
              onPressed: free ? () => widget.onEnabled(!record.enabled) : null,
            ),
          Button.quiet(
            label: s.viewerServerAgain,
            onPressed: free ? () => setState(() => _again = true) : null,
          ),
        ],
      ],
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: AppSpacing.sm,
        children: form
            ? _form(context)
            : record == null
            ? [_who(s.viewerServerAskAdmin(vm.site))]
            : _facts(record),
      ),
    );
  }

  bool get _named {
    final name = _name.text.trim();
    return name.isNotEmpty && name.length <= _longestName;
  }

  Widget _who(String text) => Notice(
    key: const ValueKey('viewer-server-admin'),
    vm: NoticeVm(tone: .neutral, message: text),
  );

  List<Widget> _form(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    InputDecoration field(String label, [String? error]) => InputDecoration(
      labelText: label,
      errorText: error,
      contentPadding: Insets.formField,
    );
    final text = TextStyle(fontSize: FontSizes.lg, color: c.text1);
    return [
      TextField(
        key: const ValueKey('viewer-server-name'),
        controller: _name,
        style: text,
        decoration: field(s.viewerServerName),
      ),
      TextField(
        key: const ValueKey('viewer-server-names'),
        controller: _names,
        style: text,
        decoration: field(s.viewerServerNames, _wrong),
      ),
      Text(
        s.viewerServerNamesNote(widget.vm.port),
        style: TextStyle(fontSize: FontSizes.md, color: c.text3),
      ),
      if (widget.vm.record != null)
        Notice(
          vm: NoticeVm(tone: .warn, message: s.viewerServerReplaces),
        ),
    ];
  }

  List<Widget> _facts(ViewerServerRecordVm r) {
    final s = S.current;
    final until = Formats.date(r.until);
    final (tone, state) = switch (r.fault) {
      _ when !r.enabled => (Tone.warn, s.viewerServerDisabled),
      ViewerServerFault.refused => (Tone.bad, s.viewerServerRefused),
      ViewerServerFault.expired => (Tone.bad, s.viewerServerExpired(until)),
      ViewerServerFault.nameRefused => (
        Tone.warn,
        s.viewerServerNameRefused(r.refusedName, until),
      ),
      ViewerServerFault.address => (Tone.warn, s.viewerServerMoved),
      ViewerServerFault.port => (
        Tone.warn,
        s.viewerServerPortMoved(widget.vm.port, r.port),
      ),
      null when !widget.vm.network => (Tone.neutral, s.viewerServerLocal),
      null => (Tone.good, s.viewerServerGood),
    };
    return [
      Notice(
        key: const ValueKey('viewer-server-state'),
        vm: NoticeVm(tone: tone, message: state),
      ),
      FactGrid(
        facts: [
          FactVm(label: s.viewerServerName, value: r.name),
          FactVm(label: s.viewerServerNames, value: r.names.join(', ')),
          FactVm(label: s.viewsPortLabel, value: '${r.port}'),
          FactVm(label: s.viewerServerUntil, value: until),
          FactVm(
            label: s.viewerServerCa,
            value: r.caFingerprint,
            mono: true,
          ),
        ],
      ),
      Text(
        s.viewerServerCaNote,
        style: TextStyle(
          fontSize: FontSizes.md,
          color: context.colors.text3,
        ),
      ),
      Align(
        alignment: .centerLeft,
        child: Button.secondary(
          label: s.viewerServerSaveCa,
          onPressed: widget.onSaveCa,
        ),
      ),
      if (!widget.vm.admin) _who(s.viewerServerChangeAdmin(widget.vm.site)),
    ];
  }
}
