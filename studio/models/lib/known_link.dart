import 'package:wyrm_core/wyrm_core.dart';

/// A driver wyrmd is built with that Studio knows by its code (the
/// `driver` choice of `sys/links` ▸ `install`): `ui` has a title and one
/// line for each, for a broker that does not describe its catalogue (no
/// `attr.catalog`, before ADR 0043).
enum KnownLink implements WireName {
  modbus('modbus'),
  opcua('opcua'),
  bacnet('bacnet'),
  s7('s7'),
  snmp('snmp'),
  mqtt('mqtt'),
  http('http'),
  prometheus('prometheus'),
  dlms('dlms'),
  mock('mock'),
  mockdev('mockdev'),
  s3('s3'),
  gdrive('gdrive'),
  webdav('webdav'),
  localfs('localfs'),
  agent('agent'),
  postgres('postgres'),
  influxdb('influxdb'),
  mongodb('mongodb'),
  mysql('mysql'),
  dynamodb('dynamodb'),
  scheduler('scheduler'),
  alarm('alarm'),
  dql('dql'),
  uplinkMqtt('uplink-mqtt'),
  uplinkSparkplug('uplink-sparkplug'),
  uplinkThingsboard('uplink-thingsboard'),
  uplinkAzure('uplink-azure'),
  uplinkAws('uplink-aws'),
  uplinkHomeassistant('uplink-homeassistant');

  const KnownLink(this.wire);

  /// The driver's code on the broker.
  @override
  final String wire;

  static KnownLink? fromWire(String wire) =>
      values.where((l) => l.wire == wire).firstOrNull;

  /// The link of the driver [driver] of a link (`sys/links`,
  /// `attr.outputs`): a driver of the broker, or a package in either form
  /// (`pkg:<name>`, `pkg:<name>-process`).
  static KnownLink? ofDriver(String driver) => fromWire(
    driver.replaceFirst(_package, '').replaceFirst(_process, ''),
  );

  static final _package = RegExp('^pkg:');
  static final _process = RegExp(r'-process$');

  /// A platform link (ADR 0074): it sends the site's live values up, and
  /// reads only what an operator grants it (`sys/links/<id>` ▸ `grant`).
  /// It has no right of its own.
  bool get readsByGrant => switch (this) {
    uplinkMqtt ||
    uplinkSparkplug ||
    uplinkThingsboard ||
    uplinkAzure ||
    uplinkAws ||
    uplinkHomeassistant => true,
    modbus ||
    opcua ||
    bacnet ||
    s7 ||
    snmp ||
    mqtt ||
    http ||
    prometheus ||
    dlms ||
    mock ||
    mockdev ||
    s3 ||
    gdrive ||
    webdav ||
    localfs ||
    agent ||
    postgres ||
    influxdb ||
    mongodb ||
    mysql ||
    dynamodb ||
    scheduler ||
    alarm ||
    dql => false,
  };

  /// It takes commands from its platform and sets points with them, only
  /// where it has a `write` grant (Home Assistant, ADR 0070).
  bool get commandsByGrant => this == uplinkHomeassistant;
}
