// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_share.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewShare {

/// *Share views* is on (kept in Studio's settings).
 bool get on;/// The port the server listens on (loopback); null while it does not:
/// the setting is off, nobody is logged in, or [fault].
 int? get port;/// Why it does not listen though [on] and somebody is logged in.
 ViewShareFault? get fault;/// *Open to the network* is on (kept in Studio's settings): other
/// computers may open the views, over HTTPS; off: this computer only.
 bool get network;/// The port the server is to listen on (kept in Studio's settings).
 int get portSetting;/// The address of this computer other computers reach it at, while
/// the server listens for them; null: this computer only.
 String? get host;/// SHA-256 of the certificate the server presents to other computers
/// (`AB:CD:…`); null while it serves this computer only.
 String? get fingerprint;/// The server presents the certificate of the site's CA (ADR 0078),
/// not Studio's own; [fingerprint] is null then.
 bool get certified;/// The gateway in use registers viewer servers (`/api/info`).
 bool get offered;/// This Studio's record at that gateway.
 ViewerRecord? get record;/// The names a registration proposes: this computer's addresses, then
/// its name.
 IList<String> get proposed;
/// Create a copy of ViewShare
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewShareCopyWith<ViewShare> get copyWith => _$ViewShareCopyWithImpl<ViewShare>(this as ViewShare, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewShare;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewShare&&(identical(other.on, _this.on) || other.on == _this.on)&&(identical(other.port, _this.port) || other.port == _this.port)&&(identical(other.fault, _this.fault) || other.fault == _this.fault)&&(identical(other.network, _this.network) || other.network == _this.network)&&(identical(other.portSetting, _this.portSetting) || other.portSetting == _this.portSetting)&&(identical(other.host, _this.host) || other.host == _this.host)&&(identical(other.fingerprint, _this.fingerprint) || other.fingerprint == _this.fingerprint)&&(identical(other.certified, _this.certified) || other.certified == _this.certified)&&(identical(other.offered, _this.offered) || other.offered == _this.offered)&&(identical(other.record, _this.record) || other.record == _this.record)&&const DeepCollectionEquality().equals(other.proposed, _this.proposed));
}


@override
int get hashCode {
  final _this = this as ViewShare;
  return Object.hash(runtimeType,_this.on,_this.port,_this.fault,_this.network,_this.portSetting,_this.host,_this.fingerprint,_this.certified,_this.offered,_this.record,const DeepCollectionEquality().hash(_this.proposed));
}

@override
String toString() {
  final _this = this as ViewShare;
  return 'ViewShare(on: ${_this.on}, port: ${_this.port}, fault: ${_this.fault}, network: ${_this.network}, portSetting: ${_this.portSetting}, host: ${_this.host}, fingerprint: ${_this.fingerprint}, certified: ${_this.certified}, offered: ${_this.offered}, record: ${_this.record}, proposed: ${_this.proposed})';
}


}

/// @nodoc
abstract mixin class $ViewShareCopyWith<$Res>  {
  factory $ViewShareCopyWith(ViewShare value, $Res Function(ViewShare) _then) = _$ViewShareCopyWithImpl;
@useResult
$Res call({
 bool on, int? port, ViewShareFault? fault, bool network, int portSetting, String? host, String? fingerprint, bool certified, bool offered, ViewerRecord? record, IList<String> proposed
});


$ViewerRecordCopyWith<$Res>? get record;

}
/// @nodoc
class _$ViewShareCopyWithImpl<$Res>
    implements $ViewShareCopyWith<$Res> {
  _$ViewShareCopyWithImpl(this._self, this._then);

  final ViewShare _self;
  final $Res Function(ViewShare) _then;

/// Create a copy of ViewShare
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? on = null,Object? port = freezed,Object? fault = freezed,Object? network = null,Object? portSetting = null,Object? host = freezed,Object? fingerprint = freezed,Object? certified = null,Object? offered = null,Object? record = freezed,Object? proposed = null,}) {
  return _then(ViewShare(
on: null == on ? _self.on : on // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int?,fault: freezed == fault ? _self.fault : fault // ignore: cast_nullable_to_non_nullable
as ViewShareFault?,network: null == network ? _self.network : network // ignore: cast_nullable_to_non_nullable
as bool,portSetting: null == portSetting ? _self.portSetting : portSetting // ignore: cast_nullable_to_non_nullable
as int,host: freezed == host ? _self.host : host // ignore: cast_nullable_to_non_nullable
as String?,fingerprint: freezed == fingerprint ? _self.fingerprint : fingerprint // ignore: cast_nullable_to_non_nullable
as String?,certified: null == certified ? _self.certified : certified // ignore: cast_nullable_to_non_nullable
as bool,offered: null == offered ? _self.offered : offered // ignore: cast_nullable_to_non_nullable
as bool,record: freezed == record ? _self.record : record // ignore: cast_nullable_to_non_nullable
as ViewerRecord?,proposed: null == proposed ? _self.proposed : proposed // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}
/// Create a copy of ViewShare
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewerRecordCopyWith<$Res>? get record {
    if (_self.record == null) {
    return null;
  }

  return $ViewerRecordCopyWith<$Res>(_self.record!, (value) {
    return _then(_self.copyWith(record: value));
  });
}
}



/// @nodoc


class _ViewShare extends ViewShare {
  const _ViewShare({this.on = false, this.port, this.fault, this.network = false, this.portSetting = ViewShare.defaultPort, this.host, this.fingerprint, this.certified = false, this.offered = false, this.record, this.proposed = const IListConst([])}): super._();
  

/// *Share views* is on (kept in Studio's settings).
@override@JsonKey() final  bool on;
/// The port the server listens on (loopback); null while it does not:
/// the setting is off, nobody is logged in, or [fault].
@override final  int? port;
/// Why it does not listen though [on] and somebody is logged in.
@override final  ViewShareFault? fault;
/// *Open to the network* is on (kept in Studio's settings): other
/// computers may open the views, over HTTPS; off: this computer only.
@override@JsonKey() final  bool network;
/// The port the server is to listen on (kept in Studio's settings).
@override@JsonKey() final  int portSetting;
/// The address of this computer other computers reach it at, while
/// the server listens for them; null: this computer only.
@override final  String? host;
/// SHA-256 of the certificate the server presents to other computers
/// (`AB:CD:…`); null while it serves this computer only.
@override final  String? fingerprint;
/// The server presents the certificate of the site's CA (ADR 0078),
/// not Studio's own; [fingerprint] is null then.
@override@JsonKey() final  bool certified;
/// The gateway in use registers viewer servers (`/api/info`).
@override@JsonKey() final  bool offered;
/// This Studio's record at that gateway.
@override final  ViewerRecord? record;
/// The names a registration proposes: this computer's addresses, then
/// its name.
@override@JsonKey() final  IList<String> proposed;

/// Create a copy of ViewShare
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewShareCopyWith<_ViewShare> get copyWith => __$ViewShareCopyWithImpl<_ViewShare>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewShare&&(identical(other.on, on) || other.on == on)&&(identical(other.port, port) || other.port == port)&&(identical(other.fault, fault) || other.fault == fault)&&(identical(other.network, network) || other.network == network)&&(identical(other.portSetting, portSetting) || other.portSetting == portSetting)&&(identical(other.host, host) || other.host == host)&&(identical(other.fingerprint, fingerprint) || other.fingerprint == fingerprint)&&(identical(other.certified, certified) || other.certified == certified)&&(identical(other.offered, offered) || other.offered == offered)&&(identical(other.record, record) || other.record == record)&&const DeepCollectionEquality().equals(other.proposed, proposed));
}


@override
int get hashCode {
    return Object.hash(runtimeType,on,port,fault,network,portSetting,host,fingerprint,certified,offered,record,const DeepCollectionEquality().hash(proposed));
}

@override
String toString() {
    return 'ViewShare(on: $on, port: $port, fault: $fault, network: $network, portSetting: $portSetting, host: $host, fingerprint: $fingerprint, certified: $certified, offered: $offered, record: $record, proposed: $proposed)';
}


}

/// @nodoc
abstract mixin class _$ViewShareCopyWith<$Res> implements $ViewShareCopyWith<$Res> {
  factory _$ViewShareCopyWith(_ViewShare value, $Res Function(_ViewShare) _then) = __$ViewShareCopyWithImpl;
@override @useResult
$Res call({
 bool on, int? port, ViewShareFault? fault, bool network, int portSetting, String? host, String? fingerprint, bool certified, bool offered, ViewerRecord? record, IList<String> proposed
});


@override $ViewerRecordCopyWith<$Res>? get record;

}
/// @nodoc
class __$ViewShareCopyWithImpl<$Res>
    implements _$ViewShareCopyWith<$Res> {
  __$ViewShareCopyWithImpl(this._self, this._then);

  final _ViewShare _self;
  final $Res Function(_ViewShare) _then;

/// Create a copy of ViewShare
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? on = null,Object? port = freezed,Object? fault = freezed,Object? network = null,Object? portSetting = null,Object? host = freezed,Object? fingerprint = freezed,Object? certified = null,Object? offered = null,Object? record = freezed,Object? proposed = null,}) {
  return _then(_ViewShare(
on: null == on ? _self.on : on // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int?,fault: freezed == fault ? _self.fault : fault // ignore: cast_nullable_to_non_nullable
as ViewShareFault?,network: null == network ? _self.network : network // ignore: cast_nullable_to_non_nullable
as bool,portSetting: null == portSetting ? _self.portSetting : portSetting // ignore: cast_nullable_to_non_nullable
as int,host: freezed == host ? _self.host : host // ignore: cast_nullable_to_non_nullable
as String?,fingerprint: freezed == fingerprint ? _self.fingerprint : fingerprint // ignore: cast_nullable_to_non_nullable
as String?,certified: null == certified ? _self.certified : certified // ignore: cast_nullable_to_non_nullable
as bool,offered: null == offered ? _self.offered : offered // ignore: cast_nullable_to_non_nullable
as bool,record: freezed == record ? _self.record : record // ignore: cast_nullable_to_non_nullable
as ViewerRecord?,proposed: null == proposed ? _self.proposed : proposed // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}

/// Create a copy of ViewShare
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewerRecordCopyWith<$Res>? get record {
    if (_self.record == null) {
    return null;
  }

  return $ViewerRecordCopyWith<$Res>(_self.record!, (value) {
    return _then(_self.copyWith(record: value));
  });
}
}

// dart format on
