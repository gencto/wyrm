// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'viewer_record.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewerRecord {

/// The gateway's id of the record (32 hex digits).
 String get id; String get name; int get port;/// The certificate's end, seconds since the Unix epoch.
 int get notAfter;/// SHA-256 of the site CA the viewers' computers are to trust
/// (`AB:CD:…`).
 String get caFingerprint;/// The names and addresses its certificate stands for.
 IList<String> get names; bool get enabled;/// Why it does not serve as it should; null: nothing is wrong.
 ViewerRecordProblem? get problem;/// The name of [ViewerRecordProblem.nameRefused].
 String get refusedName;
/// Create a copy of ViewerRecord
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewerRecordCopyWith<ViewerRecord> get copyWith => _$ViewerRecordCopyWithImpl<ViewerRecord>(this as ViewerRecord, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewerRecord;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewerRecord&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.port, _this.port) || other.port == _this.port)&&(identical(other.notAfter, _this.notAfter) || other.notAfter == _this.notAfter)&&(identical(other.caFingerprint, _this.caFingerprint) || other.caFingerprint == _this.caFingerprint)&&const DeepCollectionEquality().equals(other.names, _this.names)&&(identical(other.enabled, _this.enabled) || other.enabled == _this.enabled)&&(identical(other.problem, _this.problem) || other.problem == _this.problem)&&(identical(other.refusedName, _this.refusedName) || other.refusedName == _this.refusedName));
}


@override
int get hashCode {
  final _this = this as ViewerRecord;
  return Object.hash(runtimeType,_this.id,_this.name,_this.port,_this.notAfter,_this.caFingerprint,const DeepCollectionEquality().hash(_this.names),_this.enabled,_this.problem,_this.refusedName);
}

@override
String toString() {
  final _this = this as ViewerRecord;
  return 'ViewerRecord(id: ${_this.id}, name: ${_this.name}, port: ${_this.port}, notAfter: ${_this.notAfter}, caFingerprint: ${_this.caFingerprint}, names: ${_this.names}, enabled: ${_this.enabled}, problem: ${_this.problem}, refusedName: ${_this.refusedName})';
}


}

/// @nodoc
abstract mixin class $ViewerRecordCopyWith<$Res>  {
  factory $ViewerRecordCopyWith(ViewerRecord value, $Res Function(ViewerRecord) _then) = _$ViewerRecordCopyWithImpl;
@useResult
$Res call({
 String id, String name, int port, int notAfter, String caFingerprint, IList<String> names, bool enabled, ViewerRecordProblem? problem, String refusedName
});




}
/// @nodoc
class _$ViewerRecordCopyWithImpl<$Res>
    implements $ViewerRecordCopyWith<$Res> {
  _$ViewerRecordCopyWithImpl(this._self, this._then);

  final ViewerRecord _self;
  final $Res Function(ViewerRecord) _then;

/// Create a copy of ViewerRecord
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? name = null,Object? port = null,Object? notAfter = null,Object? caFingerprint = null,Object? names = null,Object? enabled = null,Object? problem = freezed,Object? refusedName = null,}) {
  return _then(ViewerRecord(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,port: null == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int,notAfter: null == notAfter ? _self.notAfter : notAfter // ignore: cast_nullable_to_non_nullable
as int,caFingerprint: null == caFingerprint ? _self.caFingerprint : caFingerprint // ignore: cast_nullable_to_non_nullable
as String,names: null == names ? _self.names : names // ignore: cast_nullable_to_non_nullable
as IList<String>,enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,problem: freezed == problem ? _self.problem : problem // ignore: cast_nullable_to_non_nullable
as ViewerRecordProblem?,refusedName: null == refusedName ? _self.refusedName : refusedName // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}



/// @nodoc


class _ViewerRecord implements ViewerRecord {
  const _ViewerRecord({required this.id, required this.name, required this.port, required this.notAfter, required this.caFingerprint, this.names = const IListConst([]), this.enabled = true, this.problem, this.refusedName = ''});
  

/// The gateway's id of the record (32 hex digits).
@override final  String id;
@override final  String name;
@override final  int port;
/// The certificate's end, seconds since the Unix epoch.
@override final  int notAfter;
/// SHA-256 of the site CA the viewers' computers are to trust
/// (`AB:CD:…`).
@override final  String caFingerprint;
/// The names and addresses its certificate stands for.
@override@JsonKey() final  IList<String> names;
@override@JsonKey() final  bool enabled;
/// Why it does not serve as it should; null: nothing is wrong.
@override final  ViewerRecordProblem? problem;
/// The name of [ViewerRecordProblem.nameRefused].
@override@JsonKey() final  String refusedName;

/// Create a copy of ViewerRecord
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewerRecordCopyWith<_ViewerRecord> get copyWith => __$ViewerRecordCopyWithImpl<_ViewerRecord>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewerRecord&&(identical(other.id, id) || other.id == id)&&(identical(other.name, name) || other.name == name)&&(identical(other.port, port) || other.port == port)&&(identical(other.notAfter, notAfter) || other.notAfter == notAfter)&&(identical(other.caFingerprint, caFingerprint) || other.caFingerprint == caFingerprint)&&const DeepCollectionEquality().equals(other.names, names)&&(identical(other.enabled, enabled) || other.enabled == enabled)&&(identical(other.problem, problem) || other.problem == problem)&&(identical(other.refusedName, refusedName) || other.refusedName == refusedName));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,name,port,notAfter,caFingerprint,const DeepCollectionEquality().hash(names),enabled,problem,refusedName);
}

@override
String toString() {
    return 'ViewerRecord(id: $id, name: $name, port: $port, notAfter: $notAfter, caFingerprint: $caFingerprint, names: $names, enabled: $enabled, problem: $problem, refusedName: $refusedName)';
}


}

/// @nodoc
abstract mixin class _$ViewerRecordCopyWith<$Res> implements $ViewerRecordCopyWith<$Res> {
  factory _$ViewerRecordCopyWith(_ViewerRecord value, $Res Function(_ViewerRecord) _then) = __$ViewerRecordCopyWithImpl;
@override @useResult
$Res call({
 String id, String name, int port, int notAfter, String caFingerprint, IList<String> names, bool enabled, ViewerRecordProblem? problem, String refusedName
});




}
/// @nodoc
class __$ViewerRecordCopyWithImpl<$Res>
    implements _$ViewerRecordCopyWith<$Res> {
  __$ViewerRecordCopyWithImpl(this._self, this._then);

  final _ViewerRecord _self;
  final $Res Function(_ViewerRecord) _then;

/// Create a copy of ViewerRecord
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? name = null,Object? port = null,Object? notAfter = null,Object? caFingerprint = null,Object? names = null,Object? enabled = null,Object? problem = freezed,Object? refusedName = null,}) {
  return _then(_ViewerRecord(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,port: null == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int,notAfter: null == notAfter ? _self.notAfter : notAfter // ignore: cast_nullable_to_non_nullable
as int,caFingerprint: null == caFingerprint ? _self.caFingerprint : caFingerprint // ignore: cast_nullable_to_non_nullable
as String,names: null == names ? _self.names : names // ignore: cast_nullable_to_non_nullable
as IList<String>,enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,problem: freezed == problem ? _self.problem : problem // ignore: cast_nullable_to_non_nullable
as ViewerRecordProblem?,refusedName: null == refusedName ? _self.refusedName : refusedName // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
