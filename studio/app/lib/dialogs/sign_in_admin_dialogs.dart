import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/sign_in_admin/actions/answer_access_request_action.dart';
import 'package:business/redux/sign_in_admin/actions/check_person_action.dart';
import 'package:business/redux/sign_in_admin/actions/save_sign_in_method_action.dart';
import 'package:business/redux/sign_in_admin/actions/select_sign_in_method_action.dart';
import 'package:business/redux/sign_in_admin/actions/set_hand_role_action.dart';
import 'package:business/redux/sign_in_admin/actions/set_local_mode_action.dart';
import 'package:business/redux/sign_in_admin/actions/sign_out_person_action.dart';
import 'package:business/redux/sign_in_admin/actions/test_sign_in_method_action.dart';
import 'package:business/redux/sso_attempt/actions/start_sso_action.dart';
import 'package:business/wyrm/attr_presets.dart';
import 'package:flutter/services.dart' show Clipboard, ClipboardData;
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/containers/access_request_card.dart';
import 'package:ui/containers/attr_words.dart';
import 'package:ui/containers/sign_in_admin.dart';
import 'package:ui/forms/action_form.dart';
import 'package:ui/forms/param_form.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/overlays/panel_dialog.dart';
import 'package:ui/theme/sizes.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../common/app_store.dart';
import '../common/forms.dart';
import '../mappers/attr_mappers.dart';
import '../mappers/sign_in_admin_mappers.dart';

// The forms and confirmations of Access › Sign-in (company-signin.md §2).
// Each ends in one action. A method and its map are saved at once (Access
// has no *Review and apply*); the gateway asks for a fresh confirmation
// when step-up is on, inside the action's call.

/// A field of the forms of Access › Sign-in, by the id the form keys it
/// with.
enum SignInField {
  id,
  label,
  issuer,
  clientId,
  secret,
  scopes,
  nameClaim,
  groupsClaim,
  recheckH,
  reauthDays,
  caPem,
  urls,
  tls,
  bindDn,
  userBase,
  userFilter,
  groupsBy,
  nested,
  groupBase,
  timeoutS,
  user,
  group,
  role,
  period,
  attrName,
  attrFrom,
  attrType,
  attrField,
  attrTransform,
  attrPreset,
  attrSource,
  pictureHosts;

  /// The text the form gave for this field, trimmed; empty for none.
  String textIn(Map<String, ParamValue> values) => switch (values[name]) {
    TextValue(:final text) => text.trim(),
    NumberValue(:final value) => '$value',
    _ => '',
  };

  /// The secret the form gave for this field, exactly as typed; null for
  /// none.
  String? secretIn(Map<String, ParamValue> values) => switch (values[name]) {
    TextValue(:final text) when text.isNotEmpty => text,
    _ => null,
  };

  /// The whole number the form gave for this field, or [otherwise].
  int intIn(Map<String, ParamValue> values, int otherwise) =>
      switch (values[name]) {
        NumberValue(:final value) => value.round(),
        TextValue(:final text) => int.tryParse(text.trim()) ?? otherwise,
        _ => otherwise,
      };

  /// The switch of this field, or [otherwise].
  bool flagIn(Map<String, ParamValue> values, {required bool otherwise}) =>
      switch (values[name]) {
        FlagValue(:final on) => on,
        _ => otherwise,
      };

  /// The words of this field, split at spaces, commas and line ends.
  List<String> wordsIn(Map<String, ParamValue> values) => [
    for (final w in textIn(values).split(RegExp(r'[\s,]+')))
      if (w.isNotEmpty) w,
  ];
}

/// The selectors over the store's state now.
class _Sel with Selectors, StateAlone {
  _Sel(this.state);

  @override
  final AppState state;
}

Future<void> _form(
  BuildContext context,
  String title,
  List<ParamFieldVm> fields,
  ReduxAction<AppState>? Function(Map<String, ParamValue> values) make,
) {
  final store = AppStore.of(context);
  return showDialog<void>(
    context: context,
    builder: (dialog) => PanelDialog(
      title: title,
      width: AppSizes.formDialog,
      child: ActionForm(
        fields: fields,
        submit: title,
        onSubmit: (v) => switch (make(v)) {
          final action? => sendForm(
            store.dispatchAndWait(action),
            fields: {for (final f in SignInField.values) f.name: f.name},
            onOk: () {
              if (dialog.mounted) {
                Navigator.of(dialog).pop();
              }
            },
          ),
          null => null,
        },
      ),
    ),
  );
}

ParamFieldVm _text(
  SignInField f,
  String label, {
  String? value,
  String? hint,
  bool required = true,
  ParamKind kind = ParamKind.text,
}) => ParamFieldVm(
  id: f.name,
  label: label,
  kind: kind,
  value: ParamValue.text(value),
  hint: hint,
  required: required,
  onChanged: (_) {},
);

ParamFieldVm _number(SignInField f, String label, int value) => ParamFieldVm(
  id: f.name,
  label: label,
  kind: ParamKind.number,
  value: NumberValue(value),
  required: true,
  onChanged: (_) {},
);

ParamFieldVm _secret(SignInField f, String label, {bool required = true}) =>
    ParamFieldVm(
      id: f.name,
      label: label,
      kind: ParamKind.secret,
      required: required,
      onChanged: (_) {},
    );

ParamFieldVm _choice(
  SignInField f,
  String label,
  List<String> choices, {
  String? value,
  Map<String, String> labels = const {},
}) => ParamFieldVm(
  id: f.name,
  label: label,
  kind: ParamKind.choice,
  choices: choices,
  choiceLabels: labels,
  value: ParamValue.text(value),
  required: true,
  onChanged: (_) {},
);

T _named<T extends Enum>(List<T> values, String name, T otherwise) =>
    values.where((v) => v.name == name).firstOrNull ?? otherwise;

/// The rows of an OpenID Connect method but its id and secret.
List<ParamFieldVm> _oidcRows(OidcMethodRecord m) => [
  _text(SignInField.label, S.current.signInRowLabel, value: m.label),
  _text(SignInField.issuer, S.current.signInRowIssuer, value: m.issuer),
  _text(SignInField.clientId, S.current.signInRowClientId, value: m.clientId),
  _text(
    SignInField.scopes,
    S.current.signInRowScopes,
    value: m.scopes.join(' '),
  ),
  _text(
    SignInField.nameClaim,
    S.current.signInRowNameClaim,
    value: m.nameClaim,
  ),
  _text(
    SignInField.groupsClaim,
    S.current.signInRowGroupsClaim,
    value: m.groupsClaim,
  ),
  _number(SignInField.recheckH, S.current.signInRowRecheckH, m.recheckH),
  _number(SignInField.reauthDays, S.current.signInRowReauthDays, m.reauthDays),
  _text(
    SignInField.caPem,
    S.current.signInRowCaPem,
    value: m.caPem,
    required: false,
    kind: ParamKind.textarea,
  ),
];

String? _orNull(String s) => s.isEmpty ? null : s;

OidcMethodRecord _oidcOf(OidcMethodRecord m, Map<String, ParamValue> v) =>
    m.copyWith(
      label: SignInField.label.textIn(v),
      issuer: SignInField.issuer.textIn(v),
      clientId: SignInField.clientId.textIn(v),
      scopes: SignInField.scopes.wordsIn(v),
      nameClaim: SignInField.nameClaim.textIn(v),
      groupsClaim: SignInField.groupsClaim.textIn(v),
      recheckH: SignInField.recheckH.intIn(v, m.recheckH),
      reauthDays: SignInField.reauthDays.intIn(v, m.reauthDays),
      caPem: _orNull(SignInField.caPem.textIn(v)),
    );

/// The rows of an LDAP method but its id and password.
List<ParamFieldVm> _ldapRows(LdapMethodRecord m) => [
  _text(SignInField.label, S.current.signInRowLabel, value: m.label),
  _text(
    SignInField.urls,
    S.current.signInRowServers,
    value: m.urls.join('\n'),
    hint: S.current.signInServersHint,
    kind: ParamKind.textarea,
  ),
  _choice(
    SignInField.tls,
    S.current.signInRowTls,
    [for (final t in LdapTls.values) t.name],
    value: m.tls.name,
    labels: {for (final t in LdapTls.values) t.name: t.ui.word},
  ),
  _text(
    SignInField.caPem,
    S.current.signInRowCaPem,
    value: m.caPem,
    required: false,
    kind: ParamKind.textarea,
  ),
  _text(SignInField.bindDn, S.current.signInRowBindDn, value: m.bindDn),
  _text(SignInField.userBase, S.current.signInRowUserBase, value: m.userBase),
  _text(
    SignInField.userFilter,
    S.current.signInRowUserFilter,
    value: m.userFilter,
    hint: S.current.signInFilterHint,
    required: false,
  ),
  _choice(
    SignInField.groupsBy,
    S.current.signInRowGroupsBy,
    [for (final g in LdapGroupsBy.values) g.name],
    value: m.groups.name,
    labels: {for (final g in LdapGroupsBy.values) g.name: g.ui.label},
  ),
  ParamFieldVm(
    id: SignInField.nested.name,
    label: S.current.signInRowNested,
    kind: ParamKind.toggle,
    value: FlagValue(on: m.nested),
    onChanged: (_) {},
  ),
  _text(
    SignInField.groupBase,
    S.current.signInRowGroupBase,
    value: m.groupBase,
    required: false,
  ),
  _number(SignInField.timeoutS, S.current.signInRowTimeoutS, m.timeoutS),
  _number(SignInField.reauthDays, S.current.signInRowReauthDays, m.reauthDays),
];

LdapMethodRecord _ldapOf(LdapMethodRecord m, Map<String, ParamValue> v) =>
    m.copyWith(
      label: SignInField.label.textIn(v),
      urls: SignInField.urls.wordsIn(v),
      tls: _named(LdapTls.values, SignInField.tls.textIn(v), m.tls),
      caPem: _orNull(SignInField.caPem.textIn(v)),
      bindDn: SignInField.bindDn.textIn(v),
      userBase: SignInField.userBase.textIn(v),
      userFilter: SignInField.userFilter.textIn(v),
      groups: _named(
        LdapGroupsBy.values,
        SignInField.groupsBy.textIn(v),
        m.groups,
      ),
      nested: SignInField.nested.flagIn(v, otherwise: m.nested),
      groupBase: _orNull(SignInField.groupBase.textIn(v)),
      timeoutS: SignInField.timeoutS.intIn(v, m.timeoutS),
      reauthDays: SignInField.reauthDays.intIn(v, m.reauthDays),
    );

/// A new OpenID Connect method before its form is filled, with the
/// gateway's defaults.
OidcMethodRecord _blankOidc(String id) => OidcMethodRecord(
  id: id,
  label: '',
  issuer: '',
  clientId: '',
  scopes: const ['openid', 'profile', 'email'],
);

/// A new LDAP method before its form is filled, with the gateway's
/// defaults.
LdapMethodRecord _blankLdap(String id) =>
    LdapMethodRecord(id: id, label: '', bindDn: '', userBase: '');

/// `Add OpenID Connect` / `Add LDAP`: every row of the method with its id
/// and its secret, which a new method needs.
Future<void> _add(BuildContext context, CompanyMethodKind kind) {
  final id = _text(SignInField.id, S.current.signInRowId);
  switch (kind) {
    case CompanyMethodKind.oidc:
      final blank = _blankOidc('');
      return _form(
        context,
        S.current.signInAddOidc,
        [
          id,
          ..._oidcRows(blank).take(3),
          _secret(SignInField.secret, S.current.signInRowSecret),
          ..._oidcRows(blank).skip(3),
        ],
        (v) => SaveSignInMethodAction.create(
          _oidcOf(blank.copyWith(id: SignInField.id.textIn(v)), v),
          secret: SignInField.secret.secretIn(v),
        ),
      );
    case CompanyMethodKind.ldap:
      final blank = _blankLdap('');
      return _form(
        context,
        S.current.signInAddLdap,
        [
          id,
          ..._ldapRows(blank).take(5),
          _secret(SignInField.secret, S.current.signInRowBindPassword),
          ..._ldapRows(blank).skip(5),
        ],
        (v) => SaveSignInMethodAction.create(
          _ldapOf(blank.copyWith(id: SignInField.id.textIn(v)), v),
          secret: SignInField.secret.secretIn(v),
        ),
      );
  }
}

/// The method with its map as [rows].
SignInMethodRecord _mapped(SignInMethodRecord m, List<RoleMapRow> rows) =>
    switch (m) {
      final OidcMethodRecord o => o.copyWith(roleMap: rows),
      final LdapMethodRecord l => l.copyWith(roleMap: rows),
    };

/// No role in the role choice of a mapped group: the row goes.
const _noRole = '-';

/// The method with its attribute mapping as [a] (ADR 0061); a mapping with
/// no row is none.
SignInMethodRecord _withAttrs(SignInMethodRecord m, AttrMapping? a) {
  final kept = a == null || a.rows.isEmpty ? null : a;
  return switch (m) {
    final OidcMethodRecord o => o.copyWith(attributes: kept),
    final LdapMethodRecord l => l.copyWith(attributes: kept),
  };
}

/// `Add an attribute`: a name, where it comes from, its type; for OIDC the
/// key of an object claim; a transform.
Future<void> _mapAttribute(BuildContext context, SignInMethodRecord m) => _form(
  context,
  S.current.signInAttrAdd,
  [
    _text(SignInField.attrName, S.current.signInFieldAttrName),
    _text(SignInField.attrFrom, S.current.signInFieldAttrFrom),
    _choice(
      SignInField.attrType,
      S.current.signInFieldAttrType,
      [for (final k in AttrKind.values) k.name],
      value: AttrKind.text.name,
      labels: {for (final k in AttrKind.values) k.name: k.label},
    ),
    if (m.kind == SignInKind.oidc)
      _text(
        SignInField.attrField,
        S.current.signInFieldAttrField,
        required: false,
      ),
    _choice(
      SignInField.attrTransform,
      S.current.signInFieldAttrTransform,
      [for (final c in AttrChange.values) c.name],
      value: AttrChange.none.name,
      labels: {for (final c in AttrChange.values) c.name: c.label},
    ),
  ],
  (v) {
    final row = AttrRow(
      name: SignInField.attrName.textIn(v),
      from: SignInField.attrFrom.textIn(v),
      type: _named(
        AttrKind.values,
        SignInField.attrType.textIn(v),
        AttrKind.text,
      ).wire,
      field: _orNull(SignInField.attrField.textIn(v)),
      transform: _named(
        AttrChange.values,
        SignInField.attrTransform.textIn(v),
        AttrChange.none,
      ).wire,
    );
    final a = m.attributes ?? const AttrMapping();
    return SaveSignInMethodAction.edit(
      _withAttrs(m, a.copyWith(rows: [...a.rows, row])),
    );
  },
);

/// `Suggest for a provider`: the usual rows of a provider of this kind.
Future<void> _suggestAttributes(BuildContext context, SignInMethodRecord m) {
  final presets = AttrPreset.of(m.kind);
  return _form(
    context,
    S.current.signInAttrSuggest,
    [
      _choice(
        SignInField.attrPreset,
        S.current.signInFieldAttrPreset,
        [for (final p in presets) p.name],
        value: presets.first.name,
        labels: {for (final p in presets) p.name: p.ui.label},
      ),
    ],
    (v) {
      final p = _named(
        presets,
        SignInField.attrPreset.textIn(v),
        presets.first,
      );
      return SaveSignInMethodAction.edit(_withAttrs(m, p.addTo(m.attributes)));
    },
  );
}

/// OIDC: `Where attributes come from`: the ID token or UserInfo, and the
/// hosts a picture may be fetched from.
Future<void> _attributeSource(BuildContext context, SignInMethodRecord m) {
  final a = m.attributes ?? const AttrMapping();
  return _form(
    context,
    S.current.signInAttrSource,
    [
      _choice(
        SignInField.attrSource,
        S.current.signInFieldAttrSource,
        [for (final f in AttrFrom.values) f.name],
        value: a.from.ui.name,
        labels: {for (final f in AttrFrom.values) f.name: f.label},
      ),
      _text(
        SignInField.pictureHosts,
        S.current.signInFieldPictureHosts,
        value: a.pictureHosts.join('\n'),
        hint: S.current.signInPictureHostsHint,
        required: false,
        kind: ParamKind.textarea,
      ),
    ],
    (v) => SaveSignInMethodAction.edit(
      _withAttrs(
        m,
        a.copyWith(
          from: _named(
            AttrFrom.values,
            SignInField.attrSource.textIn(v),
            a.from.ui,
          ).wire,
          pictureHosts: SignInField.pictureHosts.wordsIn(v),
        ),
      ),
    ),
  );
}

/// The row [index] of the attribute mapping of [m] goes, once confirmed.
Future<void> _removeAttribute(
  BuildContext context,
  SignInMethodRecord m,
  int index,
) async {
  final a = m.attributes;
  final row = a?.rows.elementAtOrNull(index);
  if (a == null || row == null) {
    return;
  }
  final store = AppStore.of(context);
  if (await ConfirmDialog.ask(
    context,
    title: S.current.signInAttrRemoveTitle(row.name),
    message: S.current.signInAttrRemoveNote,
    confirm: S.current.remove,
    cancel: S.current.cancel,
  )) {
    await store.dispatchAndWait(
      SaveSignInMethodAction.edit(
        _withAttrs(
          m,
          a.copyWith(
            rows: [
              for (final (i, r) in a.rows.indexed)
                if (i != index) r,
            ],
          ),
        ),
      ),
    );
  }
}

Future<void> _method(
  BuildContext context,
  SignInMethodRecord m,
  MethodDeed deed,
  List<String> roles,
) async {
  final store = AppStore.of(context);
  switch (deed) {
    case MethodDeed.edit:
      await _form(
        context,
        S.current.signInEdit,
        switch (m) {
          final OidcMethodRecord o => _oidcRows(o),
          final LdapMethodRecord l => _ldapRows(l),
        },
        (v) => SaveSignInMethodAction.edit(switch (m) {
          final OidcMethodRecord o => _oidcOf(o, v),
          final LdapMethodRecord l => _ldapOf(l, v),
        }),
      );
    case MethodDeed.replaceSecret:
      final title = switch (m.kind) {
        SignInKind.oidc => S.current.signInReplaceSecret,
        SignInKind.ldap => S.current.signInReplacePassword,
      };
      await _form(
        context,
        title,
        [
          _secret(SignInField.secret, switch (m.kind) {
            SignInKind.oidc => S.current.signInRowSecret,
            SignInKind.ldap => S.current.signInRowBindPassword,
          }),
        ],
        // The stored rows as they are, with the new secret: it is set at
        // once.
        (v) => switch (SignInField.secret.secretIn(v)) {
          final secret? => SaveSignInMethodAction.edit(m, secret: secret),
          null => null,
        },
      );
    case MethodDeed.copyRedirect:
      if (m case OidcMethodRecord(:final redirectUri?)) {
        await Clipboard.setData(ClipboardData(text: redirectUri));
      }
    case MethodDeed.test:
      await store.dispatchAndWait(TestSignInMethodAction(m.id));
    case MethodDeed.testUser:
      await _form(
        context,
        S.current.signInTestUser,
        [
          _text(SignInField.user, S.current.signInPersonName),
          _secret(
            SignInField.secret,
            S.current.signInTestPassword,
            required: false,
          ),
        ],
        (v) => TestSignInMethodAction(
          m.id,
          user: SignInField.user.textIn(v),
          password: SignInField.secret.secretIn(v),
        ),
      );
    case MethodDeed.testAsYou:
      await store.dispatchAndWait(
        StartSsoAction(m.id, purpose: SsoPurpose.test),
      );
    case MethodDeed.mapGroup:
      await _form(
        context,
        S.current.signInMapGroup,
        [
          _text(SignInField.group, S.current.signInMapGroupField),
          _choice(SignInField.role, S.current.signInFieldRole, roles),
        ],
        (v) => SaveSignInMethodAction.edit(
          _mapped(m, [
            ...m.roleMap,
            RoleMapRow(
              group: SignInField.group.textIn(v),
              role: SignInField.role.textIn(v),
            ),
          ]),
        ),
      );
    case MethodDeed.mapAttribute:
      await _mapAttribute(context, m);
    case MethodDeed.suggestAttributes:
      await _suggestAttributes(context, m);
    case MethodDeed.attributeSource:
      await _attributeSource(context, m);
    case MethodDeed.switchOnOff:
      final on = !m.enabled;
      if (on ||
          await ConfirmDialog.ask(
            context,
            title: S.current.signInTurnOffTitle(m.label),
            message: S.current.signInTurnOffNote,
            confirm: S.current.signInTurnOffConfirm,
            cancel: S.current.cancel,
          )) {
        await store.dispatchAndWait(
          SaveSignInMethodAction.edit(switch (m) {
            final OidcMethodRecord o => o.copyWith(enabled: on),
            final LdapMethodRecord l => l.copyWith(enabled: on),
          }),
        );
      }
    case MethodDeed.remove:
      if (await ConfirmDialog.ask(
        context,
        title: S.current.signInRemoveTitle(m.label),
        message: S.current.signInRemoveNote,
        confirm: S.current.remove,
        cancel: S.current.cancel,
      )) {
        await store.dispatchAndWait(SaveSignInMethodAction.remove(m.id));
      }
  }
}

/// The row [index] of the map of [m]: another role, or no role (the row
/// goes).
Future<void> _changeMap(
  BuildContext context,
  SignInMethodRecord m,
  int index,
  List<String> roles,
) async {
  final row = m.roleMap.elementAtOrNull(index);
  if (row == null) {
    return;
  }
  await _form(
    context,
    S.current.signInMapEdit(row.group),
    [
      _choice(
        SignInField.role,
        S.current.signInFieldRole,
        [...roles, _noRole],
        value: row.role,
        labels: {_noRole: S.current.signInMapRemoveChoice},
      ),
    ],
    (v) {
      final role = SignInField.role.textIn(v);
      return SaveSignInMethodAction.edit(
        _mapped(m, [
          for (final (i, r) in m.roleMap.indexed)
            if (i != index)
              r
            else if (role != _noRole)
              RoleMapRow(group: r.group, role: role),
        ]),
      );
    },
  );
}

/// What Access › Sign-in asked for: a form, a confirmation or the change
/// at once, then one action.
Future<void> signInPick(BuildContext context, SignInPick pick) async {
  final store = AppStore.of(context);
  final s = _Sel(store.state);
  final admin = s.signInAdmin;
  final roles = s.access.roleNames;
  final open = admin.methods.where((m) => m.id == admin.selected).firstOrNull;
  switch (pick) {
    case PickMethod(:final id):
      await store.dispatchAndWait(SelectSignInMethodAction(id));
    case AddMethod(:final kind):
      await _add(context, kind);
    case DoMethod(:final deed):
      // The test's own button tests the method tested, the inspector's
      // rows the open one.
      final m = deed == MethodDeed.testAsYou && open == null
          ? admin.methods.where((m) => m.id == admin.testOf).firstOrNull
          : open;
      if (m != null) {
        await _method(context, m, deed, roles);
      }
    case ChangeMap(:final index):
      if (open != null) {
        await _changeMap(context, open, index, roles);
      }
    case ChangeAttr(:final index):
      if (open != null) {
        await _removeAttribute(context, open, index);
      }
    case SetLocal(:final choice):
      await store.dispatchAndWait(SetLocalModeAction(choice.mode));
    case GiveRequest(:final give):
      final r = admin.requests.where((r) => r.id == give.id).firstOrNull;
      if (r != null) {
        await store.dispatchAndWait(
          AnswerAccessRequestAction.give(
            r,
            role: give.role,
            until: give.period.until(DateTime.now()),
          ),
        );
      }
    case DeclineRequest(:final id):
      final r = admin.requests.where((r) => r.id == id).firstOrNull;
      if (r != null) {
        await store.dispatchAndWait(AnswerAccessRequestAction.decline(r));
      }
    case CheckPerson(:final name):
      await store.dispatchAndWait(CheckPersonAction(name));
    case DoPerson(:final deed):
      final p = admin.person;
      if (p != null) {
        await _person(context, p.name, deed, roles);
      }
    case DropHandRole(:final role):
      final p = admin.person;
      if (p != null) {
        await store.dispatchAndWait(SetHandRoleAction.drop(p.name, role));
      }
  }
}

Future<void> _person(
  BuildContext context,
  String name,
  PersonDeed deed,
  List<String> roles,
) async {
  final store = AppStore.of(context);
  switch (deed) {
    case PersonDeed.addRole:
      await _form(
        context,
        S.current.signInAddHandRole,
        [
          _choice(SignInField.role, S.current.signInFieldRole, roles),
          _choice(
            SignInField.period,
            S.current.signInFieldFor,
            [for (final p in GiveFor.values) p.name],
            value: GiveFor.noEnd.name,
            labels: {for (final p in GiveFor.values) p.name: p.label},
          ),
        ],
        (v) => SetHandRoleAction.add(
          name,
          SignInField.role.textIn(v),
          until: _named(
            GiveFor.values,
            SignInField.period.textIn(v),
            GiveFor.noEnd,
          ).until(DateTime.now()),
        ),
      );
    case PersonDeed.signOut:
      if (await ConfirmDialog.ask(
        context,
        title: S.current.signInSignOutTitle(name),
        message: S.current.signInSignOutNote,
        confirm: S.current.signInSignOutConfirm,
        cancel: S.current.cancel,
      )) {
        await store.dispatchAndWait(SignOutPersonAction(name));
      }
  }
}
