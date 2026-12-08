// The identity attributes of company sign-in (crates/wyrm-gateway
// `signin/attrs.rs`, `signin/people.rs`, ADR 0061): the mapping a method
// carries, the values `/api/me` gives, and the rows a test shows.
//
// The values are personal data: the gateway keeps them in memory only, and
// they never decide a right. A client shows them as text (a photo as an
// image) and keeps them nowhere.
//
// The sources of truth, checked by `test/wire_sources_test.dart`:
// `signin/attrs.rs` (AttrType, AttrTransform, AttrSource, Problem) and
// `signin/people.rs` (AttrState).

import 'dart:convert';
import 'dart:typed_data';

import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart';

part 'attr_types.freezed.dart';

/// What a mapped value becomes (`attrs.rs` `AttrType`). Closed.
enum AttrType implements WireName {
  text('text'),
  list('list'),
  flag('bool'),
  number('number'),

  /// A photo: LDAP bytes, or an OIDC picture URL from a listed host.
  image('image');

  @override
  final String wire;
  const AttrType(this.wire);

  static AttrType? fromWire(String s) => wireByName(values, s);
}

/// A change of a value read (`attrs.rs` `AttrTransform`). Closed.
enum AttrTransform implements WireName {
  /// The value of the first RDN of a DN.
  rdn('rdn');

  @override
  final String wire;
  const AttrTransform(this.wire);

  static AttrTransform? fromWire(String s) => wireByName(values, s);
}

/// Where an OIDC method reads its mapped claims (`attrs.rs` `AttrSource`).
enum AttrSource implements WireName {
  idToken('id_token'),
  userInfo('userinfo');

  @override
  final String wire;
  const AttrSource(this.wire);

  static AttrSource? fromWire(String s) => wireByName(values, s);
}

/// How the values of `/api/me` stand (`people.rs` `AttrState`). A state this
/// client does not know reads as [none].
enum AttrState implements WireName {
  /// A local account, or a method that maps nothing.
  none('none'),
  fresh('fresh'),

  /// The last read failed: the values are from [GatewayIdentity.attrsAt].
  stale('stale'),
  loading('loading'),
  unavailable('unavailable');

  @override
  final String wire;
  const AttrState(this.wire);

  static AttrState fromWire(String s) => wireByName(values, s) ?? none;
}

/// Why a row gives no value (`attrs.rs` `Problem`). The set grows: an
/// unknown one is kept by its name ([AttrRead.problemName]).
enum AttrProblem implements WireName {
  missing('missing'),
  binary('binary'),
  tooLong('too_long'),
  wrongType('wrong_type'),
  controlChars('control_chars'),
  overBudget('over_budget'),
  notJson('not_json'),
  subMismatch('sub_mismatch'),
  hostNotListed('host_not_listed'),
  notImage('not_image'),
  tooLarge('too_large'),
  unreachable('unreachable');

  @override
  final String wire;
  const AttrProblem(this.wire);

  static AttrProblem? fromWire(String s) => wireByName(values, s);
}

/// One row of a mapping: the WYRM name, where its value comes from, and
/// what it becomes.
@freezed
abstract class AttrRow with _$AttrRow {
  const AttrRow._();

  const factory AttrRow({
    required String name,

    /// OIDC: a top-level claim name. LDAP: an attribute description.
    required String from,
    @Default(AttrType.text) AttrType type,

    /// OIDC only: one key inside a claim that is an object.
    String? field,
    AttrTransform? transform,
  }) = _AttrRow;

  static AttrRow fromValue(Value v, String path) {
    final m = WireMap.of(v, path);
    return AttrRow(
      name: m.str('name'),
      from: m.str('from'),
      type: m.nameOr('type', AttrType.values, AttrType.text),
      field: m.strOrNull('field'),
      transform: m.nameOrNull('transform', AttrTransform.values),
    );
  }

  Value toValue() {
    final f = field;
    final t = transform;
    return VMap({
      'name': VStr(name),
      'from': VStr(from),
      'type': VStr(type.wire),
      if (f != null && f.isNotEmpty) 'field': VStr(f),
      if (t != null) 'transform': VStr(t.wire),
    });
  }
}

/// The attributes a method reads (ADR 0061 §2.1). A method that maps
/// nothing has none.
@freezed
abstract class AttrMapping with _$AttrMapping {
  const AttrMapping._();

  const factory AttrMapping({
    @Default(<AttrRow>[]) List<AttrRow> rows,
    @Default(AttrSource.idToken) AttrSource from,

    /// OIDC: the hosts a picture URL may be fetched from; none = no fetch.
    @Default(<String>[]) List<String> pictureHosts,
  }) = _AttrMapping;

  /// The mapping of a method answer; null when it has no `attributes`.
  static AttrMapping? ofMethod(WireMap m) {
    if (!m.has('attributes')) return null;
    return AttrMapping(
      rows: m.list('attributes', AttrRow.fromValue),
      from: m.nameOr('attributes_from', AttrSource.values, AttrSource.idToken),
      pictureHosts: m.stringsOr('picture_hosts'),
    );
  }

  /// The fields of a method body. `attributes: []` clears the mapping; a
  /// body without them keeps the one stored.
  static Map<String, Value> toBody(AttrMapping? a) => {
    'attributes': VArray([
      for (final r in a?.rows ?? const <AttrRow>[]) r.toValue(),
    ]),
    'attributes_from': VStr((a?.from ?? AttrSource.idToken).wire),
    'picture_hosts': VArray([
      for (final h in a?.pictureHosts ?? const <String>[]) VStr(h),
    ]),
  };
}

/// One attribute value as the gateway gives it.
@freezed
sealed class IdentityAttr with _$IdentityAttr {
  const IdentityAttr._();

  const factory IdentityAttr.text(String text) = IdentityText;
  const factory IdentityAttr.list(List<String> items) = IdentityList;
  const factory IdentityAttr.flag(bool flag) = IdentityFlag;
  const factory IdentityAttr.number(num number) = IdentityNumber;

  /// A photo: its media type and its bytes (from a `data:` URL).
  const factory IdentityAttr.image(String media, Uint8List bytes) =
      IdentityImage;

  static const _images = ['image/jpeg', 'image/png', 'image/webp'];

  /// The value of one `attrs` entry; null for a shape this client does not
  /// know.
  static IdentityAttr? fromValue(Value v) => switch (v) {
    VStr(:final v) when v.startsWith('data:image/') => _image(v),
    VStr(:final v) => IdentityAttr.text(v),
    VArray(:final v) => IdentityAttr.list([
      for (final x in v)
        if (x is VStr) x.v,
    ]),
    VBool(:final v) => IdentityAttr.flag(v),
    VInt(:final v) => IdentityAttr.number(v),
    VFloat(:final v) => IdentityAttr.number(v),
    _ => null,
  };

  static IdentityAttr? _image(String url) {
    final comma = url.indexOf(',');
    if (comma < 0) return null;
    final head = url.substring(5, comma);
    if (!head.endsWith(';base64')) return null;
    final media = head.substring(0, head.length - 7);
    if (!_images.contains(media)) return null;
    try {
      return IdentityAttr.image(media, base64Decode(url.substring(comma + 1)));
    } on FormatException {
      return null;
    }
  }

  /// The values of an `attrs` map, in name order.
  static Map<String, IdentityAttr> mapOf(Value? v) => switch (v) {
    VMap(:final v) => {for (final e in v.entries) e.key: ?fromValue(e.value)},
    _ => const {},
  };
}

/// One mapped row as a test read it: its value, or why it has none.
@freezed
abstract class AttrRead with _$AttrRead {
  const AttrRead._();

  const factory AttrRead({
    required String name,
    required String from,
    IdentityAttr? value,

    /// The reason there is no value; null when there is one, or for a
    /// reason this client does not know ([problemName] has it).
    AttrProblem? problem,
    @Default('') String problemName,

    /// Values a list left out.
    @Default(0) int cut,
  }) = _AttrRead;

  static AttrRead fromValue(Value v, String path) {
    final m = WireMap.of(v, path);
    final p = m.strOr('problem', '');
    final raw = m['value'];
    return AttrRead(
      name: m.str('name'),
      from: m.str('from'),
      value: raw == null ? null : IdentityAttr.fromValue(raw),
      problem: AttrProblem.fromWire(p),
      problemName: p,
      cut: m.integerOr('cut', 0),
    );
  }
}
