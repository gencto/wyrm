import 'dart:convert';

import 'base_key_value_storage.dart';

/// This Studio's record as a viewer server at one gateway (ADR 0078), as
/// it is stored: public facts only. The private key is in a store of its
/// own, under [keySha256].
final class KeptViewerServer {
  const KeptViewerServer({
    required this.origin,
    required this.site,
    required this.id,
    required this.name,
    required this.names,
    required this.port,
    required this.keySha256,
    required this.certificate,
    required this.ca,
    required this.notAfter,
    this.enabled = true,
    this.refused = false,
    this.refusedName = '',
  });

  /// `https://host:port` of the gateway it was registered at.
  final String origin;

  /// The gateway's site: it is in every message the key signs.
  final String site;
  final String id;
  final String name;
  final List<String> names;
  final int port;

  /// SHA-256 (hex) of the key's SPKI, and the key's name in its store.
  final String keySha256;

  /// PEM.
  final String certificate;

  /// The site CA, DER in base64.
  final String ca;

  /// Seconds since the Unix epoch.
  final int notAfter;
  final bool enabled;

  /// The gateway refused a renewal, or has the record no more.
  final bool refused;

  /// The name a renewal was refused for; empty: none.
  final String refusedName;

  KeptViewerServer copyWith({
    List<String>? names,
    String? certificate,
    String? ca,
    int? notAfter,
    bool? enabled,
    bool? refused,
    String? refusedName,
  }) => KeptViewerServer(
    origin: origin,
    site: site,
    id: id,
    name: name,
    names: names ?? this.names,
    port: port,
    keySha256: keySha256,
    certificate: certificate ?? this.certificate,
    ca: ca ?? this.ca,
    notAfter: notAfter ?? this.notAfter,
    enabled: enabled ?? this.enabled,
    refused: refused ?? this.refused,
    refusedName: refusedName ?? this.refusedName,
  );

  Map<String, Object?> _toMap() => {
    'origin': origin,
    'site': site,
    'id': id,
    'name': name,
    'names': names,
    'port': port,
    'keySha256': keySha256,
    'certificate': certificate,
    'ca': ca,
    'notAfter': notAfter,
    'enabled': enabled,
    if (refused) 'refused': true,
    if (refusedName.isNotEmpty) 'refusedName': refusedName,
  };

  static KeptViewerServer? _of(Object? v) => switch (v) {
    {
      'origin': final String origin,
      'site': final String site,
      'id': final String id,
      'name': final String name,
      'names': final List<Object?> names,
      'port': final int port,
      'keySha256': final String keySha256,
      'certificate': final String certificate,
      'ca': final String ca,
      'notAfter': final int notAfter,
      'enabled': final bool enabled,
    } =>
      KeptViewerServer(
        origin: origin,
        site: site,
        id: id,
        name: name,
        names: names.whereType<String>().toList(),
        port: port,
        keySha256: keySha256,
        certificate: certificate,
        ca: ca,
        notAfter: notAfter,
        enabled: enabled,
        refused: v['refused'] == true,
        refusedName: switch (v['refusedName']) {
          final String n => n,
          _ => '',
        },
      ),
    _ => null,
  };
}

/// The records of this Studio, one per gateway, under one key: a JSON
/// list of [KeptViewerServer]. A record that does not read is dropped.
final class ViewerServers {
  const ViewerServers(this._storage);

  static const key = 'viewerServers';

  final BaseKeyValueStorage _storage;

  Future<List<KeptViewerServer>> read() async {
    final text = await _storage.get<String>(key);
    if (text == null) {
      return const [];
    }
    try {
      return [
        for (final v in jsonDecode(text) as List<Object?>)
          ?KeptViewerServer._of(v),
      ];
    } on Object {
      return const [];
    }
  }

  Future<void> write(Iterable<KeptViewerServer> all) => all.isEmpty
      ? _storage.delete(key)
      : _storage.put(key, jsonEncode([for (final r in all) r._toMap()]));
}
