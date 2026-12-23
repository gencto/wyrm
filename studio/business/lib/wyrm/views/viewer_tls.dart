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
  String get fingerprint => certificateFingerprint(_pemBytes(certPem));

  /// What a server presents with it.
  SecurityContext context() => SecurityContext()
    ..useCertificateChainBytes(utf8.encode(certPem))
    ..usePrivateKeyBytes(utf8.encode(keyPem));

  @override
  String toString() => 'ViewerCertificate($fingerprint)';
}

/// SHA-256 of a certificate's [der] as browsers print it: `AB:CD:…`.
String certificateFingerprint(List<int> der) => [
  for (final b in sha256.convert(der).bytes)
    b.toRadixString(16).padLeft(2, '0'),
].join(':').toUpperCase();

/// The DER of the first PEM block of [pem].
Uint8List _pemBytes(String pem) => base64.decode(
  const LineSplitter()
      .convert(pem)
      .map((l) => l.trim())
      .where((l) => l.isNotEmpty && !l.startsWith('-----'))
      .join(),
);

/// [der] as a PEM block of the kind [label] (`CERTIFICATE`).
String pemText(String label, List<int> der) =>
    '-----BEGIN $label-----\n'
    '${StringUtils.chunk(base64.encode(der), 64).join('\n')}\n'
    '-----END $label-----\n';

/// `ecdsa-with-SHA256`, as a certificate and a request name it.
ASN1Sequence _ecdsaSha256() => ASN1Sequence(
  elements: [ASN1ObjectIdentifier.fromIdentifierString('1.2.840.10045.4.3.2')],
);

/// A distinguished name of the one common name [text].
ASN1Sequence _commonName(String text) => ASN1Sequence(
  elements: [
    ASN1Set(
      elements: [
        ASN1Sequence(
          elements: [
            ASN1ObjectIdentifier.fromIdentifierString('2.5.4.3'),
            ASN1UTF8String(utf8StringValue: text),
          ],
        ),
      ],
    ),
  ],
);

/// The SubjectPublicKeyInfo of the P-256 [point].
ASN1Sequence _publicKeyInfo(ECPoint point) => ASN1Sequence(
  elements: [
    ASN1Sequence(
      elements: [
        ASN1ObjectIdentifier.fromIdentifierString('1.2.840.10045.2.1'),
        // prime256v1
        ASN1ObjectIdentifier.fromIdentifierString('1.2.840.10045.3.1.7'),
      ],
    ),
    ASN1BitString(stringValues: point.getEncoded(false)),
  ],
);

/// The DER of [data]'s ECDSA P-256 / SHA-256 signature by [key].
Uint8List ecdsaSha256(ECPrivateKey key, Uint8List data) {
  final s = CryptoUtils.ecSign(key, data, algorithmName: 'SHA-256/ECDSA');
  return ASN1Sequence(elements: [ASN1Integer(s.r), ASN1Integer(s.s)]).encode();
}

/// [body] with its signature by [key]: a certificate or a request.
Uint8List _signed(ASN1Sequence body, ECPrivateKey key) => ASN1Sequence(
  elements: [
    body,
    _ecdsaSha256(),
    ASN1BitString(stringValues: ecdsaSha256(key, body.encode())),
  ],
).encode();

/// A P-256 key of a viewer server the gateway knows (ADR 0078). [pem] is
/// the private key: it goes to its own store alone.
final class ViewerKey {
  ViewerKey._(this.private, this.pem);

  /// A new key.
  factory ViewerKey.make() {
    final key = CryptoUtils.generateEcKeyPair().privateKey as ECPrivateKey;
    return ViewerKey._(key, CryptoUtils.encodeEcPrivateKeyToPem(key));
  }

  /// The key [pem] holds; throws when it holds none.
  factory ViewerKey.read(String pem) =>
      ViewerKey._(CryptoUtils.ecPrivateKeyFromPem(pem), pem);

  final ECPrivateKey private;
  final String pem;

  late final ASN1Sequence _spki = _publicKeyInfo(
    (private.parameters!.G * private.d)!,
  );

  /// SHA-256 (hex) of the public key's SPKI DER, as the gateway names it.
  late final sha256Hex = '${sha256.convert(_spki.encode())}';

  /// A certificate request (PKCS #10, PEM) signed by this key. The gateway
  /// reads the key alone; the subject is a word for people.
  String request() => pemText(
    'CERTIFICATE REQUEST',
    _signed(
      ASN1Sequence(
        elements: [
          ASN1Integer(BigInt.zero),
          _commonName('wyrm-studio'),
          _spki,
          // no attributes: an empty [0]
          ASN1Object(tag: 0xA0)..valueBytes = Uint8List(0),
        ],
      ),
      private,
    ),
  );

  @override
  String toString() => 'ViewerKey($sha256Hex)';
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
List<String> dnsNames(List<String> all) => [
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
/// link against those alone), good from one day before [now]; with [key]
/// the certificate is that key's. Nobody
/// signs it but its own key, so any name or address may stand in it.
ViewerCertificate makeViewerCertificate(
  List<String> names, {
  required DateTime now,
  List<String> addresses = const [],
  ViewerKey? key,
}) {
  final dns = dnsNames(names);
  final subject = dns.isEmpty ? 'wyrm-studio' : dns.first;
  final own = key ?? ViewerKey.make();
  final from = now.toUtc().subtract(const Duration(days: 1));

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
      _ecdsaSha256(),
      _commonName(subject),
      ASN1Sequence(
        elements: [
          _time(from),
          _time(from.add(const Duration(days: viewerCertificateDays))),
        ],
      ),
      _commonName(subject),
      own._spki,
      ASN1Object(tag: 0xA3)..valueBytes = extensions.encode(),
    ],
  );
  return ViewerCertificate(
    certPem: pemText('CERTIFICATE', _signed(body, own.private)),
    keyPem: own.pem,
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
    final whole = ASN1Parser(_pemBytes(certPem)).nextObject() as ASN1Sequence;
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
        !facts.serves(now, [...dnsNames(names), ..._asked(addresses)])) {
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
  _privateFolder(folder);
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
  _writePrivate(key, made.keyPem);
  cert.writeAsStringSync(made.certPem, flush: true);
  return made;
}

/// Makes [folder] the owner's alone before a key is in it: no other user
/// can open a file there at any moment, whatever mode a new file gets.
/// Throws when it cannot.
void _privateFolder(Directory folder) {
  folder.createSync(recursive: true);
  if (!Platform.isWindows) {
    final done = Process.runSync('chmod', ['700', folder.path]);
    if (done.exitCode != 0 || folder.statSync().mode & 0x3F != 0) {
      throw FileSystemException('the key folder is not private', folder.path);
    }
  }
}

/// Writes [text] to [file] so that only its owner ever reads it: a new
/// file is made private while it is empty, and takes [file]'s place.
void _writePrivate(File file, String text) {
  final fresh = File('${file.path}.new');
  if (fresh.existsSync()) {
    fresh.deleteSync();
  }
  fresh.writeAsStringSync('');
  try {
    if (!Platform.isWindows) {
      final done = Process.runSync('chmod', ['600', fresh.path]);
      if (done.exitCode != 0 || !ownerOnly(fresh)) {
        throw FileSystemException('the key file is not private', file.path);
      }
    }
    fresh
      ..writeAsStringSync(text, flush: true)
      ..renameSync(file.path);
  } on Object {
    if (fresh.existsSync()) {
      fresh.deleteSync();
    }
    rethrow;
  }
}

/// Where the private keys of this Studio's records are (ADR 0078), each
/// under a plain name. Nothing else of Studio holds a key.
abstract interface class ViewerKeys {
  /// The key [name], or null: none, or one others may read.
  ViewerKey? read(String name);

  /// Keeps [key] as [name]; throws when it cannot be kept private.
  void write(String name, ViewerKey key);
  void delete(String name);
}

/// Keys as files only their owner reads, beside the key of Studio's own
/// certificate ([viewerCertificateFolder]).
final class FileViewerKeys implements ViewerKeys {
  FileViewerKeys(String directory)
    : _folder = Directory('$directory/$viewerCertificateFolder');

  final Directory _folder;

  File _file(String name) => File('${_folder.path}/server-$name.key');

  @override
  ViewerKey? read(String name) {
    final file = _file(name);
    try {
      return ownerOnly(file) ? ViewerKey.read(file.readAsStringSync()) : null;
    } on Object {
      return null;
    }
  }

  @override
  void write(String name, ViewerKey key) {
    _privateFolder(_folder);
    _writePrivate(_file(name), key.pem);
  }

  @override
  void delete(String name) {
    final file = _file(name);
    if (file.existsSync()) {
      file.deleteSync();
    }
  }
}

/// Keys for this run alone (a store in memory).
final class MemoryViewerKeys implements ViewerKeys {
  final _all = <String, ViewerKey>{};

  @override
  ViewerKey? read(String name) => _all[name];

  @override
  void write(String name, ViewerKey key) => _all[name] = key;

  @override
  void delete(String name) => _all.remove(name);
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
