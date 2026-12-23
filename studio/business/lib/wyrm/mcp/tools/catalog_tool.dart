import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';

import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_catalog`: what a page may be made of, and how a draft is
/// written.
final class CatalogTool extends StudioTool {
  const CatalogTool();

  /// The name the draft's schema goes by, beside the parts and the texts.
  static const _draft = 'draft';

  @override
  McpToolId get id => .catalog;

  @override
  String get title => 'Studio: what a page is made of';

  @override
  String get description =>
      'What a page of a view may be made of. Without `part`: the rules of a '
      "page's document, a line for each part, and the names `part` takes. "
      "With it: the JSON schema of that part's properties; the schema of a "
      'draft (`draft`); or a text: a whole page (`example`), what an HTML '
      'page may do (`bridge`), a whole HTML page (`example_html`). A property '
      'the schema does not name is refused.';

  @override
  Map<String, Object?> input(StudioContract contract) => const {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      'part': {'type': 'string', 'maxLength': 64},
    },
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final c = call.contract;
    final part = call.args.textOr('part', max: 64);
    if (part == null) {
      return ToolJson({
        'rules': c.rules,
        'parts': c.parts.keys.toList(),
        'texts': [_draft, ...c.texts.keys],
      });
    }
    final schema = part == _draft ? c.draftSchema : c.parts[part];
    if (schema != null) {
      return ToolJson({'part': part, 'schema': schema.raw});
    }
    final text = c.texts[part];
    if (text != null) {
      return ToolJson({'part': part, 'text': text});
    }
    throw const ToolRefused(
      McpRefusal.notFound,
      'There is no such part. Call without `part` for the names.',
    );
  }
}
