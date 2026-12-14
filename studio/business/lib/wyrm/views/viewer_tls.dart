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

/// One extension: [oid] and its value [body].
ASN1Sequence _extension(String oid, ASN1Object body) => ASN1Sequence(
  elements: [
    ASN1ObjectIdentifier.fromIdentifierString(oid),
    ASN1OctetString(octets: body.encode()),
  ],
);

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
          ASN1UtcTime(from),
          ASN1UtcTime(from.add(const Duration(days: viewerCertificateDays))),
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

/// Reads [certPem]; null when it does not read.
ViewerCertificateFacts? viewerCertificateFacts(String certPem) {
  try {
    final tbs = X509Utils.x509CertificateFromPem(certPem).tbsCertificate;
    if (tbs == null) {
      return null;
    }
    return ViewerCertificateFacts(
      until: tbs.validity.notAfter,
      names: tbs.extensions?.subjectAlternativNames ?? const [],
    );
  } on Object {
    return null;
  }
}

/// The certificate kept in [directory] (`viewer.crt`, `viewer.key`), made
/// and kept there on the first call. It is made again, with a new key,
/// when the kept pair no longer reads, has fewer than
/// [viewerCertificateRenewDays] left, or lacks one of [names] or
/// [addresses]; the new one also names the addresses the old one did.
/// With no [directory] it is made for this run only.
ViewerCertificate keptViewerCertificate(
  String? directory,
  List<String> names, {
  required DateTime now,
  List<String> addresses = const [],
}) {
  if (directory == null) {
    return makeViewerCertificate(names, now: now, addresses: addresses);
  }
  final cert = File('$directory/viewer.crt');
  final key = File('$directory/viewer.key');
  var all = addresses;
  if (cert.existsSync() && key.existsSync()) {
    final kept = ViewerCertificate(
      certPem: cert.readAsStringSync(),
      keyPem: key.readAsStringSync(),
    );
    final facts = viewerCertificateFacts(kept.certPem);
    all = {
      ...addresses,
      for (final n in facts?.names ?? const <String>[])
        if (InternetAddress.tryParse(n) != null) n,
    }.take(viewerCertificateAddresses).toList();
    try {
      if (!ownerOnly(key)) {
        // somebody else could read it: not used, a new pair below
        throw FileSystemException('the key file is not private', key.path);
      }
      if (facts != null &&
          facts.serves(now, [..._dnsNames(names), ...addresses])) {
        kept
          ..context()
          ..fingerprint;
        return kept;
      }
    } on Object {
      // made again below
    }
  }
  final made = makeViewerCertificate(names, now: now, addresses: all);
  Directory(directory).createSync(recursive: true);
  // The key goes into a new file that is the owner's alone before the key
  // is in it, then takes the name: a file somebody else may read never
  // holds it. Windows has no mode; the file takes the rights of the
  // user's own settings directory.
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

/// Whether only its owner may read or write [file] (no mode on Windows:
/// true).
bool ownerOnly(File file) =>
    Platform.isWindows || file.statSync().mode & 0x3F == 0;
