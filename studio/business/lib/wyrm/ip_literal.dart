import 'dart:typed_data';

// An IP address as a host names it, read without `dart:io`: Studio as a
// page parses the gateway field too, and `InternetAddress.tryParse` throws
// in a browser.

final _v4 = RegExp(r'^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$');

/// The address a host is when it is written as numbers: 4 bytes of IPv4 or
/// 16 of IPv6.
final class IpLiteral {
  const IpLiteral._(this.bytes);

  /// [host] as an address; null when it is a name. The brackets of a URL
  /// and the zone of a link-local IPv6 (`fe80::1%en0`) are left out.
  static IpLiteral? tryParse(String host) {
    final bare = host.startsWith('[') && host.endsWith(']')
        ? host.substring(1, host.length - 1)
        : host;
    if (_v4.firstMatch(bare) case final m?) {
      final parts = [for (var i = 1; i <= 4; i++) int.parse(m[i]!)];
      return parts.any((p) => p > 255)
          ? null
          : IpLiteral._(Uint8List.fromList(parts));
    }
    // no name holds a colon: only what may be IPv6 reaches the parser
    if (!bare.contains(':')) {
      return null;
    }
    final zone = bare.indexOf('%');
    try {
      return IpLiteral._(
        Uint8List.fromList(
          Uri.parseIPv6Address(zone < 0 ? bare : bare.substring(0, zone)),
        ),
      );
    } on FormatException {
      return null;
    }
  }

  final Uint8List bytes;

  bool get isV4 => bytes.length == 4;

  /// `127.0.0.0/8` or `::1`.
  bool get isLoopback => isV4
      ? bytes[0] == 127
      : bytes[15] == 1 && bytes.take(15).every((b) => b == 0);

  /// `169.254.0.0/16` or `fe80::/10`.
  bool get isLinkLocal => isV4
      ? bytes[0] == 169 && bytes[1] == 254
      : bytes[0] == 0xfe && bytes[1] & 0xc0 == 0x80;

  /// An address of a private network: `10/8`, `172.16/12`, `192.168/16`,
  /// or a unique local IPv6 (`fc00::/7`).
  bool get isPrivate => isV4
      ? bytes[0] == 10 ||
            (bytes[0] == 172 && bytes[1] >= 16 && bytes[1] < 32) ||
            (bytes[0] == 192 && bytes[1] == 168)
      : bytes[0] & 0xfe == 0xfc;
}
