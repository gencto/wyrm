import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/button.dart';
import '../indicators/check_list.dart';
import '../models/group_names.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'attr_words.dart';
import 'fact_grid.dart';
import 'identity_attrs.dart';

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

/// One claim of an ID token, as a test shows it.
final class ClaimVm extends Equatable {
  const ClaimVm(this.name, this.value);

  final String name;
  final String value;

  @override
  List<Object?> get props => [name, value];
}

/// One mapped attribute as a test read it (ADR 0061 §2.9): its value, or
/// why it has none.
final class AttrReadVm extends Equatable {
  const AttrReadVm({
    required this.name,
    required this.from,
    this.value,
    this.trouble,
    this.troubleName = '',
    this.cut = 0,
  });

  final String name;

  /// The claim or directory attribute it comes from.
  final String from;
  final AttrShownVm? value;

  /// Why there is no value; null for one this Studio does not know
  /// ([troubleName] says which).
  final AttrTrouble? trouble;
  final String troubleName;

  /// Values a list left out.
  final int cut;

  /// The value or the trouble, in words.
  String get word {
    final v = value;
    if (v == null) {
      return trouble?.label ?? troubleName;
    }
    final w = switch (v) {
      AttrImageVm(:final bytes) => S.current.attrPhotoSize(
        (bytes.length / 1024).ceil(),
      ),
      _ => IdentityAttrs.word(v),
    };
    return cut > 0 ? S.current.signInAttrCut(w, cut) : w;
  }

  @override
  List<Object?> get props => [name, from, value, trouble, troubleName, cut];
}

/// The result of a test of a sign-in method (company-signin.md §2
/// *Test*).
final class SignInTestCardVm extends Equatable {
  const SignInTestCardVm({
    required this.steps,
    this.found,
    this.browser = false,
    this.busy = false,
    this.claims = const [],
    this.attributes = const [],
    this.names = const [],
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

  /// What the ID token said of who signed in to test (OIDC).
  final List<ClaimVm> claims;

  /// The rows of the method's attribute mapping as read for the person.
  final List<AttrReadVm> attributes;

  /// The attribute names on the person's directory entry (LDAP), to map
  /// from.
  final List<String> names;

  @override
  List<Object?> get props => [
    steps,
    found,
    browser,
    busy,
    claims,
    attributes,
    names,
  ];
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

  static Widget _title(BuildContext context, String text) => Text(
    text,
    style: TextStyle(
      fontSize: FontSizes.sm,
      fontWeight: FontWeight.w600,
      color: context.colors.text3,
    ),
  );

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
        if (vm.attributes.isNotEmpty) ...[
          _title(context, S.current.signInTestAttrs),
          FactGrid(
            facts: [
              for (final a in vm.attributes)
                FactVm(label: a.name, value: a.word, code: a.from),
            ],
          ),
        ],
        if (vm.claims.isNotEmpty) ...[
          _title(context, S.current.signInTestClaims),
          FactGrid(
            labelWidth: AppSizes.claimLabel,
            facts: [
              for (final c in vm.claims)
                FactVm(label: c.name, value: c.value, mono: true),
            ],
          ),
        ],
        if (vm.names.isNotEmpty) ...[
          _title(context, S.current.signInTestNames),
          SelectableText(
            vm.names.join(', '),
            style: mono(color: context.colors.text2),
          ),
        ],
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
