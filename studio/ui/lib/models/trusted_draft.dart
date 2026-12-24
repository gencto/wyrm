/// A draft to accept with the person's word for the HTML pages whose hashes
/// are [trusted] (ADR 0058, amendment 5); [replace]: *Replace anyway*.
final class TrustedDraft {
  const TrustedDraft(this.id, this.trusted, {required this.replace});

  final String id;
  final Set<String> trusted;
  final bool replace;
}
