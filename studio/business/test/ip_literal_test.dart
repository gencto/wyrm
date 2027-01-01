// A host written as numbers, read without `dart:io` (Studio as a page has
// no `InternetAddress`): the answers are those of `dart:io` on a desktop.
import 'dart:io';

import 'package:business/wyrm/ip_literal.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('an address answers as InternetAddress does', () {
    for (final text in [
      '127.0.0.1',
      '127.8.9.1',
      '10.0.7.21',
      '172.16.0.1',
      '172.32.0.1',
      '192.168.1.4',
      '169.254.10.1',
      '8.8.8.8',
      '0.0.0.0',
      '255.255.255.255',
      '::1',
      '::',
      'fe80::1',
      'fd00::1',
      '2001:db8::1',
      '::ffff:10.0.0.1',
    ]) {
      final io = InternetAddress.tryParse(text);
      final ip = IpLiteral.tryParse(text);
      expect(io, isNotNull, reason: text);
      expect(ip, isNotNull, reason: text);
      expect(ip!.bytes, io!.rawAddress, reason: text);
      expect(ip.isV4, io.type == InternetAddressType.IPv4, reason: text);
      expect(ip.isLoopback, io.isLoopback, reason: text);
      expect(ip.isLinkLocal, io.isLinkLocal, reason: text);
    }
  });

  test('a name, or numbers that are no address, is none', () {
    for (final text in [
      '',
      'localhost',
      'plant.local',
      'plant.example.com',
      '10.0.7',
      '10.0.7.256',
      '1.2.3.4.5',
      '1.2.3.4x',
      'cafe',
      ':::1',
      '12345::1',
      '[plant]',
    ]) {
      expect(InternetAddress.tryParse(text), isNull, reason: text);
      expect(IpLiteral.tryParse(text), isNull, reason: text);
    }
  });

  test('link-local IPv6 is all of fe80::/10', () {
    // `dart:io` tests the second byte with the mask 0xB0: it leaves
    // `febf::` out and takes `fec0::` in
    expect(IpLiteral.tryParse('febf::1')?.isLinkLocal, isTrue);
    expect(IpLiteral.tryParse('fec0::1')?.isLinkLocal, isFalse);
  });

  test('the zone of a link-local address is left out', () {
    // `dart:io` takes a zone only when this computer has that interface
    final ip = IpLiteral.tryParse('fe80::1%en0');
    expect(ip?.isLinkLocal, isTrue);
    expect(ip?.bytes, IpLiteral.tryParse('fe80::1')?.bytes);
  });

  test('the brackets of a URL are left out', () {
    expect(IpLiteral.tryParse('[::1]')?.isLoopback, isTrue);
    expect(IpLiteral.tryParse('[fd00::1]')?.isPrivate, isTrue);
  });

  test('a private network', () {
    for (final (text, private) in [
      ('10.1.2.3', true),
      ('172.31.255.1', true),
      ('172.15.0.1', false),
      ('192.168.0.1', true),
      ('192.169.0.1', false),
      ('fc00::1', true),
      ('fe00::1', false),
    ]) {
      expect(IpLiteral.tryParse(text)?.isPrivate, private, reason: text);
    }
  });
}
