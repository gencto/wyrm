// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'viewer_types.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$GatewayViewer {

/// 32 lower-case hex digits, made by the gateway.
 String get id; String get name;/// The names and addresses browsers open it at, as the gateway holds
/// them.
 List<String> get names; int get port;/// `user:<name>` of the admin who registered it.
 String get by;/// Seconds since the Unix epoch.
 int get at; bool get enabled;/// SHA-256 (hex) of the key's SPKI DER.
 String get keySha256;
/// Create a copy of GatewayViewer
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewayViewerCopyWith<GatewayViewer> get copyWith => _$GatewayViewerCopyWithImpl<GatewayViewer>(this as GatewayViewer, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewayViewer;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewayViewer&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.name, _this.name) || other.name == _this.name)&&const DeepCollectionEquality().equals(other.names, _this.names)&&(identical(other.port, _this.port) || other.port == _this.port)&&(identical(other.by, _this.by) || other.by == _this.by)&&(identical(other.at, _this.at) || other.at == _this.at)&&(identical(other.enabled, _this.enabled) || other.enabled == _this.enabled)&&(identical(other.keySha256, _this.keySha256) || other.keySha256 == _this.keySha256));
}


@override
int get hashCode {
  final _this = this as GatewayViewer;
  return Object.hash(runtimeType,_this.id,_this.name,const DeepCollectionEquality().hash(_this.names),_this.port,_this.by,_this.at,_this.enabled,_this.keySha256);
}

@override
String toString() {
  final _this = this as GatewayViewer;
  return 'GatewayViewer(id: ${_this.id}, name: ${_this.name}, names: ${_this.names}, port: ${_this.port}, by: ${_this.by}, at: ${_this.at}, enabled: ${_this.enabled}, keySha256: ${_this.keySha256})';
}


}

/// @nodoc
abstract mixin class $GatewayViewerCopyWith<$Res>  {
  factory $GatewayViewerCopyWith(GatewayViewer value, $Res Function(GatewayViewer) _then) = _$GatewayViewerCopyWithImpl;
@useResult
$Res call({
 String id, String name, List<String> names, int port, String by, int at, bool enabled, String keySha256
});




}
/// @nodoc
class _$GatewayViewerCopyWithImpl<$Res>
    implements $GatewayViewerCopyWith<$Res> {
  _$GatewayViewerCopyWithImpl(this._self, this._then);

  final GatewayViewer _self;
  final $Res Function(GatewayViewer) _then;

/// Create a copy of GatewayViewer
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? name = null,Object? names = null,Object? port = null,Object? by = null,Object? at = null,Object? enabled = null,Object? keySha256 = null,}) {
  return _then(GatewayViewer(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,names: null == names ? _self.names : names // ignore: cast_nullable_to_non_nullable
as List<String>,port: null == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int,by: null == by ? _self.by : by // ignore: cast_nullable_to_non_nullable
as String,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,keySha256: null == keySha256 ? _self.keySha256 : keySha256 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}


/// Adds pattern-matching-related methods to [GatewayViewer].
extension GatewayViewerPatterns on GatewayViewer {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewayViewer value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewayViewer() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewayViewer value)  $default,){
final _that = this;
switch (_that) {
case _GatewayViewer():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewayViewer value)?  $default,){
final _that = this;
switch (_that) {
case _GatewayViewer() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String id,  String name,  List<String> names,  int port,  String by,  int at,  bool enabled,  String keySha256)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewayViewer() when $default != null:
return $default(_that.id,_that.name,_that.names,_that.port,_that.by,_that.at,_that.enabled,_that.keySha256);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String id,  String name,  List<String> names,  int port,  String by,  int at,  bool enabled,  String keySha256)  $default,) {final _that = this;
switch (_that) {
case _GatewayViewer():
return $default(_that.id,_that.name,_that.names,_that.port,_that.by,_that.at,_that.enabled,_that.keySha256);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String id,  String name,  List<String> names,  int port,  String by,  int at,  bool enabled,  String keySha256)?  $default,) {final _that = this;
switch (_that) {
case _GatewayViewer() when $default != null:
return $default(_that.id,_that.name,_that.names,_that.port,_that.by,_that.at,_that.enabled,_that.keySha256);case _:
  return null;

}
}

}

/// @nodoc


class _GatewayViewer extends GatewayViewer {
  const _GatewayViewer({required this.id, required this.name, required  List<String> names, required this.port, required this.by, required this.at, required this.enabled, required this.keySha256}): _names = names,super._();
  

/// 32 lower-case hex digits, made by the gateway.
@override final  String id;
@override final  String name;
/// The names and addresses browsers open it at, as the gateway holds
/// them.
 final  List<String> _names;
/// The names and addresses browsers open it at, as the gateway holds
/// them.
@override List<String> get names {
  if (_names is EqualUnmodifiableListView) return _names;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_names);
}

@override final  int port;
/// `user:<name>` of the admin who registered it.
@override final  String by;
/// Seconds since the Unix epoch.
@override final  int at;
@override final  bool enabled;
/// SHA-256 (hex) of the key's SPKI DER.
@override final  String keySha256;

/// Create a copy of GatewayViewer
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewayViewerCopyWith<_GatewayViewer> get copyWith => __$GatewayViewerCopyWithImpl<_GatewayViewer>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewayViewer&&(identical(other.id, id) || other.id == id)&&(identical(other.name, name) || other.name == name)&&const DeepCollectionEquality().equals(other.names, _names)&&(identical(other.port, port) || other.port == port)&&(identical(other.by, by) || other.by == by)&&(identical(other.at, at) || other.at == at)&&(identical(other.enabled, enabled) || other.enabled == enabled)&&(identical(other.keySha256, keySha256) || other.keySha256 == keySha256));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,name,const DeepCollectionEquality().hash(_names),port,by,at,enabled,keySha256);
}

@override
String toString() {
    return 'GatewayViewer(id: $id, name: $name, names: $names, port: $port, by: $by, at: $at, enabled: $enabled, keySha256: $keySha256)';
}


}

/// @nodoc
abstract mixin class _$GatewayViewerCopyWith<$Res> implements $GatewayViewerCopyWith<$Res> {
  factory _$GatewayViewerCopyWith(_GatewayViewer value, $Res Function(_GatewayViewer) _then) = __$GatewayViewerCopyWithImpl;
@override @useResult
$Res call({
 String id, String name, List<String> names, int port, String by, int at, bool enabled, String keySha256
});




}
/// @nodoc
class __$GatewayViewerCopyWithImpl<$Res>
    implements _$GatewayViewerCopyWith<$Res> {
  __$GatewayViewerCopyWithImpl(this._self, this._then);

  final _GatewayViewer _self;
  final $Res Function(_GatewayViewer) _then;

/// Create a copy of GatewayViewer
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? name = null,Object? names = null,Object? port = null,Object? by = null,Object? at = null,Object? enabled = null,Object? keySha256 = null,}) {
  return _then(_GatewayViewer(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,names: null == names ? _self._names : names // ignore: cast_nullable_to_non_nullable
as List<String>,port: null == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as int,by: null == by ? _self.by : by // ignore: cast_nullable_to_non_nullable
as String,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,keySha256: null == keySha256 ? _self.keySha256 : keySha256 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$ViewerIssue {

/// One PEM certificate.
 String get certificate;/// The site CA it chains to (DER): what the viewers' computers trust.
 Uint8List get ca;/// The certificate's end, seconds since the Unix epoch.
 int get notAfter;
/// Create a copy of ViewerIssue
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewerIssueCopyWith<ViewerIssue> get copyWith => _$ViewerIssueCopyWithImpl<ViewerIssue>(this as ViewerIssue, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewerIssue;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewerIssue&&(identical(other.certificate, _this.certificate) || other.certificate == _this.certificate)&&const DeepCollectionEquality().equals(other.ca, _this.ca)&&(identical(other.notAfter, _this.notAfter) || other.notAfter == _this.notAfter));
}


@override
int get hashCode {
  final _this = this as ViewerIssue;
  return Object.hash(runtimeType,_this.certificate,const DeepCollectionEquality().hash(_this.ca),_this.notAfter);
}

@override
String toString() {
  final _this = this as ViewerIssue;
  return 'ViewerIssue(certificate: ${_this.certificate}, ca: ${_this.ca}, notAfter: ${_this.notAfter})';
}


}

/// @nodoc
abstract mixin class $ViewerIssueCopyWith<$Res>  {
  factory $ViewerIssueCopyWith(ViewerIssue value, $Res Function(ViewerIssue) _then) = _$ViewerIssueCopyWithImpl;
@useResult
$Res call({
 String certificate, Uint8List ca, int notAfter
});




}
/// @nodoc
class _$ViewerIssueCopyWithImpl<$Res>
    implements $ViewerIssueCopyWith<$Res> {
  _$ViewerIssueCopyWithImpl(this._self, this._then);

  final ViewerIssue _self;
  final $Res Function(ViewerIssue) _then;

/// Create a copy of ViewerIssue
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? certificate = null,Object? ca = null,Object? notAfter = null,}) {
  return _then(ViewerIssue(
certificate: null == certificate ? _self.certificate : certificate // ignore: cast_nullable_to_non_nullable
as String,ca: null == ca ? _self.ca : ca // ignore: cast_nullable_to_non_nullable
as Uint8List,notAfter: null == notAfter ? _self.notAfter : notAfter // ignore: cast_nullable_to_non_nullable
as int,
  ));
}

}


/// Adds pattern-matching-related methods to [ViewerIssue].
extension ViewerIssuePatterns on ViewerIssue {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _ViewerIssue value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _ViewerIssue() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _ViewerIssue value)  $default,){
final _that = this;
switch (_that) {
case _ViewerIssue():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _ViewerIssue value)?  $default,){
final _that = this;
switch (_that) {
case _ViewerIssue() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String certificate,  Uint8List ca,  int notAfter)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _ViewerIssue() when $default != null:
return $default(_that.certificate,_that.ca,_that.notAfter);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String certificate,  Uint8List ca,  int notAfter)  $default,) {final _that = this;
switch (_that) {
case _ViewerIssue():
return $default(_that.certificate,_that.ca,_that.notAfter);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String certificate,  Uint8List ca,  int notAfter)?  $default,) {final _that = this;
switch (_that) {
case _ViewerIssue() when $default != null:
return $default(_that.certificate,_that.ca,_that.notAfter);case _:
  return null;

}
}

}

/// @nodoc


class _ViewerIssue extends ViewerIssue {
  const _ViewerIssue({required this.certificate, required this.ca, required this.notAfter}): super._();
  

/// One PEM certificate.
@override final  String certificate;
/// The site CA it chains to (DER): what the viewers' computers trust.
@override final  Uint8List ca;
/// The certificate's end, seconds since the Unix epoch.
@override final  int notAfter;

/// Create a copy of ViewerIssue
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewerIssueCopyWith<_ViewerIssue> get copyWith => __$ViewerIssueCopyWithImpl<_ViewerIssue>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewerIssue&&(identical(other.certificate, certificate) || other.certificate == certificate)&&const DeepCollectionEquality().equals(other.ca, ca)&&(identical(other.notAfter, notAfter) || other.notAfter == notAfter));
}


@override
int get hashCode {
    return Object.hash(runtimeType,certificate,const DeepCollectionEquality().hash(ca),notAfter);
}

@override
String toString() {
    return 'ViewerIssue(certificate: $certificate, ca: $ca, notAfter: $notAfter)';
}


}

/// @nodoc
abstract mixin class _$ViewerIssueCopyWith<$Res> implements $ViewerIssueCopyWith<$Res> {
  factory _$ViewerIssueCopyWith(_ViewerIssue value, $Res Function(_ViewerIssue) _then) = __$ViewerIssueCopyWithImpl;
@override @useResult
$Res call({
 String certificate, Uint8List ca, int notAfter
});




}
/// @nodoc
class __$ViewerIssueCopyWithImpl<$Res>
    implements _$ViewerIssueCopyWith<$Res> {
  __$ViewerIssueCopyWithImpl(this._self, this._then);

  final _ViewerIssue _self;
  final $Res Function(_ViewerIssue) _then;

/// Create a copy of ViewerIssue
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? certificate = null,Object? ca = null,Object? notAfter = null,}) {
  return _then(_ViewerIssue(
certificate: null == certificate ? _self.certificate : certificate // ignore: cast_nullable_to_non_nullable
as String,ca: null == ca ? _self.ca : ca // ignore: cast_nullable_to_non_nullable
as Uint8List,notAfter: null == notAfter ? _self.notAfter : notAfter // ignore: cast_nullable_to_non_nullable
as int,
  ));
}


}

/// @nodoc
mixin _$ViewerRegistered {

 GatewayViewer get viewer; ViewerIssue get issue;
/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewerRegisteredCopyWith<ViewerRegistered> get copyWith => _$ViewerRegisteredCopyWithImpl<ViewerRegistered>(this as ViewerRegistered, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewerRegistered;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewerRegistered&&(identical(other.viewer, _this.viewer) || other.viewer == _this.viewer)&&(identical(other.issue, _this.issue) || other.issue == _this.issue));
}


@override
int get hashCode {
  final _this = this as ViewerRegistered;
  return Object.hash(runtimeType,_this.viewer,_this.issue);
}

@override
String toString() {
  final _this = this as ViewerRegistered;
  return 'ViewerRegistered(viewer: ${_this.viewer}, issue: ${_this.issue})';
}


}

/// @nodoc
abstract mixin class $ViewerRegisteredCopyWith<$Res>  {
  factory $ViewerRegisteredCopyWith(ViewerRegistered value, $Res Function(ViewerRegistered) _then) = _$ViewerRegisteredCopyWithImpl;
@useResult
$Res call({
 GatewayViewer viewer, ViewerIssue issue
});


$GatewayViewerCopyWith<$Res> get viewer;$ViewerIssueCopyWith<$Res> get issue;

}
/// @nodoc
class _$ViewerRegisteredCopyWithImpl<$Res>
    implements $ViewerRegisteredCopyWith<$Res> {
  _$ViewerRegisteredCopyWithImpl(this._self, this._then);

  final ViewerRegistered _self;
  final $Res Function(ViewerRegistered) _then;

/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? viewer = null,Object? issue = null,}) {
  return _then(ViewerRegistered(
viewer: null == viewer ? _self.viewer : viewer // ignore: cast_nullable_to_non_nullable
as GatewayViewer,issue: null == issue ? _self.issue : issue // ignore: cast_nullable_to_non_nullable
as ViewerIssue,
  ));
}
/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$GatewayViewerCopyWith<$Res> get viewer {
  
  return $GatewayViewerCopyWith<$Res>(_self.viewer, (value) {
    return _then(_self.copyWith(viewer: value));
  });
}/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewerIssueCopyWith<$Res> get issue {
  
  return $ViewerIssueCopyWith<$Res>(_self.issue, (value) {
    return _then(_self.copyWith(issue: value));
  });
}
}


/// Adds pattern-matching-related methods to [ViewerRegistered].
extension ViewerRegisteredPatterns on ViewerRegistered {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _ViewerRegistered value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _ViewerRegistered() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _ViewerRegistered value)  $default,){
final _that = this;
switch (_that) {
case _ViewerRegistered():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _ViewerRegistered value)?  $default,){
final _that = this;
switch (_that) {
case _ViewerRegistered() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( GatewayViewer viewer,  ViewerIssue issue)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _ViewerRegistered() when $default != null:
return $default(_that.viewer,_that.issue);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( GatewayViewer viewer,  ViewerIssue issue)  $default,) {final _that = this;
switch (_that) {
case _ViewerRegistered():
return $default(_that.viewer,_that.issue);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( GatewayViewer viewer,  ViewerIssue issue)?  $default,) {final _that = this;
switch (_that) {
case _ViewerRegistered() when $default != null:
return $default(_that.viewer,_that.issue);case _:
  return null;

}
}

}

/// @nodoc


class _ViewerRegistered extends ViewerRegistered {
  const _ViewerRegistered({required this.viewer, required this.issue}): super._();
  

@override final  GatewayViewer viewer;
@override final  ViewerIssue issue;

/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewerRegisteredCopyWith<_ViewerRegistered> get copyWith => __$ViewerRegisteredCopyWithImpl<_ViewerRegistered>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewerRegistered&&(identical(other.viewer, viewer) || other.viewer == viewer)&&(identical(other.issue, issue) || other.issue == issue));
}


@override
int get hashCode {
    return Object.hash(runtimeType,viewer,issue);
}

@override
String toString() {
    return 'ViewerRegistered(viewer: $viewer, issue: $issue)';
}


}

/// @nodoc
abstract mixin class _$ViewerRegisteredCopyWith<$Res> implements $ViewerRegisteredCopyWith<$Res> {
  factory _$ViewerRegisteredCopyWith(_ViewerRegistered value, $Res Function(_ViewerRegistered) _then) = __$ViewerRegisteredCopyWithImpl;
@override @useResult
$Res call({
 GatewayViewer viewer, ViewerIssue issue
});


@override $GatewayViewerCopyWith<$Res> get viewer;@override $ViewerIssueCopyWith<$Res> get issue;

}
/// @nodoc
class __$ViewerRegisteredCopyWithImpl<$Res>
    implements _$ViewerRegisteredCopyWith<$Res> {
  __$ViewerRegisteredCopyWithImpl(this._self, this._then);

  final _ViewerRegistered _self;
  final $Res Function(_ViewerRegistered) _then;

/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? viewer = null,Object? issue = null,}) {
  return _then(_ViewerRegistered(
viewer: null == viewer ? _self.viewer : viewer // ignore: cast_nullable_to_non_nullable
as GatewayViewer,issue: null == issue ? _self.issue : issue // ignore: cast_nullable_to_non_nullable
as ViewerIssue,
  ));
}

/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$GatewayViewerCopyWith<$Res> get viewer {
  
  return $GatewayViewerCopyWith<$Res>(_self.viewer, (value) {
    return _then(_self.copyWith(viewer: value));
  });
}/// Create a copy of ViewerRegistered
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewerIssueCopyWith<$Res> get issue {
  
  return $ViewerIssueCopyWith<$Res>(_self.issue, (value) {
    return _then(_self.copyWith(issue: value));
  });
}
}

/// @nodoc
mixin _$ViewerScope {

 String get project; bool get write;
/// Create a copy of ViewerScope
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewerScopeCopyWith<ViewerScope> get copyWith => _$ViewerScopeCopyWithImpl<ViewerScope>(this as ViewerScope, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ViewerScope;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewerScope&&(identical(other.project, _this.project) || other.project == _this.project)&&(identical(other.write, _this.write) || other.write == _this.write));
}


@override
int get hashCode {
  final _this = this as ViewerScope;
  return Object.hash(runtimeType,_this.project,_this.write);
}

@override
String toString() {
  final _this = this as ViewerScope;
  return 'ViewerScope(project: ${_this.project}, write: ${_this.write})';
}


}

/// @nodoc
abstract mixin class $ViewerScopeCopyWith<$Res>  {
  factory $ViewerScopeCopyWith(ViewerScope value, $Res Function(ViewerScope) _then) = _$ViewerScopeCopyWithImpl;
@useResult
$Res call({
 String project, bool write
});




}
/// @nodoc
class _$ViewerScopeCopyWithImpl<$Res>
    implements $ViewerScopeCopyWith<$Res> {
  _$ViewerScopeCopyWithImpl(this._self, this._then);

  final ViewerScope _self;
  final $Res Function(ViewerScope) _then;

/// Create a copy of ViewerScope
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? project = null,Object? write = null,}) {
  return _then(ViewerScope(
project: null == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String,write: null == write ? _self.write : write // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}


/// Adds pattern-matching-related methods to [ViewerScope].
extension ViewerScopePatterns on ViewerScope {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _ViewerScope value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _ViewerScope() when $default != null:
return $default(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _ViewerScope value)  $default,){
final _that = this;
switch (_that) {
case _ViewerScope():
return $default(_that);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _ViewerScope value)?  $default,){
final _that = this;
switch (_that) {
case _ViewerScope() when $default != null:
return $default(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String project,  bool write)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _ViewerScope() when $default != null:
return $default(_that.project,_that.write);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String project,  bool write)  $default,) {final _that = this;
switch (_that) {
case _ViewerScope():
return $default(_that.project,_that.write);case _:
  throw StateError('Unexpected subclass');

}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String project,  bool write)?  $default,) {final _that = this;
switch (_that) {
case _ViewerScope() when $default != null:
return $default(_that.project,_that.write);case _:
  return null;

}
}

}

/// @nodoc


class _ViewerScope extends ViewerScope {
  const _ViewerScope({required this.project, required this.write}): super._();
  

@override final  String project;
@override final  bool write;

/// Create a copy of ViewerScope
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ViewerScopeCopyWith<_ViewerScope> get copyWith => __$ViewerScopeCopyWithImpl<_ViewerScope>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ViewerScope&&(identical(other.project, project) || other.project == project)&&(identical(other.write, write) || other.write == write));
}


@override
int get hashCode {
    return Object.hash(runtimeType,project,write);
}

@override
String toString() {
    return 'ViewerScope(project: $project, write: $write)';
}


}

/// @nodoc
abstract mixin class _$ViewerScopeCopyWith<$Res> implements $ViewerScopeCopyWith<$Res> {
  factory _$ViewerScopeCopyWith(_ViewerScope value, $Res Function(_ViewerScope) _then) = __$ViewerScopeCopyWithImpl;
@override @useResult
$Res call({
 String project, bool write
});




}
/// @nodoc
class __$ViewerScopeCopyWithImpl<$Res>
    implements _$ViewerScopeCopyWith<$Res> {
  __$ViewerScopeCopyWithImpl(this._self, this._then);

  final _ViewerScope _self;
  final $Res Function(_ViewerScope) _then;

/// Create a copy of ViewerScope
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? project = null,Object? write = null,}) {
  return _then(_ViewerScope(
project: null == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String,write: null == write ? _self.write : write // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
