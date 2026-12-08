import 'package:wyrm_client/wyrm_client.dart';

/// One node the builder's *Bind* dialog lists
/// (docs/design/specs/views-builder.md, phase 6).
final class BindNode {
  const BindNode({
    required this.key,
    required this.name,
    this.type,
    this.writable = false,
    this.hasNodes = false,
  });

  /// Its full key.
  final String key;

  /// Its display name, or its key's last segment.
  final String name;

  /// The type of its value; null: it is a node, not a value.
  final TypeCode? type;
  final bool writable;

  /// It has nodes below it to open.
  final bool hasNodes;

  /// It carries a value a part can be bound to.
  bool get isValue => type != null;
}

/// The sections of the site [root] (`wy/<site>`) a view reads from. Nobody
/// answers for the site's root itself, so the tree starts with these.
List<BindNode> bindSectionsOf(String root) => [
  for (final section in const ['downstream', 'dataflows', 'storage'])
    BindNode(key: '$root/$section', name: section, hasNodes: true),
];

/// The children of [key], as the viewer may read them: values and nodes,
/// nodes first, each group by name. Meta keys (`~…`) are left out.
Future<List<BindNode>> bindNodesUnder(WyrmApi api, String key) async {
  final children = await api.children(key).timeout(const Duration(seconds: 8));
  final nodes = [
    for (final c in children)
      if (!c.name.startsWith('~'))
        BindNode(
          key: '$key/${c.name}',
          name: c.meta.display ?? c.name,
          type: c.meta.ty,
          writable: switch (c.meta.writable) {
            null || Writable.never => false,
            Writable.config || Writable.write => true,
          },
          hasNodes:
              (c.meta.hasNodes ?? c.meta.hasChildren ?? false) ||
              c.meta.ty == null,
        ),
  ];
  return nodes..sort((a, b) {
    if (a.isValue != b.isValue) {
      return a.isValue ? 1 : -1;
    }
    return a.name.compareTo(b.name);
  });
}

/// [key] written relative to a variable of the page: `{device}/temp` when
/// it is under a child of that variable's node (`params`: name → node).
/// Null when no variable reaches it.
String? relativeBindKey(String key, Map<String, String> params) {
  for (final MapEntry(key: name, value: under) in params.entries) {
    if (key.startsWith('$under/')) {
      final rest = key.substring(under.length + 1).split('/').skip(1);
      return rest.isEmpty ? '{$name}' : '{$name}/${rest.join('/')}';
    }
  }
  return null;
}
