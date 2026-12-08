import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/groups_tip.dart';
import '../indicators/tag_chip.dart';
import '../inputs/choice_form_field.dart';
import '../models/group_names.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// Where a request for access stands.
enum AccessRequestStage { open, given, declined, expired }

/// How long a role given to a request lasts.
enum GiveFor {
  day,
  week,
  month,
  noEnd;

  String get label => switch (this) {
    day => S.current.signInFor1Day,
    week => S.current.signInFor7Days,
    month => S.current.signInFor30Days,
    noEnd => S.current.signInNoEnd,
  };
}

/// One request for access (company-signin.md §2 *Requests*).
final class AccessRequestVm extends Equatable {
  const AccessRequestVm({
    required this.id,
    required this.user,
    required this.stage,
    this.source = '',
    this.groups = const [],
    this.at,
    this.message = '',
    this.answeredBy = '',
    this.role = '',
    this.until,
  });

  final String id;
  final String user;
  final AccessRequestStage stage;

  /// The label of the method they signed in with; empty when not known.
  final String source;
  final List<String> groups;
  final DateTime? at;
  final String message;

  /// Who answered, and the role given with its end (null: no end).
  final String answeredBy;
  final String role;
  final DateTime? until;

  @override
  List<Object?> get props => [
    id,
    user,
    stage,
    source,
    groups,
    at,
    message,
    answeredBy,
    role,
    until,
  ];
}

/// `Give the role` of a request: the role picked and how long it lasts.
final class GiveRole extends Equatable {
  const GiveRole(this.id, this.role, this.period);

  /// The request's id.
  final String id;
  final String role;
  final GiveFor period;

  @override
  List<Object?> get props => [id, role, period];
}

/// A request for access: who asks, with what and why, a role and an end
/// to give, `Decline` and `Give the role`. An answered one folds into one
/// line.
class AccessRequestCard extends StatefulWidget {
  const AccessRequestCard({
    required this.vm,
    required this.roles,
    required this.onGive,
    required this.onDecline,
    this.sysRoles = const [],
    this.disabledReason,
    super.key,
  });

  final AccessRequestVm vm;

  /// The roles that can be given.
  final List<String> roles;

  /// The roles among [roles] that reach `sys`: picked, they are tagged.
  final List<String> sysRoles;
  final ValueChanged<GiveRole> onGive;

  /// Declines the request, by its id.
  final ValueChanged<String> onDecline;

  /// Why it cannot be answered now.
  final String? disabledReason;

  @override
  State<AccessRequestCard> createState() => _AccessRequestCardState();
}

class _AccessRequestCardState extends State<AccessRequestCard> {
  String? _role;
  GiveFor _period = GiveFor.week;

  /// The role picked; by default the last one that does not reach `sys`
  /// (the gateway lists its roles from the widest).
  String? get _picked =>
      _role ??
      widget.roles.where((r) => !widget.sysRoles.contains(r)).lastOrNull ??
      widget.roles.lastOrNull;

  String get _via {
    final vm = widget.vm;
    return [
      if (vm.source.isNotEmpty) vm.source,
      if (vm.groups.isNotEmpty) S.current.signInGroupsOf(groupNames(vm.groups)),
      if (vm.at case final t?) Formats.ago(t, nowWord: S.current.unlockAgoNow),
    ].join(' · ');
  }

  String get _answer {
    final vm = widget.vm;
    return switch (vm.stage) {
      .given => S.current.signInRequestGiven(
        vm.role,
        switch (vm.until) {
          final t? => S.current.signInUntil(Formats.shortDate(t)),
          null => S.current.signInNoEnd,
        },
        vm.answeredBy,
      ),
      .declined => S.current.signInRequestDeclined(vm.answeredBy),
      .expired => S.current.signInRequestExpired,
      .open => '',
    };
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    final open = vm.stage == .open;
    final role = _picked;
    final who = Text(
      vm.user,
      style: TextStyle(
        fontSize: FontSizes.lg,
        fontWeight: .w600,
        color: c.text1,
      ),
    );
    return Container(
      padding: Insets.card,
      decoration: BoxDecoration(
        color: c.ground2,
        border: Border.all(color: open ? c.emberLine : c.line1),
        borderRadius: BorderRadius.circular(AppRadii.card),
      ),
      child: !open
          ? Row(
              spacing: AppSpacing.sm,
              children: [
                who,
                Expanded(
                  child: Text(
                    _answer,
                    style: TextStyle(
                      fontSize: FontSizes.md,
                      color: vm.stage == .given ? c.good : c.text3,
                    ),
                  ),
                ),
              ],
            )
          : Column(
              crossAxisAlignment: .start,
              spacing: AppSpacing.sm,
              children: [
                who,
                if (_via.isNotEmpty)
                  withGroupsTip(
                    groupsTip(vm.groups),
                    Text(
                      _via,
                      style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
                    ),
                  ),
                if (vm.message.isNotEmpty)
                  Text(
                    S.current.signInQuoted(vm.message),
                    style: TextStyle(fontSize: FontSizes.md, color: c.text2),
                  ),
                Wrap(
                  spacing: AppSpacing.sm,
                  runSpacing: AppSpacing.sm,
                  crossAxisAlignment: .center,
                  children: [
                    if (role != null)
                      SizedBox(
                        width: AppSizes.requestPicker,
                        child: ChoiceFormField<String>(
                          labelText: S.current.signInGive,
                          vm: ChoiceVm(
                            value: role,
                            items: [
                              for (final r in widget.roles)
                                ChoiceItemVm(value: r, label: r),
                            ],
                            onChanged: (r) => setState(() => _role = r),
                          ),
                        ),
                      ),
                    SizedBox(
                      width: AppSizes.requestPicker,
                      child: ChoiceFormField<GiveFor>(
                        labelText: S.current.signInGiveFor,
                        vm: ChoiceVm(
                          value: _period,
                          items: [
                            for (final p in GiveFor.values)
                              ChoiceItemVm(value: p, label: p.label),
                          ],
                          onChanged: (p) => setState(() => _period = p),
                        ),
                      ),
                    ),
                    if (widget.sysRoles.contains(role))
                      TagChip(
                        vm: TagChipVm(
                          label: S.current.signInReachesSys,
                          tone: Tone.bad,
                        ),
                      ),
                    Button.quiet(
                      label: S.current.signInDecline,
                      disabledReason: widget.disabledReason,
                      onPressed: widget.disabledReason != null
                          ? null
                          : () => widget.onDecline(vm.id),
                    ),
                    Button.primary(
                      label: S.current.signInGiveRole,
                      disabledReason: widget.disabledReason,
                      onPressed: widget.disabledReason != null || role == null
                          ? null
                          : () => widget.onGive(GiveRole(vm.id, role, _period)),
                    ),
                  ],
                ),
              ],
            ),
    );
  }
}
