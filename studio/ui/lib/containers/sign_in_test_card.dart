import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/button.dart';
import '../indicators/check_list.dart';
import '../models/group_names.dart';
import '../models/tone.dart';
import '../theme/spacing.dart';

/// A step of a test of a sign-in method, as the gateway names it
/// (ADR 0060 §8).
enum SignInTestStepKind {
  connect,
  bind,
  find,
  groups,
  userBind,
  discovery,
  keys,
  clientSecret,
  redirectUri;

  String get label => switch (this) {
    connect => S.current.signInStepConnect,
    bind => S.current.signInStepBind,
    find => S.current.signInStepFind,
    groups => S.current.signInStepGroups,
    userBind => S.current.signInStepUserBind,
    discovery => S.current.signInStepDiscovery,
    keys => S.current.signInStepKeys,
    clientSecret => S.current.signInStepClientSecret,
    redirectUri => S.current.signInStepRedirectUri,
  };
}

/// How a step of a test ended; [pending] is one only a real sign-in can
/// finish, [warning] passed but needs a look, [skipped] was not run (no
/// person named).
enum SignInTestStepState { ok, failed, pending, warning, skipped }

/// One step of a test: what was checked, how it ended, how long it took.
final class SignInTestStepVm extends Equatable {
  const SignInTestStepVm({
    required this.name,
    required this.state,
    this.kind,
    this.ms = 0,
    this.detail = '',
  });

  /// Null: a step this Studio does not know; [name] says which.
  final SignInTestStepKind? kind;

  /// The step as the gateway names it.
  final String name;
  final SignInTestStepState state;
  final int ms;
  final String detail;

  @override
  List<Object?> get props => [kind, name, state, ms, detail];
}

/// What a test found about a person: who, and the roles their groups
/// give.
final class SignInTestFoundVm extends Equatable {
  const SignInTestFoundVm({
    required this.name,
    this.roles = const [],
    this.groups = const [],
  });

  final String name;
  final List<String> roles;
  final List<String> groups;

  @override
  List<Object?> get props => [name, roles, groups];
}

/// The result of a test of a sign-in method (company-signin.md §2
/// *Test*).
final class SignInTestCardVm extends Equatable {
  const SignInTestCardVm({
    required this.steps,
    this.found,
    this.browser = false,
    this.busy = false,
  });

  final List<SignInTestStepVm> steps;

  /// The person the test found (LDAP `Test with a user`), or who signed
  /// in to test (OIDC).
  final SignInTestFoundVm? found;

  /// The method signs in in the browser: steps left pending are finished
  /// by `Sign in as you to test`.
  final bool browser;

  /// A test or a test sign-in is running.
  final bool busy;

  @override
  List<Object?> get props => [steps, found, browser, busy];
}

/// The steps of a test, each with its mark and time, and what they add up
/// to: amber `n of m checked · finish with a real sign-in` for a browser
/// method until someone signed in to test, teal `<name> would get <roles>`
/// once a person was found.
class SignInTestCard extends StatelessWidget {
  const SignInTestCard({required this.vm, this.onSignIn, super.key});

  final SignInTestCardVm vm;

  /// `Sign in as you to test`; null when it cannot be started.
  final VoidCallback? onSignIn;

  static String _roles(List<String> roles) =>
      roles.isEmpty ? S.current.signInNoRoles : roles.join(', ');

  @override
  Widget build(BuildContext context) {
    final ok = vm.steps.where((s) => s.state == .ok).length;
    final failed = vm.steps.any((s) => s.state == .failed);
    final pending = vm.steps.any((s) => s.state == .pending);
    final found = vm.found;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        CheckList(
          rows: [
            for (final s in vm.steps)
              CheckRowVm(
                title: s.state == .pending || s.state == .skipped
                    ? s.kind?.label ?? s.name
                    : S.current.signInStepTime(s.kind?.label ?? s.name, s.ms),
                result: switch (s.state) {
                  .ok => .ok,
                  .failed => .failed,
                  .pending || .skipped => .skipped,
                  .warning => .warning,
                },
                detail: s.detail,
              ),
          ],
        ),
        if (found != null)
          Notice(
            vm: NoticeVm(
              message: S.current.signInWouldGet(
                found.name,
                _roles(found.roles),
              ),
              tone: found.roles.isEmpty ? Tone.warn : Tone.good,
              detail: found.groups.isEmpty
                  ? null
                  : S.current.signInGroupsOf(groupNames(found.groups)),
              detailTip: groupsTip(found.groups),
            ),
          )
        else if (!failed && vm.browser && pending)
          Notice(
            vm: NoticeVm(
              message: S.current.signInTestPartly(ok, vm.steps.length),
              tone: Tone.warn,
            ),
          ),
        if (vm.browser && found == null && !failed)
          Align(
            alignment: .centerLeft,
            child: Button.secondary(
              label: S.current.signInTestAsYou,
              onPressed: vm.busy ? null : onSignIn,
            ),
          ),
      ],
    );
  }
}
