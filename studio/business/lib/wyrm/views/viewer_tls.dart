import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:basic_utils/basic_utils.dart';
import 'package:crypto/crypto.dart';
import 'package:pointycastle/asn1.dart';

/// Studio's own certificate for sharing views off this computer
/// (ADR 0057 decision 4): a P-256 key pair and a certificate it signs
/// itself. A browser cannot check it against an authority, so it warns;
/// the person compares the [fingerprint] the warning shows with the one
/// Studio shows.
final class ViewerCertificate {
  const ViewerCertificate({required this.certPem, required this.keyPem});

  final String certPem;

  /// The private key. It is written to no log and shown nowhere.
  final String keyPem;

  /// SHA-256 of the certificate (its DER), as browsers print it:
  /// `AB:CD:…`, 32 octets.
  String get fingerprint {
    final body = const LineSplitter()
        .convert(certPem)
        .map((l) => l.trim())
        .where((l) => l.isNotEmpty && !l.startsWith('-----'))
        .join();
    final digest = sha256.convert(base64.decode(body)).bytes;
    return [
      for (final b in digest) b.toRadixString(16).padLeft(2, '0'),
    ].join(':').toUpperCase();
  }

  /// What a server presents with it.
  SecurityContext context() => SecurityContext()
    ..useCertificateChainBytes(utf8.encode(certPem))
    ..usePrivateKeyBytes(utf8.encode(keyPem));

  @override
  String toString() => 'ViewerCertificate($fingerprint)';
}

/// How long a certificate Studio makes is good for.
const viewerCertificateDays = 825;

/// A kept certificate with fewer days left than this is made again.
const viewerCertificateRenewDays = 30;

/// The most addresses a certificate names: the computer's own now, then
/// those the certificate before it named (a laptop that moves between
/// networks keeps one certificate for all of them).
const viewerCertificateAddresses = 16;

/// The names of [all] a certificate can carry: letters, digits, `-`, `.`.
List<String> _dnsNames(List<String> all) => [
  for (final n in all)
    if (RegExp(r'^[A-Za-z0-9]([A-Za-z0-9.-]{0,251}[A-Za-z0-9])?$').hasMatch(n))
      n,
];

/// A general name of [tag] (2: a DNS name, 7: an IP address).
ASN1Object _generalName(int tag, List<int> bytes) =>
    ASN1Object(tag: 0x80 | tag)..valueBytes = Uint8List.fromList(bytes);

/// One extension: [oid] and its value [body]; [critical]: a reader that
/// does not know it must refuse the certificate.
ASN1Sequence _extension(
  String oid,
  ASN1Object body, {
  bool critical = false,
}) => ASN1Sequence(
  elements: [
    ASN1ObjectIdentifier.fromIdentifierString(oid),
    if (critical) ASN1Boolean(true),
    ASN1OctetString(octets: body.encode()),
  ],
);

/// [at] as a certificate writes a time (RFC 5280 §4.1.2.5): UTCTime up to
/// 2049, GeneralizedTime from 2050.
ASN1Object _time(DateTime at) {
  if (at.year < 2050) {
    return ASN1UtcTime(at);
  }
  // Written out here: the library's own writer leaves the minutes and
  // seconds out, which no reader takes.
  String two(int n) => '$n'.padLeft(2, '0');
  final text =
      '${at.year}${two(at.month)}${two(at.day)}'
      '${two(at.hour)}${two(at.minute)}${two(at.second)}Z';
  return ASN1Object(tag: 0x18)..valueBytes = ascii.encode(text);
}

/// A new key pair and its self-signed certificate for [names] (the
/// computer's names; the first is the subject) and [addresses] (its IPv4
/// addresses, as `iPAddress` names: a browser matches an address in a
/// link against those alone), good from one day before [now]. Nobody
/// signs it but its own key, so any name or address may stand in it.
ViewerCertificate makeViewerCertificate(
  List<String> names, {
  required DateTime now,
  List<String> addresses = const [],
}) {
  final dns = _dnsNames(names);
  final subject = dns.isEmpty ? 'wyrm-studio' : dns.first;
  final pair = CryptoUtils.generateEcKeyPair();
  final private = pair.privateKey as ECPrivateKey;
  final public = pair.publicKey as ECPublicKey;
  final from = now.toUtc().subtract(const Duration(days: 1));

  ASN1Sequence name() => ASN1Sequence(
    elements: [
      ASN1Set(
        elements: [
          ASN1Sequence(
            elements: [
              ASN1ObjectIdentifier.fromIdentifierString('2.5.4.3'),
              ASN1UTF8String(utf8StringValue: subject),
            ],
          ),
        ],
      ),
    ],
  );
  ASN1Sequence algorithm() => ASN1Sequence(
    elements: [
      // ecdsa-with-SHA256
      ASN1ObjectIdentifier.fromIdentifierString('1.2.840.10045.4.3.2'),
    ],
  );
  final alternative = ASN1Sequence(
    elements: [
      for (final n in dns) _generalName(2, ascii.encode(n)),
      for (final a in addresses)
        if (InternetAddress.tryParse(a) case final ip?
            when ip.type == InternetAddressType.IPv4)
          _generalName(7, ip.rawAddress),
    ],
  );
  final extensions = ASN1Sequence(
    elements: [
      // basic constraints: not an authority. Whoever comes to trust this
      // certificate trusts this server alone, never one it would sign.
      _extension('2.5.29.19', ASN1Sequence(), critical: true),
      // key usage: digitalSignature only
      _extension(
        '2.5.29.15',
        ASN1Object(tag: 0x03)..valueBytes = Uint8List.fromList([7, 0x80]),
        critical: true,
      ),
      _extension('2.5.29.17', alternative),
      // extended key usage: a TLS server
      _extension(
        '2.5.29.37',
        ASN1Sequence(
          elements: [
            ASN1ObjectIdentifier.fromIdentifierString('1.3.6.1.5.5.7.3.1'),
          ],
        ),
      ),
    ],
  );
  final body = ASN1Sequence(
    elements: [
      ASN1Object(tag: 0xA0)..valueBytes = ASN1Integer(BigInt.two).encode(),
      ASN1Integer(BigInt.from(now.microsecondsSinceEpoch)),
      algorithm(),
      name(),
      ASN1Sequence(
        elements: [
          _time(from),
          _time(from.add(const Duration(days: viewerCertificateDays))),
        ],
      ),
      name(),
      ASN1Sequence(
        elements: [
          ASN1Sequence(
            elements: [
              ASN1ObjectIdentifier.fromIdentifierString('1.2.840.10045.2.1'),
              // prime256v1
              ASN1ObjectIdentifier.fromIdentifierString('1.2.840.10045.3.1.7'),
            ],
          ),
          ASN1BitString(stringValues: public.Q!.getEncoded(false)),
        ],
      ),
      ASN1Object(tag: 0xA3)..valueBytes = extensions.encode(),
    ],
  );
  final signature = CryptoUtils.ecSign(
    private,
    body.encode(),
    algorithmName: 'SHA-256/ECDSA',
  );
  final whole = ASN1Sequence(
    elements: [
      body,
      algorithm(),
      ASN1BitString(
        stringValues: ASN1Sequence(
          elements: [ASN1Integer(signature.r), ASN1Integer(signature.s)],
        ).encode(),
      ),
    ],
  );
  final lines = StringUtils.chunk(base64.encode(whole.encode()), 64);
  return ViewerCertificate(
    certPem:
        '-----BEGIN CERTIFICATE-----\n${lines.join('\n')}\n'
        '-----END CERTIFICATE-----\n',
    keyPem: CryptoUtils.encodeEcPrivateKeyToPem(private),
  );
}

/// What a kept certificate says of itself.
final class ViewerCertificateFacts {
  const ViewerCertificateFacts({required this.until, required this.names});

  /// Its last moment.
  final DateTime until;

  /// The names and addresses it stands for.
  final List<String> names;

  /// Whether it still serves at [now] for [wanted]: more than
  /// [viewerCertificateRenewDays] left and every name of [wanted] in it.
  bool serves(DateTime now, Iterable<String> wanted) =>
      until.difference(now) >
          const Duration(days: viewerCertificateRenewDays) &&
      wanted.every(names.contains);
}

/// Reads [certPem] (a certificate as [makeViewerCertificate] writes one):
/// its last moment and its alternative names. Null when it does not read.
ViewerCertificateFacts? viewerCertificateFacts(String certPem) {
  try {
    final der = base64.decode(
      const LineSplitter()
          .convert(certPem)
          .map((l) => l.trim())
          .where((l) => l.isNotEmpty && !l.startsWith('-----'))
          .join(),
    );
    final whole = ASN1Parser(der).nextObject() as ASN1Sequence;
    final body = whole.elements!.first as ASN1Sequence;
    // version, serial, algorithm, issuer, validity, subject, key, [3]
    final validity = body.elements![4] as ASN1Sequence;
    final until = switch (validity.elements![1]) {
      ASN1UtcTime(:final time?) => time,
      ASN1GeneralizedTime(:final dateTimeValue?) => dateTimeValue,
      _ => null,
    };
    if (until == null) {
      return null;
    }
    final names = <String>[];
    final last = body.elements!.last;
    if (last.tag == 0xA3) {
      final extensions =
          ASN1Parser(last.valueBytes).nextObject() as ASN1Sequence;
      for (final e in extensions.elements!.cast<ASN1Sequence>()) {
        final oid = e.elements!.first as ASN1ObjectIdentifier;
        if (oid.objectIdentifierAsString != '2.5.29.17') {
          continue;
        }
        final value = e.elements!.last as ASN1OctetString;
        final list = ASN1Parser(value.valueBytes).nextObject() as ASN1Sequence;
        for (final n in list.elements!) {
          final bytes = n.valueBytes ?? Uint8List(0);
          if (n.tag == 0x82) {
            names.add(ascii.decode(bytes));
          } else if (n.tag == 0x87 && bytes.length == 4) {
            names.add(bytes.join('.'));
          }
        }
      }
    }
    return ViewerCertificateFacts(until: until, names: names);
  } on Object {
    return null;
  }
}

/// The directory of the kept pair inside the directory Studio is given.
const viewerCertificateFolder = 'viewer-tls';

/// The [addresses] a certificate is asked to name: the first
/// [viewerCertificateAddresses] of them.
List<String> _asked(List<String> addresses) =>
    addresses.take(viewerCertificateAddresses).toList();

/// The pair kept in [directory] when it still serves at [now] for [names]
/// and [addresses]; null when there is none, it does not read, somebody
/// else may read its key, it is near its end, or it lacks a name. It
/// writes nothing.
ViewerCertificate? _keptAndGood(
  Directory directory,
  List<String> names,
  List<String> addresses,
  DateTime now,
) {
  final cert = File('${directory.path}/viewer.crt');
  final key = File('${directory.path}/viewer.key');
  try {
    if (!cert.existsSync() || !ownerOnly(key)) {
      return null;
    }
    final kept = ViewerCertificate(
      certPem: cert.readAsStringSync(),
      keyPem: key.readAsStringSync(),
    );
    final facts = viewerCertificateFacts(kept.certPem);
    if (facts == null ||
        !facts.serves(now, [..._dnsNames(names), ..._asked(addresses)])) {
      return null;
    }
    kept
      ..context()
      ..fingerprint;
    return kept;
  } on Object {
    return null;
  }
}

/// Whether [keptViewerCertificate] would make a new pair now. It writes
/// nothing.
bool viewerCertificateDue(
  String directory,
  List<String> names, {
  required DateTime now,
  List<String> addresses = const [],
}) =>
    _keptAndGood(
      Directory('$directory/$viewerCertificateFolder'),
      names,
      addresses,
      now,
    ) ==
    null;

/// The certificate kept in [directory] (in its own folder
/// [viewerCertificateFolder], the owner's alone: `viewer.crt`,
/// `viewer.key`), made and kept there on the first call. It is made
/// again, with a new key, when the kept pair no longer reads, has fewer
/// than [viewerCertificateRenewDays] left, or lacks one of [names] or
/// [addresses]; the new one also names the addresses the old one did.
/// With no [directory] it is made for this run only. Throws when the
/// folder cannot be made private.
ViewerCertificate keptViewerCertificate(
  String? directory,
  List<String> names, {
  required DateTime now,
  List<String> addresses = const [],
}) {
  if (directory == null) {
    return makeViewerCertificate(
      names,
      now: now,
      addresses: _asked(addresses),
    );
  }
  final folder = Directory('$directory/$viewerCertificateFolder');
  if (_keptAndGood(folder, names, addresses, now) case final kept?) {
    return kept;
  }
  // The folder is the owner's alone before a key is in it: no other user
  // can open a file there at any moment, whatever mode a new file gets.
  folder.createSync(recursive: true);
  if (!Platform.isWindows) {
    final done = Process.runSync('chmod', ['700', folder.path]);
    if (done.exitCode != 0 || folder.statSync().mode & 0x3F != 0) {
      throw FileSystemException('the key folder is not private', folder.path);
    }
  }
  final cert = File('${folder.path}/viewer.crt');
  final key = File('${folder.path}/viewer.key');
  final before = cert.existsSync()
      ? viewerCertificateFacts(cert.readAsStringSync())
      : null;
  final all = {
    ..._asked(addresses),
    for (final n in before?.names ?? const <String>[])
      if (InternetAddress.tryParse(n) != null) n,
  }.take(viewerCertificateAddresses).toList();
  final made = makeViewerCertificate(names, now: now, addresses: all);
  final fresh = File('${key.path}.new');
  if (fresh.existsSync()) {
    fresh.deleteSync();
  }
  fresh.writeAsStringSync('');
  try {
    if (!Platform.isWindows) {
      final done = Process.runSync('chmod', ['600', fresh.path]);
      if (done.exitCode != 0 || !ownerOnly(fresh)) {
        throw FileSystemException('the key file is not private', key.path);
      }
    }
    fresh
      ..writeAsStringSync(made.keyPem, flush: true)
      ..renameSync(key.path);
  } on Object {
    if (fresh.existsSync()) {
      fresh.deleteSync();
    }
    rethrow;
  }
  cert.writeAsStringSync(made.certPem, flush: true);
  return made;
}

/// Whether [file] is a plain file only its owner may read or write (no
/// mode on Windows: any plain file).
bool ownerOnly(File file) {
  // a file itself, not a link to one somewhere else
  if (FileSystemEntity.typeSync(file.path, followLinks: false) !=
      FileSystemEntityType.file) {
    return false;
  }
  return Platform.isWindows || file.statSync().mode & 0x3F == 0;
}
