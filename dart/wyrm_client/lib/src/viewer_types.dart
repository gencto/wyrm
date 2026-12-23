// The viewer servers a gateway knows (ADR 0078, amendment 1): the records,
// what a registration and a renewal answer, the refusal codes, the bytes a
// viewer server signs, and what `/api/me` says of a session cut to one
// project.

import 'dart:typed_data';

import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart';

part 'viewer_types.freezed.dart';

/// The `code` of a refusal about viewer servers and their sessions. The set
/// grows: a code this client does not know keeps its text only.
enum ViewerRefusal implements WireName {
  /// A name the gateway does not vouch for ([WyrmException.facts] names it).
  nameRefused('name_refused'),

  /// The gateway cannot read its own names now: nothing is issued.
  ownNamesUnknown('own_names_unknown'),
  csrRefused('csr_refused'),

  /// A record with this key exists.
  viewerExists('viewer_exists'),
  tooManyViewers('too_many_viewers'),

  /// A renewal: no such record, a disabled one, or another key.
  viewerRefused('viewer_refused'),
  viewersOff('viewers_off'),

  /// A sign-in start for an unknown or disabled record, or a name that is
  /// not one of its names.
  viewerReturn('viewer_return'),

  /// The path is not open to a session cut to one project.
  viewerSession('viewer_session'),

  /// The caller is no person (an MCP token).
  personRequired('person_required');

  @override
  final String wire;
  const ViewerRefusal(this.wire);

  static ViewerRefusal? fromWire(String s) => wireByName(values, s);
}

/// A viewer server the gateway knows (`GET /api/viewers`).
@freezed
abstract class GatewayViewer with _$GatewayViewer {
  const GatewayViewer._();

  const factory GatewayViewer({
    /// 32 lower-case hex digits, made by the gateway.
    required String id,
    required String name,

    /// The names and addresses browsers open it at, as the gateway holds
    /// them.
    required List<String> names,
    required int port,

    /// `user:<name>` of the admin who registered it.
    required String by,

    /// Seconds since the Unix epoch.
    required int at,
    required bool enabled,

    /// SHA-256 (hex) of the key's SPKI DER.
    required String keySha256,
  }) = _GatewayViewer;

  factory GatewayViewer.fromValue(Value v, [String path = 'GatewayViewer']) {
    final m = WireMap.of(v, path);
    return GatewayViewer(
      id: m.str('id'),
      name: m.str('name'),
      names: m.strings('names'),
      port: m.integer('port'),
      by: m.str('by'),
      at: m.integer('at'),
      enabled: m.boolean('enabled'),
      keySha256: m.str('key_sha256'),
    );
  }

  /// An array of records.
  static List<GatewayViewer> listFromValue(Value v) => switch (v) {
    VArray(:final v) => [
      for (final (i, d) in v.indexed)
        GatewayViewer.fromValue(d, 'GatewayViewer[$i]'),
    ],
    _ => throw DecodeError.of('GatewayViewer[]', 'an array', v),
  };
}

/// A certificate of the site's CA for a viewer server.
@freezed
abstract class ViewerIssue with _$ViewerIssue {
  const ViewerIssue._();

  const factory ViewerIssue({
    /// One PEM certificate.
    required String certificate,

    /// The site CA it chains to (DER): what the viewers' computers trust.
    required Uint8List ca,

    /// The certificate's end, seconds since the Unix epoch.
    required int notAfter,
  }) = _ViewerIssue;

  factory ViewerIssue.fromValue(Value v, [String path = 'ViewerIssue']) {
    final m = WireMap.of(v, path);
    return ViewerIssue(
      certificate: m.str('certificate'),
      ca: m.bytes('ca'),
      notAfter: m.integer('not_after'),
    );
  }
}

/// What a registration answers: the record and its first certificate.
@freezed
abstract class ViewerRegistered with _$ViewerRegistered {
  const ViewerRegistered._();

  const factory ViewerRegistered({
    required GatewayViewer viewer,
    required ViewerIssue issue,
  }) = _ViewerRegistered;

  factory ViewerRegistered.fromValue(Value v) => ViewerRegistered(
    viewer: GatewayViewer.fromValue(
      VMap(WireMap.of(v, 'ViewerRegistered').map('viewer').fields),
      'ViewerRegistered.viewer',
    ),
    issue: ViewerIssue.fromValue(v, 'ViewerRegistered'),
  );
}

/// What `/api/me` says of a session cut to one project.
@freezed
abstract class ViewerScope with _$ViewerScope {
  const ViewerScope._();

  const factory ViewerScope({required String project, required bool write}) =
      _ViewerScope;

  factory ViewerScope.fromValue(Value v, [String path = 'ViewerScope']) {
    final m = WireMap.of(v, path);
    return ViewerScope(project: m.str('project'), write: m.boolean('write'));
  }
}

/// The `return` of a sign-in that ends on a page of the viewer server [id].
String viewerReturn(String id) => 'viewer:$id';

/// What a viewer server signs for one request it passes on:
/// `["wyrm-viewer-request/1", site, id, time, address, method, target]`,
/// canonical CBOR. [time] is in Unix seconds, [address] the browser's IP
/// address as the `Wyrm-Client` header has it, [target] the path and the
/// query of the request the gateway gets.
Uint8List viewerRequestMessage({
  required String site,
  required String id,
  required int time,
  required String address,
  required String method,
  required String target,
}) => VArray([
  const VStr('wyrm-viewer-request/1'),
  VStr(site),
  VStr(id),
  VInt(time),
  VStr(address),
  VStr(method),
  VStr(target),
]).toCbor();
