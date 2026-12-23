import 'dart:convert';

import 'package:models/json_value.dart';
import 'package:models/mcp_refusal.dart';

import '../mcp/studio_tool.dart';

/// An id of a project, a page or a flow, as the contract writes it.
final idPattern = RegExp(r'^[A-Za-z0-9._-]{1,64}$');

/// The arguments of a call of Studio's MCP server (ADR 0079), read field
/// by field: one that does not read refuses the call (`invalid`) and names
/// the field.
final class McpArgs {
  /// The [json] of a call that may hold the fields [names] and no other.
  factory McpArgs.of(JsonMap json, Iterable<String> names) {
    final known = names.toSet();
    for (final k in json.fields.keys) {
      if (!known.contains(k)) {
        throw const ToolRefused(
          McpRefusal.invalid,
          'There is a field the tool does not have.',
        );
      }
    }
    return McpArgs._(json);
  }

  const McpArgs._(this.json);

  /// The whole object, for a tool whose arguments have a reader of their
  /// own (a draft).
  final JsonMap json;

  static Never _bad(String name, String why) =>
      throw ToolRefused(McpRefusal.invalid, '`$name` is $why.');

  bool has(String name) => switch (json.fields[name]) {
    null || JsonNull() => false,
    _ => true,
  };

  /// The value of [name], or null when it is not given.
  JsonValue? value(String name) => json.fields[name];

  String text(String name, {int max = 512, RegExp? like}) =>
      textOr(name, max: max, like: like) ?? _bad(name, 'missing');

  String? textOr(String name, {int max = 512, RegExp? like}) =>
      switch (json.fields[name]) {
        null || JsonNull() => null,
        JsonText(:final text)
            when text.isNotEmpty &&
                text.length <= max &&
                (like == null || like.hasMatch(text)) =>
          text,
        _ => _bad(name, 'not a text of the form the schema asks for'),
      };

  /// A whole number of 0 or more.
  int? count(String name) => switch (json.fields[name]) {
    null || JsonNull() => null,
    JsonNumber(:final int value) when value >= 0 => value,
    _ => _bad(name, 'not a whole number of 0 or more'),
  };

  /// One of [choices] by its name on the wire.
  T? choice<T>(String name, Iterable<T> choices, String Function(T) wire) {
    final text = textOr(name);
    if (text == null) {
      return null;
    }
    return choices.where((c) => wire(c) == text).firstOrNull ??
        _bad(name, 'none of ${choices.map(wire).join(', ')}');
  }
}

/// The project a call names, for the list of calls; null for none.
String? projectNamed(JsonMap json) => switch (json.fields['project']) {
  JsonText(:final text) when idPattern.hasMatch(text) => text,
  _ => null,
};

/// How many bytes the JSON [json] is.
int draftBytes(JsonMap json) => utf8.encode(jsonEncode(json.raw)).length;

/// The names of the fields the JSON schema [input] of a tool has.
Iterable<String> argumentNames(Map<String, Object?> input) =>
    switch (input['properties']) {
      final Map<String, Object?> p => p.keys,
      final Map<Object?, Object?> p => p.keys.whereType<String>(),
      _ => const [],
    };

/// One JSON-RPC message, as the package of the protocol takes it.
final class McpMessage {
  const McpMessage(this.json, this.method);

  final Map<String, Object?> json;
  final String? method;
}

/// The one message of a request's [body]; null for anything else. A list
/// of messages is refused: it would be many calls for the price of one.
McpMessage? mcpMessageOf(List<int> body) {
  try {
    final json = jsonDecode(utf8.decode(body));
    return json is Map<String, Object?> && JsonValue.isJson(json)
        ? McpMessage(json, switch (json['method']) {
            final String m => m,
            _ => null,
          })
        : null;
  } on FormatException {
    return null;
  }
}

/// The arguments of a call, decoded.
JsonMap mcpArgumentsOf(Map<String, Object?> arguments) =>
    switch (JsonValue.of(arguments)) {
      final JsonMap m => m,
      _ => throw ArgumentError('a map decodes to a map'),
    };
