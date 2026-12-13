import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/action_row.dart';
import '../buttons/button.dart';
import '../indicators/app_icon.dart';
import '../indicators/status_pill.dart';
import '../inputs/input_form_field.dart';
import '../models/group_names.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';
import '../tables/row_table.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'access_request_card.dart';
import 'attr_words.dart';
import 'choice_card.dart';
import 'detail_inspector.dart';
import 'fact_grid.dart';
import 'identity_attrs.dart';
import 'section_card.dart';
import 'sign_in_test_card.dart';

/// The kind of a company sign-in method.
enum CompanyMethodKind {
  oidc('OIDC'),
  ldap('LDAP');

  const CompanyMethodKind(this.tile);

  /// The kind as its tile says it (the same in every language).
  final String tile;

  String get label => switch (this) {
    oidc => S.current.signInKindOidc,
    ldap => S.current.signInKindLdap,
  };
}

/// How an LDAP method protects its connection.
enum LdapTlsMode {
  ldaps('LDAPS'),
  startTls('StartTLS'),
  plain('plain');

  const LdapTlsMode(this.word);

  final String word;
}

/// How an LDAP method reads a person's groups.
enum LdapGroupsMode {
  memberOf,
  member;

  String get label => switch (this) {
    memberOf => S.current.signInGroupsMemberOf,
    member => S.current.signInGroupsMember,
  };
}

/// Who may log in with a local account.
enum LocalChoice { everyone, adminsOnly, nobody }

/// A group mapped to a role.
final class RoleMapVm extends Equatable {
  const RoleMapVm(this.group, this.role);

  final String group;
  final String role;

  @override
  List<Object?> get props => [group, role];
}

/// A row of a method's attribute mapping (ADR 0061): the WYRM name, the
/// claim or directory attribute it comes from, and what it becomes.
final class AttrRowVm extends Equatable {
  const AttrRowVm({
    required this.name,
    required this.from,
    this.kind = AttrKind.text,
    this.field,
    this.change = AttrChange.none,
  });

  final String name;
  final String from;
  final AttrKind kind;

  /// OIDC: the key inside an object claim.
  final String? field;
  final AttrChange change;

  /// `address.country`, or the claim alone.
  String get source => switch (field) {
    final f? => '$from.$f',
    null => from,
  };

  @override
  List<Object?> get props => [name, from, kind, field, change];
}

/// A company sign-in method as the gateway stores it; never its secret.
sealed class CompanyMethodVm extends Equatable {
  const CompanyMethodVm({
    required this.id,
    required this.label,
    this.fromFile = false,
    this.enabled = true,
    this.secretSet = false,
    this.secretAt,
    this.caSet = false,
    this.reauthDays = 0,
    this.roleMap = const [],
    this.attributes = const [],
    this.attrFrom = AttrFrom.idToken,
    this.pictureHosts = const [],
  });

  final String id;
  final String label;

  /// The method comes from `wyrmd.json5`.
  final bool fromFile;

  /// Off: kept, offered to nobody (ADR 0060 §2.6).
  final bool enabled;
  final bool secretSet;
  final DateTime? secretAt;

  /// A CA of its own is pinned.
  final bool caSet;
  final int reauthDays;
  final List<RoleMapVm> roleMap;

  /// The identity attributes it reads (ADR 0061), where an OIDC method
  /// reads them, and the hosts a picture may come from.
  final List<AttrRowVm> attributes;
  final AttrFrom attrFrom;
  final List<String> pictureHosts;

  CompanyMethodKind get kind;

  /// `set 3 Dec`, or `not set`.
  String get secretLine => !secretSet
      ? S.current.signInSecretNotSet
      : switch (secretAt) {
          final t? => S.current.signInSecretSet(Formats.shortDate(t)),
          null => S.current.signInSecretSetNoDate,
        };

  @override
  List<Object?> get props => [
    id,
    label,
    fromFile,
    enabled,
    secretSet,
    secretAt,
    caSet,
    reauthDays,
    roleMap,
    attributes,
    attrFrom,
    pictureHosts,
  ];
}

/// An OpenID Connect method.
final class OidcMethodVm extends CompanyMethodVm {
  const OidcMethodVm({
    required super.id,
    required super.label,
    required this.issuer,
    required this.clientId,
    super.fromFile,
    super.enabled,
    super.secretSet,
    super.secretAt,
    super.caSet,
    super.reauthDays,
    super.roleMap,
    super.attributes,
    super.attrFrom,
    super.pictureHosts,
    this.scopes = const [],
    this.nameClaim = '',
    this.groupsClaim = '',
    this.recheckH = 0,
    this.redirectUri,
    this.discoveredAt,
    this.keys,
  });

  final String issuer;
  final String clientId;
  final List<String> scopes;
  final String nameClaim;
  final String groupsClaim;
  final int recheckH;

  /// What to add in the IdP; null while the gateway has no public URL.
  final String? redirectUri;
  final DateTime? discoveredAt;
  final int? keys;

  @override
  CompanyMethodKind get kind => .oidc;

  @override
  List<Object?> get props => [
    ...super.props,
    issuer,
    clientId,
    scopes,
    nameClaim,
    groupsClaim,
    recheckH,
    redirectUri,
    discoveredAt,
    keys,
  ];
}

/// An LDAP method.
final class LdapMethodVm extends CompanyMethodVm {
  const LdapMethodVm({
    required super.id,
    required super.label,
    required this.bindDn,
    required this.userBase,
    super.fromFile,
    super.enabled,
    super.secretSet,
    super.secretAt,
    super.caSet,
    super.reauthDays,
    super.roleMap,
    super.attributes,
    this.urls = const [],
    this.tls = LdapTlsMode.ldaps,
    this.userFilter = '',
    this.groups = LdapGroupsMode.memberOf,
    this.nested = true,
    this.groupBase,
    this.timeoutS = 0,
  });

  /// The servers, tried in this order.
  final List<String> urls;
  final LdapTlsMode tls;
  final String bindDn;
  final String userBase;

  /// Empty: the gateway's default filter.
  final String userFilter;
  final LdapGroupsMode groups;
  final bool nested;
  final String? groupBase;
  final int timeoutS;

  @override
  CompanyMethodKind get kind => .ldap;

  @override
  List<Object?> get props => [
    ...super.props,
    urls,
    tls,
    bindDn,
    userBase,
    userFilter,
    groups,
    nested,
    groupBase,
    timeoutS,
  ];
}

/// A role added by hand to a company account.
final class HandRoleVm extends Equatable {
  const HandRoleVm({
    required this.role,
    this.by = '',
    this.at,
    this.until,
  });

  final String role;
  final String by;
  final DateTime? at;

  /// Null: no end.
  final DateTime? until;

  @override
  List<Object?> get props => [role, by, at, until];
}

/// Where a person's roles come from, as of their last sign-in.
final class CheckedPersonVm extends Equatable {
  const CheckedPersonVm({
    required this.name,
    this.local = true,
    this.source = '',
    this.disabled = false,
    this.signedIn,
    this.checked,
    this.groups = const [],
    this.groupRoles = const [],
    this.byHand = const [],
    this.roles = const [],
    this.devices = 0,
    this.attrs,
  });

  final String name;

  /// A local account of the gateway: it has no groups and no roles by
  /// hand.
  final bool local;

  /// The label of the method they sign in with; empty for a local
  /// account.
  final String source;
  final bool disabled;
  final DateTime? signedIn;
  final DateTime? checked;
  final List<String> groups;
  final List<String> groupRoles;
  final List<HandRoleVm> byHand;

  /// The roles in effect.
  final List<String> roles;
  final int devices;

  /// The identity attributes the gateway holds for them now (ADR 0061);
  /// null when their method maps none.
  final IdentityAttrsVm? attrs;

  @override
  List<Object?> get props => [
    name,
    local,
    source,
    disabled,
    signedIn,
    checked,
    groups,
    groupRoles,
    byHand,
    roles,
    devices,
    attrs,
  ];
}

/// What Access › Sign-in draws (company-signin.md §2).
final class SignInAdminVm extends Equatable {
  const SignInAdminVm({
    this.site = '',
    this.methods = const [],
    this.picked,
    this.test,
    this.testOf = '',
    this.local = LocalChoice.everyone,
    this.requests = const [],
    this.roles = const [],
    this.sysRoles = const [],
    this.person,
    this.loading = false,
    this.busy = false,
    this.locked = false,
  });

  final String site;
  final List<CompanyMethodVm> methods;

  /// The id of the method open in the inspector.
  final String? picked;

  /// What the last test found, and the label of the method it tested.
  final SignInTestCardVm? test;
  final String testOf;
  final LocalChoice local;
  final List<AccessRequestVm> requests;

  /// The roles of the gateway, and those among them that reach `sys`.
  final List<String> roles;
  final List<String> sysRoles;
  final CheckedPersonVm? person;

  /// The first read is on its way.
  final bool loading;

  /// A change is on its way: nothing else starts.
  final bool busy;

  /// Only the gateway's administrators manage sign-in.
  final bool locked;

  CompanyMethodVm? get pickedMethod =>
      methods.where((m) => m.id == picked).firstOrNull;

  /// The label of an LDAP method, if any: a directory on the plant
  /// network, which lets local accounts be turned off.
  String? get directory => methods.whereType<LdapMethodVm>().firstOrNull?.label;

  int get openRequests => requests.where((r) => r.stage == .open).length;

  @override
  List<Object?> get props => [
    site,
    methods,
    picked,
    test,
    testOf,
    local,
    requests,
    roles,
    sysRoles,
    person,
    loading,
    busy,
    locked,
  ];
}

/// What a row of the open method's inspector does.
enum MethodDeed {
  edit,
  replaceSecret,
  copyRedirect,
  test,
  testUser,
  testAsYou,
  mapGroup,

  /// Map a claim or a directory attribute to a name (ADR 0061).
  mapAttribute,

  /// Add the usual rows of a provider.
  suggestAttributes,

  /// OIDC: the ID token or UserInfo, and the picture hosts.
  attributeSource,

  /// Turn the method off, or on again.
  switchOnOff,
  remove,
}

/// What the buttons under a checked person do.
enum PersonDeed { addRole, signOut }

/// What Access › Sign-in asks for: one intent each.
sealed class SignInPick extends Equatable {
  const SignInPick();
}

/// A method is opened in the inspector.
final class PickMethod extends SignInPick {
  const PickMethod(this.id);

  final String id;

  @override
  List<Object?> get props => [id];
}

/// `Add`: a new method of [kind].
final class AddMethod extends SignInPick {
  const AddMethod(this.kind);

  final CompanyMethodKind kind;

  @override
  List<Object?> get props => [kind];
}

/// A row of the open method's inspector.
final class DoMethod extends SignInPick {
  const DoMethod(this.deed);

  final MethodDeed deed;

  @override
  List<Object?> get props => [deed];
}

/// The row [index] of the open method's map: its role is changed, or the
/// row goes.
final class ChangeMap extends SignInPick {
  const ChangeMap(this.index);

  final int index;

  @override
  List<Object?> get props => [index];
}

/// The row [index] of the open method's attribute mapping goes.
final class ChangeAttr extends SignInPick {
  const ChangeAttr(this.index);

  final int index;

  @override
  List<Object?> get props => [index];
}

/// Who may use a local account.
final class SetLocal extends SignInPick {
  const SetLocal(this.choice);

  final LocalChoice choice;

  @override
  List<Object?> get props => [choice];
}

/// `Give the role` of a request.
final class GiveRequest extends SignInPick {
  const GiveRequest(this.give);

  final GiveRole give;

  @override
  List<Object?> get props => [give];
}

/// `Decline` of the request [id].
final class DeclineRequest extends SignInPick {
  const DeclineRequest(this.id);

  final String id;

  @override
  List<Object?> get props => [id];
}

/// `Check a person` by [name].
final class CheckPerson extends SignInPick {
  const CheckPerson(this.name);

  final String name;

  @override
  List<Object?> get props => [name];
}

/// A button under the checked person.
final class DoPerson extends SignInPick {
  const DoPerson(this.deed);

  final PersonDeed deed;

  @override
  List<Object?> get props => [deed];
}

/// The by-hand [role] of the checked person goes.
final class DropHandRole extends SignInPick {
  const DropHandRole(this.role);

  final String role;

  @override
  List<Object?> get props => [role];
}

String _list(List<String> words) => words.join(', ');

/// The inspector of the method open in Access › Sign-in: every row the
/// gateway stores for it, its tests, its groups → roles, its removal.
DetailInspectorVm<SignInPick>? signInInspector(SignInAdminVm vm) {
  final m = vm.pickedMethod;
  if (m == null) {
    return null;
  }
  final s = S.current;
  final held = vm.busy ? s.signInBusy : (m.fromFile ? s.signInFromFile : null);
  final busy = vm.busy ? s.signInBusy : null;
  return DetailInspectorVm(
    eyebrow: m.kind.label,
    title: m.label,
    keyName: m.id,
    pill: !m.enabled
        ? StatusPillVm(label: s.signInOffPill, tone: Tone.warn)
        : m.fromFile
        ? StatusPillVm(label: s.signInFromFilePill, tone: Tone.neutral)
        : null,
    facts: [
      FactVm(label: s.signInRowLabel, value: m.label),
      ...switch (m) {
        OidcMethodVm() => [
          FactVm(
            label: s.signInRowIssuer,
            value: [
              m.issuer,
              if (m.discoveredAt case final t?)
                s.signInDiscovery(Formats.dateTime(t), m.keys ?? 0),
            ].join('\n'),
            mono: true,
          ),
          FactVm(label: s.signInRowClientId, value: m.clientId, mono: true),
          FactVm(label: s.signInRowSecret, value: m.secretLine),
          FactVm(
            label: s.signInRowRedirect,
            value: m.redirectUri ?? s.signInNoPublicUrl,
            mono: m.redirectUri != null,
          ),
          FactVm(label: s.signInRowScopes, value: m.scopes.join(' ')),
          FactVm(
            label: s.signInRowClaims,
            value: s.signInClaims(m.nameClaim, m.groupsClaim),
          ),
          FactVm(
            label: s.signInRowRecheck,
            value: s.signInRecheck(m.recheckH, m.reauthDays),
          ),
          if (m.caSet) FactVm(label: s.signInRowCa, value: s.signInCaSet),
          FactVm(
            label: s.signInRowAttrs,
            value: m.attributes.isEmpty
                ? s.signInAttrsNone
                : '${s.signInAttrsFrom(m.attributes.length, m.attrFrom.label)}'
                      '\n${s.signInAttrsMemory}',
          ),
          if (m.attributes.any((a) => a.kind == .image))
            FactVm(
              label: s.signInRowPictureHosts,
              value: m.pictureHosts.isEmpty
                  ? s.signInPictureHostsNone
                  : m.pictureHosts.join('\n'),
              mono: m.pictureHosts.isNotEmpty,
            ),
        ],
        LdapMethodVm() => [
          FactVm(
            label: s.signInRowServers,
            value: m.urls.join('\n'),
            mono: true,
          ),
          FactVm(label: s.signInRowTls, value: m.tls.word),
          FactVm(
            label: s.signInRowCa,
            value: m.caSet ? s.signInCaSet : s.signInCaSystem,
          ),
          FactVm(label: s.signInRowBindDn, value: m.bindDn, mono: true),
          FactVm(label: s.signInRowBindPassword, value: m.secretLine),
          FactVm(label: s.signInRowUserBase, value: m.userBase, mono: true),
          FactVm(
            label: s.signInRowUserFilter,
            value: m.userFilter.isEmpty ? s.signInFilterDefault : m.userFilter,
            mono: m.userFilter.isNotEmpty,
          ),
          FactVm(
            label: s.signInRowGroups,
            value: [
              m.groups.label,
              if (m.nested) s.signInGroupsNested,
              ?m.groupBase,
            ].join(' · '),
          ),
          FactVm(
            label: s.signInRowTimeout,
            value: s.signInTimeout(m.timeoutS, m.reauthDays),
          ),
          FactVm(
            label: s.signInRowAttrs,
            value: m.attributes.isEmpty
                ? s.signInAttrsNone
                : '${m.attributes.length}\n${s.signInAttrsMemory}',
          ),
        ],
      },
    ],
    groups: [
      ActionGroupVm(
        label: s.signInGroupConnection,
        actions: [
          ActionRowVm(
            id: const DoMethod(.edit),
            icon: AppIcon.actionEdit,
            title: s.signInEdit,
            description: s.signInEditNote,
            disabledReason: held,
          ),
          ActionRowVm(
            id: const DoMethod(.replaceSecret),
            icon: AppIcon.actionKey,
            title: switch (m.kind) {
              .oidc => s.signInReplaceSecret,
              .ldap => s.signInReplacePassword,
            },
            description: s.signInReplaceNote,
            disabledReason: held,
          ),
          if (m case OidcMethodVm(redirectUri: final _?))
            ActionRowVm(
              id: const DoMethod(.copyRedirect),
              icon: AppIcon.uiCopy,
              title: s.signInCopyRedirect,
              description: s.signInCopyRedirectNote,
            ),
        ],
      ),
      ActionGroupVm(
        label: s.signInGroupTest,
        actions: [
          ActionRowVm(
            id: const DoMethod(.test),
            icon: AppIcon.actionPlay,
            title: s.signInTestConnection,
            description: s.signInTestConnectionNote,
            disabledReason: busy,
          ),
          switch (m.kind) {
            .ldap => ActionRowVm(
              id: const DoMethod(.testUser),
              icon: AppIcon.uiProfile,
              title: s.signInTestUser,
              description: s.signInTestUserNote,
              disabledReason: busy,
            ),
            .oidc => ActionRowVm(
              id: const DoMethod(.testAsYou),
              icon: AppIcon.uiProfile,
              title: s.signInTestAsYou,
              description: s.signInTestAsYouNote,
              disabledReason: busy,
            ),
          },
        ],
      ),
      ActionGroupVm(
        label: s.signInGroupMap,
        actions: [
          for (final (i, r) in m.roleMap.indexed)
            ActionRowVm(
              id: ChangeMap(i),
              icon: AppIcon.actionGrant,
              title: s.signInMapRow(r.group, r.role),
              description: vm.sysRoles.contains(r.role)
                  ? s.signInReachesSys
                  : null,
              tone: vm.sysRoles.contains(r.role) ? Tone.bad : Tone.neutral,
              disabledReason: held,
            ),
          ActionRowVm(
            id: const DoMethod(.mapGroup),
            icon: AppIcon.uiAdd,
            title: s.signInMapGroup,
            description: s.signInMapNote,
            disabledReason: held,
          ),
        ],
      ),
      ActionGroupVm(
        label: s.signInGroupAttrs,
        actions: [
          for (final (i, a) in m.attributes.indexed)
            ActionRowVm(
              id: ChangeAttr(i),
              icon: AppIcon.uiProfile,
              title: s.signInAttrRow(a.name, a.source),
              description: s.signInAttrRowNote(
                [
                  a.kind.label,
                  if (a.change != .none) a.change.label,
                ].join(', '),
              ),
              disabledReason: held,
            ),
          ActionRowVm(
            id: const DoMethod(.mapAttribute),
            icon: AppIcon.uiAdd,
            title: s.signInAttrAdd,
            description: s.signInAttrAddNote,
            disabledReason: held,
          ),
          ActionRowVm(
            id: const DoMethod(.suggestAttributes),
            icon: AppIcon.uiFile,
            title: s.signInAttrSuggest,
            description: s.signInAttrSuggestNote,
            disabledReason: held,
          ),
          if (m.kind == .oidc)
            ActionRowVm(
              id: const DoMethod(.attributeSource),
              icon: AppIcon.actionEdit,
              title: s.signInAttrSource,
              description: s.signInAttrSourceNote,
              disabledReason: held,
            ),
        ],
      ),
      ActionGroupVm(
        label: S.current.groupRun,
        actions: [
          ActionRowVm(
            id: const DoMethod(.switchOnOff),
            icon: m.enabled ? AppIcon.actionStop : AppIcon.actionPlay,
            title: m.enabled ? s.signInTurnOff : s.signInTurnOn,
            description: m.enabled ? s.signInTurnOffNote : s.signInTurnOnNote,
            tone: m.enabled ? Tone.warn : Tone.neutral,
            disabledReason: held,
          ),
        ],
      ),
      ActionGroupVm(
        label: S.current.groupRemove,
        actions: [
          ActionRowVm(
            id: const DoMethod(.remove),
            icon: AppIcon.actionTrash,
            title: s.signInRemove,
            description: s.signInRemoveNote,
            code: 'DELETE',
            tone: Tone.bad,
            disabledReason: held,
          ),
        ],
      ),
    ],
  );
}

/// Access › Sign-in (board *SignInMethods*): the company sign-in methods,
/// what the last test found, who may use a local account, the requests
/// for access, and *Check a person*. The open method's rows are in the
/// inspector ([signInInspector]).
class SignInAdmin extends StatelessWidget {
  const SignInAdmin({required this.vm, required this.onPick, super.key});

  final SignInAdminVm vm;
  final ValueChanged<SignInPick> onPick;

  String? get _held => vm.busy ? S.current.signInBusy : null;

  Widget _methods() => RowTable<String>(
    columns: [
      ColumnVm(S.current.signInColKind),
      ColumnVm(S.current.signInRowLabel, flex: 3),
      ColumnVm(S.current.signInColGroups),
      ColumnVm(S.current.signInColSecret, flex: 2),
    ],
    rows: [
      for (final m in vm.methods)
        RowVm(
          id: m.id,
          selected: m.id == vm.picked,
          cells: [
            CellVm(title: m.kind.tile, monospace: true),
            CellVm(
              title: m.label,
              strong: true,
              tag: m.enabled ? null : S.current.signInOffTag,
            ),
            CellVm(title: '${m.roleMap.length}', monospace: true),
            CellVm(
              title: m.secretLine,
              tone: m.secretSet ? Tone.neutral : Tone.warn,
            ),
          ],
        ),
    ],
    onTap: (id) => onPick(PickMethod(id)),
    empty: vm.loading ? S.current.signInLoading : S.current.signInNoMethods,
    rowHeight: AppSizes.accessRow,
  );

  Widget _local() {
    final directory = vm.directory;
    ChoiceCardVm<LocalChoice> card(
      LocalChoice id,
      String title,
      String detail, {
      String? refused,
      String? note,
    }) => ChoiceCardVm(
      id: id,
      title: title,
      detail: detail,
      selected: vm.local == id,
      refused: refused,
      note: note,
      noteTone: Tone.warn,
      radio: true,
    );
    final cards = [
      card(
        .everyone,
        S.current.signInLocalEveryone,
        S.current.signInLocalEveryoneNote,
      ),
      card(
        .adminsOnly,
        S.current.signInLocalAdmins,
        S.current.signInLocalAdminsNote,
      ),
      card(
        .nobody,
        S.current.signInLocalNobody,
        S.current.signInLocalNobodyNote,
        refused: directory == null && vm.local != .nobody
            ? S.current.signInLocalNobodyRefused
            : null,
        note: directory == null
            ? null
            : S.current.signInLocalNobodyWarning(directory, vm.site),
      ),
    ];
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        for (final c in cards)
          ChoiceCard<LocalChoice>(
            vm: c,
            onTap: c.refused != null || c.selected || vm.busy
                ? null
                : () => onPick(SetLocal(c.id)),
          ),
      ],
    );
  }

  Widget _requests(BuildContext context) => Column(
    crossAxisAlignment: .stretch,
    spacing: AppSpacing.sm,
    children: [
      if (vm.requests.isEmpty)
        Text(
          S.current.signInNoRequests,
          style: TextStyle(
            fontSize: FontSizes.md,
            color: context.colors.text3,
          ),
        ),
      for (final r in vm.requests)
        AccessRequestCard(
          key: ValueKey(r.id),
          vm: r,
          roles: vm.roles,
          sysRoles: vm.sysRoles,
          disabledReason: _held,
          onGive: (g) => onPick(GiveRequest(g)),
          onDecline: (id) => onPick(DeclineRequest(id)),
        ),
    ],
  );

  static String _end(DateTime? until) => switch (until) {
    final t? => S.current.signInUntil(Formats.shortDate(t)),
    null => S.current.signInNoEnd,
  };

  Widget _person(BuildContext context) {
    final p = vm.person;
    final s = S.current;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.md,
      children: [
        _PersonField(
          name: p?.name,
          disabledReason: _held,
          onCheck: (name) => onPick(CheckPerson(name)),
        ),
        if (p != null) ...[
          FactGrid(
            facts: [
              FactVm(
                label: s.signInPersonSource,
                value: [
                  if (p.local) s.signInSourceLocal else p.source,
                  if (p.disabled) s.userDisabled,
                  if (p.signedIn case final t?)
                    s.signInLastSignIn(Formats.dateTime(t)),
                  if (p.checked case final t?)
                    s.signInCheckedAgain(Formats.dateTime(t)),
                ].join(' · '),
              ),
              if (!p.local) ...[
                FactVm(
                  label: s.signInPersonGroups,
                  value: groupNames(p.groups),
                  tip: groupsTip(p.groups),
                ),
                FactVm(
                  label: s.signInPersonFromGroups,
                  value: _list(p.groupRoles),
                ),
                FactVm(
                  label: s.signInPersonByHand,
                  value: [
                    for (final h in p.byHand)
                      s.signInHandRole(
                        h.role,
                        h.by,
                        h.at == null ? '' : Formats.shortDate(h.at!),
                        _end(h.until),
                      ),
                  ].join('\n'),
                ),
              ],
              FactVm(label: s.signInPersonEffective, value: _list(p.roles)),
              FactVm(
                label: s.colDevices,
                value: '${p.devices}',
                mono: true,
              ),
            ],
          ),
          if (p.attrs case final a?) ...[
            Text(
              s.attrsTitle,
              style: TextStyle(
                fontSize: FontSizes.sm,
                fontWeight: FontWeight.w600,
                color: context.colors.text3,
              ),
            ),
            IdentityAttrs(vm: a),
          ],
          Wrap(
            spacing: AppSpacing.sm,
            runSpacing: AppSpacing.sm,
            children: [
              if (!p.local) ...[
                Button.secondary(
                  label: s.signInAddHandRole,
                  icon: AppIcon.uiAdd,
                  disabledReason: _held,
                  onPressed: vm.busy
                      ? null
                      : () => onPick(const DoPerson(.addRole)),
                ),
                for (final h in p.byHand)
                  Button.quiet(
                    label: s.signInDropHandRole(h.role),
                    disabledReason: _held,
                    onPressed: vm.busy
                        ? null
                        : () => onPick(DropHandRole(h.role)),
                  ),
              ],
              Button.danger(
                label: s.signInSignOutEverywhere,
                disabledReason: _held,
                onPressed: vm.busy
                    ? null
                    : () => onPick(const DoPerson(.signOut)),
              ),
            ],
          ),
        ],
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    if (vm.locked) {
      return Notice(
        vm: NoticeVm(message: s.signInAdminsOnly, tone: Tone.neutral),
      );
    }
    final test = vm.test;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.md,
      children: [
        Text(
          s.signInAdminNote(vm.site),
          style: TextStyle(fontSize: FontSizes.sm, color: c.text3),
        ),
        SectionCard(
          title: s.signInMethodsTitle,
          description: s.signInMethodsNote,
          child: _methods(),
        ),
        if (test != null)
          SectionCard(
            title: s.signInTestOf(vm.testOf),
            child: SignInTestCard(
              vm: test,
              onSignIn: () => onPick(const DoMethod(.testAsYou)),
            ),
          ),
        SectionCard(
          title: s.signInLocalTitle,
          child: _local(),
        ),
        SectionCard(
          title: s.signInRequestsTitle(vm.openRequests),
          footer: s.signInRequestsNote,
          child: _requests(context),
        ),
        SectionCard(
          title: s.signInCheckPerson,
          description: s.signInCheckPersonNote,
          footer: s.signInCheckPersonFooter,
          child: _person(context),
        ),
      ],
    );
  }
}

/// The name of *Check a person* and its button.
class _PersonField extends StatefulWidget {
  const _PersonField({
    required this.onCheck,
    this.name,
    this.disabledReason,
  });

  /// The person shown, if any.
  final String? name;
  final String? disabledReason;
  final ValueChanged<String> onCheck;

  @override
  State<_PersonField> createState() => _PersonFieldState();
}

class _PersonFieldState extends State<_PersonField> {
  late String _name = widget.name ?? '';

  void _check() {
    final name = _name.trim();
    if (name.isNotEmpty && widget.disabledReason == null) {
      widget.onCheck(name);
    }
  }

  @override
  Widget build(BuildContext context) => Row(
    spacing: AppSpacing.sm,
    children: [
      SizedBox(
        width: AppSizes.personField,
        child: InputFormField(
          labelText: S.current.signInPersonName,
          vm: FieldVm(
            value: widget.name,
            onChanged: (v) => setState(() => _name = v ?? ''),
          ),
          onFieldSubmitted: (_) => _check(),
        ),
      ),
      Button.secondary(
        label: S.current.signInCheck,
        disabledReason: widget.disabledReason,
        onPressed: _name.trim().isEmpty || widget.disabledReason != null
            ? null
            : _check,
      ),
    ],
  );
}
