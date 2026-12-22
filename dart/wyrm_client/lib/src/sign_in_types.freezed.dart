// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'sign_in_types.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$RefusalFacts {

 String? get label; List<String> get hosts; int? get timeoutS; String? get name; String? get detail;
/// Create a copy of RefusalFacts
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RefusalFactsCopyWith<RefusalFacts> get copyWith => _$RefusalFactsCopyWithImpl<RefusalFacts>(this as RefusalFacts, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as RefusalFacts;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RefusalFacts&&(identical(other.label, _this.label) || other.label == _this.label)&&const DeepCollectionEquality().equals(other.hosts, _this.hosts)&&(identical(other.timeoutS, _this.timeoutS) || other.timeoutS == _this.timeoutS)&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.detail, _this.detail) || other.detail == _this.detail));
}


@override
int get hashCode {
  final _this = this as RefusalFacts;
  return Object.hash(runtimeType,_this.label,const DeepCollectionEquality().hash(_this.hosts),_this.timeoutS,_this.name,_this.detail);
}

@override
String toString() {
  final _this = this as RefusalFacts;
  return 'RefusalFacts(label: ${_this.label}, hosts: ${_this.hosts}, timeoutS: ${_this.timeoutS}, name: ${_this.name}, detail: ${_this.detail})';
}


}

/// @nodoc
abstract mixin class $RefusalFactsCopyWith<$Res>  {
  factory $RefusalFactsCopyWith(RefusalFacts value, $Res Function(RefusalFacts) _then) = _$RefusalFactsCopyWithImpl;
@useResult
$Res call({
 String? label, List<String> hosts, int? timeoutS, String? name, String? detail
});




}
/// @nodoc
class _$RefusalFactsCopyWithImpl<$Res>
    implements $RefusalFactsCopyWith<$Res> {
  _$RefusalFactsCopyWithImpl(this._self, this._then);

  final RefusalFacts _self;
  final $Res Function(RefusalFacts) _then;

/// Create a copy of RefusalFacts
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? label = freezed,Object? hosts = null,Object? timeoutS = freezed,Object? name = freezed,Object? detail = freezed,}) {
  return _then(RefusalFacts(
label: freezed == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String?,hosts: null == hosts ? _self.hosts : hosts // ignore: cast_nullable_to_non_nullable
as List<String>,timeoutS: freezed == timeoutS ? _self.timeoutS : timeoutS // ignore: cast_nullable_to_non_nullable
as int?,name: freezed == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String?,detail: freezed == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}


/// Adds pattern-matching-related methods to [RefusalFacts].
extension RefusalFactsPatterns on RefusalFacts {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _RefusalFacts value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _RefusalFacts() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _RefusalFacts value)  $default,){
final _that = this;
switch (_that) {
case _RefusalFacts():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _RefusalFacts value)?  $default,){
final _that = this;
switch (_that) {
case _RefusalFacts() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String? label,  List<String> hosts,  int? timeoutS,  String? name,  String? detail)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _RefusalFacts() when $default != null:
return $default(_that.label,_that.hosts,_that.timeoutS,_that.name,_that.detail);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String? label,  List<String> hosts,  int? timeoutS,  String? name,  String? detail)  $default,) {final _that = this;
switch (_that) {
case _RefusalFacts():
return $default(_that.label,_that.hosts,_that.timeoutS,_that.name,_that.detail);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String? label,  List<String> hosts,  int? timeoutS,  String? name,  String? detail)?  $default,) {final _that = this;
switch (_that) {
case _RefusalFacts() when $default != null:
return $default(_that.label,_that.hosts,_that.timeoutS,_that.name,_that.detail);case _:
  return null;

}
}

}

/// @nodoc


class _RefusalFacts extends RefusalFacts {
  const _RefusalFacts({this.label,  List<String> hosts = const <String>[], this.timeoutS, this.name, this.detail}): _hosts = hosts,super._();
  

@override final  String? label;
 final  List<String> _hosts;
@override@JsonKey() List<String> get hosts {
  if (_hosts is EqualUnmodifiableListView) return _hosts;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_hosts);
}

@override final  int? timeoutS;
@override final  String? name;
@override final  String? detail;

/// Create a copy of RefusalFacts
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$RefusalFactsCopyWith<_RefusalFacts> get copyWith => __$RefusalFactsCopyWithImpl<_RefusalFacts>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _RefusalFacts&&(identical(other.label, label) || other.label == label)&&const DeepCollectionEquality().equals(other.hosts, _hosts)&&(identical(other.timeoutS, timeoutS) || other.timeoutS == timeoutS)&&(identical(other.name, name) || other.name == name)&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,label,const DeepCollectionEquality().hash(_hosts),timeoutS,name,detail);
}

@override
String toString() {
    return 'RefusalFacts(label: $label, hosts: $hosts, timeoutS: $timeoutS, name: $name, detail: $detail)';
}


}

/// @nodoc
abstract mixin class _$RefusalFactsCopyWith<$Res> implements $RefusalFactsCopyWith<$Res> {
  factory _$RefusalFactsCopyWith(_RefusalFacts value, $Res Function(_RefusalFacts) _then) = __$RefusalFactsCopyWithImpl;
@override @useResult
$Res call({
 String? label, List<String> hosts, int? timeoutS, String? name, String? detail
});




}
/// @nodoc
class __$RefusalFactsCopyWithImpl<$Res>
    implements _$RefusalFactsCopyWith<$Res> {
  __$RefusalFactsCopyWithImpl(this._self, this._then);

  final _RefusalFacts _self;
  final $Res Function(_RefusalFacts) _then;

/// Create a copy of RefusalFacts
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? label = freezed,Object? hosts = null,Object? timeoutS = freezed,Object? name = freezed,Object? detail = freezed,}) {
  return _then(_RefusalFacts(
label: freezed == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String?,hosts: null == hosts ? _self._hosts : hosts // ignore: cast_nullable_to_non_nullable
as List<String>,timeoutS: freezed == timeoutS ? _self.timeoutS : timeoutS // ignore: cast_nullable_to_non_nullable
as int?,name: freezed == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String?,detail: freezed == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

/// @nodoc
mixin _$SignInOption {

 String get id;/// [SourceKind.unknown]: a kind of a newer gateway, which this client
/// cannot sign in with.
 SourceKind get kind; String get label; SignInIcon get icon;/// Every how many days a device key of this method's people needs a
/// full sign-in (in place of `devices.password_every_days`). Null from
/// a gateway older than the field (2026-12-22).
 int? get reauthDays;
/// Create a copy of SignInOption
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInOptionCopyWith<SignInOption> get copyWith => _$SignInOptionCopyWithImpl<SignInOption>(this as SignInOption, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInOption;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInOption&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.kind, _this.kind) || other.kind == _this.kind)&&(identical(other.label, _this.label) || other.label == _this.label)&&(identical(other.icon, _this.icon) || other.icon == _this.icon)&&(identical(other.reauthDays, _this.reauthDays) || other.reauthDays == _this.reauthDays));
}


@override
int get hashCode {
  final _this = this as SignInOption;
  return Object.hash(runtimeType,_this.id,_this.kind,_this.label,_this.icon,_this.reauthDays);
}

@override
String toString() {
  final _this = this as SignInOption;
  return 'SignInOption(id: ${_this.id}, kind: ${_this.kind}, label: ${_this.label}, icon: ${_this.icon}, reauthDays: ${_this.reauthDays})';
}


}

/// @nodoc
abstract mixin class $SignInOptionCopyWith<$Res>  {
  factory $SignInOptionCopyWith(SignInOption value, $Res Function(SignInOption) _then) = _$SignInOptionCopyWithImpl;
@useResult
$Res call({
 String id, SourceKind kind, String label, SignInIcon icon, int? reauthDays
});




}
/// @nodoc
class _$SignInOptionCopyWithImpl<$Res>
    implements $SignInOptionCopyWith<$Res> {
  _$SignInOptionCopyWithImpl(this._self, this._then);

  final SignInOption _self;
  final $Res Function(SignInOption) _then;

/// Create a copy of SignInOption
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? kind = null,Object? label = null,Object? icon = null,Object? reauthDays = freezed,}) {
  return _then(SignInOption(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,kind: null == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as SourceKind,label: null == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String,icon: null == icon ? _self.icon : icon // ignore: cast_nullable_to_non_nullable
as SignInIcon,reauthDays: freezed == reauthDays ? _self.reauthDays : reauthDays // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}

}


/// Adds pattern-matching-related methods to [SignInOption].
extension SignInOptionPatterns on SignInOption {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SignInOption value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SignInOption() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SignInOption value)  $default,){
final _that = this;
switch (_that) {
case _SignInOption():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SignInOption value)?  $default,){
final _that = this;
switch (_that) {
case _SignInOption() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String id,  SourceKind kind,  String label,  SignInIcon icon,  int? reauthDays)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SignInOption() when $default != null:
return $default(_that.id,_that.kind,_that.label,_that.icon,_that.reauthDays);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String id,  SourceKind kind,  String label,  SignInIcon icon,  int? reauthDays)  $default,) {final _that = this;
switch (_that) {
case _SignInOption():
return $default(_that.id,_that.kind,_that.label,_that.icon,_that.reauthDays);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String id,  SourceKind kind,  String label,  SignInIcon icon,  int? reauthDays)?  $default,) {final _that = this;
switch (_that) {
case _SignInOption() when $default != null:
return $default(_that.id,_that.kind,_that.label,_that.icon,_that.reauthDays);case _:
  return null;

}
}

}

/// @nodoc


class _SignInOption extends SignInOption {
  const _SignInOption({required this.id, required this.kind, required this.label, this.icon = SignInIcon.generic, this.reauthDays}): super._();
  

@override final  String id;
/// [SourceKind.unknown]: a kind of a newer gateway, which this client
/// cannot sign in with.
@override final  SourceKind kind;
@override final  String label;
@override@JsonKey() final  SignInIcon icon;
/// Every how many days a device key of this method's people needs a
/// full sign-in (in place of `devices.password_every_days`). Null from
/// a gateway older than the field (2026-12-22).
@override final  int? reauthDays;

/// Create a copy of SignInOption
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SignInOptionCopyWith<_SignInOption> get copyWith => __$SignInOptionCopyWithImpl<_SignInOption>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SignInOption&&(identical(other.id, id) || other.id == id)&&(identical(other.kind, kind) || other.kind == kind)&&(identical(other.label, label) || other.label == label)&&(identical(other.icon, icon) || other.icon == icon)&&(identical(other.reauthDays, reauthDays) || other.reauthDays == reauthDays));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,kind,label,icon,reauthDays);
}

@override
String toString() {
    return 'SignInOption(id: $id, kind: $kind, label: $label, icon: $icon, reauthDays: $reauthDays)';
}


}

/// @nodoc
abstract mixin class _$SignInOptionCopyWith<$Res> implements $SignInOptionCopyWith<$Res> {
  factory _$SignInOptionCopyWith(_SignInOption value, $Res Function(_SignInOption) _then) = __$SignInOptionCopyWithImpl;
@override @useResult
$Res call({
 String id, SourceKind kind, String label, SignInIcon icon, int? reauthDays
});




}
/// @nodoc
class __$SignInOptionCopyWithImpl<$Res>
    implements _$SignInOptionCopyWith<$Res> {
  __$SignInOptionCopyWithImpl(this._self, this._then);

  final _SignInOption _self;
  final $Res Function(_SignInOption) _then;

/// Create a copy of SignInOption
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? kind = null,Object? label = null,Object? icon = null,Object? reauthDays = freezed,}) {
  return _then(_SignInOption(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,kind: null == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as SourceKind,label: null == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String,icon: null == icon ? _self.icon : icon // ignore: cast_nullable_to_non_nullable
as SignInIcon,reauthDays: freezed == reauthDays ? _self.reauthDays : reauthDays // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

/// @nodoc
mixin _$SsoStarted {

/// The IdP's address for the system browser.
 String get url;/// Names this sign-in at the exchange.
 String get attempt;
/// Create a copy of SsoStarted
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SsoStartedCopyWith<SsoStarted> get copyWith => _$SsoStartedCopyWithImpl<SsoStarted>(this as SsoStarted, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SsoStarted;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SsoStarted&&(identical(other.url, _this.url) || other.url == _this.url)&&(identical(other.attempt, _this.attempt) || other.attempt == _this.attempt));
}


@override
int get hashCode {
  final _this = this as SsoStarted;
  return Object.hash(runtimeType,_this.url,_this.attempt);
}

@override
String toString() {
  final _this = this as SsoStarted;
  return 'SsoStarted(url: ${_this.url}, attempt: ${_this.attempt})';
}


}

/// @nodoc
abstract mixin class $SsoStartedCopyWith<$Res>  {
  factory $SsoStartedCopyWith(SsoStarted value, $Res Function(SsoStarted) _then) = _$SsoStartedCopyWithImpl;
@useResult
$Res call({
 String url, String attempt
});




}
/// @nodoc
class _$SsoStartedCopyWithImpl<$Res>
    implements $SsoStartedCopyWith<$Res> {
  _$SsoStartedCopyWithImpl(this._self, this._then);

  final SsoStarted _self;
  final $Res Function(SsoStarted) _then;

/// Create a copy of SsoStarted
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? url = null,Object? attempt = null,}) {
  return _then(SsoStarted(
url: null == url ? _self.url : url // ignore: cast_nullable_to_non_nullable
as String,attempt: null == attempt ? _self.attempt : attempt // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}


/// Adds pattern-matching-related methods to [SsoStarted].
extension SsoStartedPatterns on SsoStarted {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SsoStarted value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SsoStarted() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SsoStarted value)  $default,){
final _that = this;
switch (_that) {
case _SsoStarted():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SsoStarted value)?  $default,){
final _that = this;
switch (_that) {
case _SsoStarted() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String url,  String attempt)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SsoStarted() when $default != null:
return $default(_that.url,_that.attempt);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String url,  String attempt)  $default,) {final _that = this;
switch (_that) {
case _SsoStarted():
return $default(_that.url,_that.attempt);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String url,  String attempt)?  $default,) {final _that = this;
switch (_that) {
case _SsoStarted() when $default != null:
return $default(_that.url,_that.attempt);case _:
  return null;

}
}

}

/// @nodoc


class _SsoStarted extends SsoStarted {
  const _SsoStarted({required this.url, required this.attempt}): super._();
  

/// The IdP's address for the system browser.
@override final  String url;
/// Names this sign-in at the exchange.
@override final  String attempt;

/// Create a copy of SsoStarted
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SsoStartedCopyWith<_SsoStarted> get copyWith => __$SsoStartedCopyWithImpl<_SsoStarted>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SsoStarted&&(identical(other.url, url) || other.url == url)&&(identical(other.attempt, attempt) || other.attempt == attempt));
}


@override
int get hashCode {
    return Object.hash(runtimeType,url,attempt);
}

@override
String toString() {
    return 'SsoStarted(url: $url, attempt: $attempt)';
}


}

/// @nodoc
abstract mixin class _$SsoStartedCopyWith<$Res> implements $SsoStartedCopyWith<$Res> {
  factory _$SsoStartedCopyWith(_SsoStarted value, $Res Function(_SsoStarted) _then) = __$SsoStartedCopyWithImpl;
@override @useResult
$Res call({
 String url, String attempt
});




}
/// @nodoc
class __$SsoStartedCopyWithImpl<$Res>
    implements _$SsoStartedCopyWith<$Res> {
  __$SsoStartedCopyWithImpl(this._self, this._then);

  final _SsoStarted _self;
  final $Res Function(_SsoStarted) _then;

/// Create a copy of SsoStarted
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? url = null,Object? attempt = null,}) {
  return _then(_SsoStarted(
url: null == url ? _self.url : url // ignore: cast_nullable_to_non_nullable
as String,attempt: null == attempt ? _self.attempt : attempt // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$SsoClaim {

 String get name; String get value;
/// Create a copy of SsoClaim
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SsoClaimCopyWith<SsoClaim> get copyWith => _$SsoClaimCopyWithImpl<SsoClaim>(this as SsoClaim, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SsoClaim;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SsoClaim&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.value, _this.value) || other.value == _this.value));
}


@override
int get hashCode {
  final _this = this as SsoClaim;
  return Object.hash(runtimeType,_this.name,_this.value);
}

@override
String toString() {
  final _this = this as SsoClaim;
  return 'SsoClaim(name: ${_this.name}, value: ${_this.value})';
}


}

/// @nodoc
abstract mixin class $SsoClaimCopyWith<$Res>  {
  factory $SsoClaimCopyWith(SsoClaim value, $Res Function(SsoClaim) _then) = _$SsoClaimCopyWithImpl;
@useResult
$Res call({
 String name, String value
});




}
/// @nodoc
class _$SsoClaimCopyWithImpl<$Res>
    implements $SsoClaimCopyWith<$Res> {
  _$SsoClaimCopyWithImpl(this._self, this._then);

  final SsoClaim _self;
  final $Res Function(SsoClaim) _then;

/// Create a copy of SsoClaim
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? value = null,}) {
  return _then(SsoClaim(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,value: null == value ? _self.value : value // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}


/// Adds pattern-matching-related methods to [SsoClaim].
extension SsoClaimPatterns on SsoClaim {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SsoClaim value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SsoClaim() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SsoClaim value)  $default,){
final _that = this;
switch (_that) {
case _SsoClaim():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SsoClaim value)?  $default,){
final _that = this;
switch (_that) {
case _SsoClaim() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String name,  String value)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SsoClaim() when $default != null:
return $default(_that.name,_that.value);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String name,  String value)  $default,) {final _that = this;
switch (_that) {
case _SsoClaim():
return $default(_that.name,_that.value);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String name,  String value)?  $default,) {final _that = this;
switch (_that) {
case _SsoClaim() when $default != null:
return $default(_that.name,_that.value);case _:
  return null;

}
}

}

/// @nodoc


class _SsoClaim implements SsoClaim {
  const _SsoClaim({required this.name, required this.value});
  

@override final  String name;
@override final  String value;

/// Create a copy of SsoClaim
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SsoClaimCopyWith<_SsoClaim> get copyWith => __$SsoClaimCopyWithImpl<_SsoClaim>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SsoClaim&&(identical(other.name, name) || other.name == name)&&(identical(other.value, value) || other.value == value));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,value);
}

@override
String toString() {
    return 'SsoClaim(name: $name, value: $value)';
}


}

/// @nodoc
abstract mixin class _$SsoClaimCopyWith<$Res> implements $SsoClaimCopyWith<$Res> {
  factory _$SsoClaimCopyWith(_SsoClaim value, $Res Function(_SsoClaim) _then) = __$SsoClaimCopyWithImpl;
@override @useResult
$Res call({
 String name, String value
});




}
/// @nodoc
class __$SsoClaimCopyWithImpl<$Res>
    implements _$SsoClaimCopyWith<$Res> {
  __$SsoClaimCopyWithImpl(this._self, this._then);

  final _SsoClaim _self;
  final $Res Function(_SsoClaim) _then;

/// Create a copy of SsoClaim
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? value = null,}) {
  return _then(_SsoClaim(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,value: null == value ? _self.value : value // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$SsoTest {

 String get subject; String get name; List<String> get groups;/// The roles the groups give.
 List<String> get roles; List<SsoClaim> get claims;/// The rows of the method's attribute mapping as read (ADR 0061).
 List<AttrRead> get attributes;
/// Create a copy of SsoTest
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SsoTestCopyWith<SsoTest> get copyWith => _$SsoTestCopyWithImpl<SsoTest>(this as SsoTest, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SsoTest;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SsoTest&&(identical(other.subject, _this.subject) || other.subject == _this.subject)&&(identical(other.name, _this.name) || other.name == _this.name)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&const DeepCollectionEquality().equals(other.roles, _this.roles)&&const DeepCollectionEquality().equals(other.claims, _this.claims)&&const DeepCollectionEquality().equals(other.attributes, _this.attributes));
}


@override
int get hashCode {
  final _this = this as SsoTest;
  return Object.hash(runtimeType,_this.subject,_this.name,const DeepCollectionEquality().hash(_this.groups),const DeepCollectionEquality().hash(_this.roles),const DeepCollectionEquality().hash(_this.claims),const DeepCollectionEquality().hash(_this.attributes));
}

@override
String toString() {
  final _this = this as SsoTest;
  return 'SsoTest(subject: ${_this.subject}, name: ${_this.name}, groups: ${_this.groups}, roles: ${_this.roles}, claims: ${_this.claims}, attributes: ${_this.attributes})';
}


}

/// @nodoc
abstract mixin class $SsoTestCopyWith<$Res>  {
  factory $SsoTestCopyWith(SsoTest value, $Res Function(SsoTest) _then) = _$SsoTestCopyWithImpl;
@useResult
$Res call({
 String subject, String name, List<String> groups, List<String> roles, List<SsoClaim> claims, List<AttrRead> attributes
});




}
/// @nodoc
class _$SsoTestCopyWithImpl<$Res>
    implements $SsoTestCopyWith<$Res> {
  _$SsoTestCopyWithImpl(this._self, this._then);

  final SsoTest _self;
  final $Res Function(SsoTest) _then;

/// Create a copy of SsoTest
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? subject = null,Object? name = null,Object? groups = null,Object? roles = null,Object? claims = null,Object? attributes = null,}) {
  return _then(SsoTest(
subject: null == subject ? _self.subject : subject // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,claims: null == claims ? _self.claims : claims // ignore: cast_nullable_to_non_nullable
as List<SsoClaim>,attributes: null == attributes ? _self.attributes : attributes // ignore: cast_nullable_to_non_nullable
as List<AttrRead>,
  ));
}

}


/// Adds pattern-matching-related methods to [SsoTest].
extension SsoTestPatterns on SsoTest {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SsoTest value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SsoTest() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SsoTest value)  $default,){
final _that = this;
switch (_that) {
case _SsoTest():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SsoTest value)?  $default,){
final _that = this;
switch (_that) {
case _SsoTest() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String subject,  String name,  List<String> groups,  List<String> roles,  List<SsoClaim> claims,  List<AttrRead> attributes)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SsoTest() when $default != null:
return $default(_that.subject,_that.name,_that.groups,_that.roles,_that.claims,_that.attributes);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String subject,  String name,  List<String> groups,  List<String> roles,  List<SsoClaim> claims,  List<AttrRead> attributes)  $default,) {final _that = this;
switch (_that) {
case _SsoTest():
return $default(_that.subject,_that.name,_that.groups,_that.roles,_that.claims,_that.attributes);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String subject,  String name,  List<String> groups,  List<String> roles,  List<SsoClaim> claims,  List<AttrRead> attributes)?  $default,) {final _that = this;
switch (_that) {
case _SsoTest() when $default != null:
return $default(_that.subject,_that.name,_that.groups,_that.roles,_that.claims,_that.attributes);case _:
  return null;

}
}

}

/// @nodoc


class _SsoTest extends SsoTest {
  const _SsoTest({required this.subject, required this.name, required  List<String> groups, required  List<String> roles, required  List<SsoClaim> claims,  List<AttrRead> attributes = const <AttrRead>[]}): _groups = groups,_roles = roles,_claims = claims,_attributes = attributes,super._();
  

@override final  String subject;
@override final  String name;
 final  List<String> _groups;
@override List<String> get groups {
  if (_groups is EqualUnmodifiableListView) return _groups;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groups);
}

/// The roles the groups give.
 final  List<String> _roles;
/// The roles the groups give.
@override List<String> get roles {
  if (_roles is EqualUnmodifiableListView) return _roles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roles);
}

 final  List<SsoClaim> _claims;
@override List<SsoClaim> get claims {
  if (_claims is EqualUnmodifiableListView) return _claims;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_claims);
}

/// The rows of the method's attribute mapping as read (ADR 0061).
 final  List<AttrRead> _attributes;
/// The rows of the method's attribute mapping as read (ADR 0061).
@override@JsonKey() List<AttrRead> get attributes {
  if (_attributes is EqualUnmodifiableListView) return _attributes;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_attributes);
}


/// Create a copy of SsoTest
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SsoTestCopyWith<_SsoTest> get copyWith => __$SsoTestCopyWithImpl<_SsoTest>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SsoTest&&(identical(other.subject, subject) || other.subject == subject)&&(identical(other.name, name) || other.name == name)&&const DeepCollectionEquality().equals(other.groups, _groups)&&const DeepCollectionEquality().equals(other.roles, _roles)&&const DeepCollectionEquality().equals(other.claims, _claims)&&const DeepCollectionEquality().equals(other.attributes, _attributes));
}


@override
int get hashCode {
    return Object.hash(runtimeType,subject,name,const DeepCollectionEquality().hash(_groups),const DeepCollectionEquality().hash(_roles),const DeepCollectionEquality().hash(_claims),const DeepCollectionEquality().hash(_attributes));
}

@override
String toString() {
    return 'SsoTest(subject: $subject, name: $name, groups: $groups, roles: $roles, claims: $claims, attributes: $attributes)';
}


}

/// @nodoc
abstract mixin class _$SsoTestCopyWith<$Res> implements $SsoTestCopyWith<$Res> {
  factory _$SsoTestCopyWith(_SsoTest value, $Res Function(_SsoTest) _then) = __$SsoTestCopyWithImpl;
@override @useResult
$Res call({
 String subject, String name, List<String> groups, List<String> roles, List<SsoClaim> claims, List<AttrRead> attributes
});




}
/// @nodoc
class __$SsoTestCopyWithImpl<$Res>
    implements _$SsoTestCopyWith<$Res> {
  __$SsoTestCopyWithImpl(this._self, this._then);

  final _SsoTest _self;
  final $Res Function(_SsoTest) _then;

/// Create a copy of SsoTest
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? subject = null,Object? name = null,Object? groups = null,Object? roles = null,Object? claims = null,Object? attributes = null,}) {
  return _then(_SsoTest(
subject: null == subject ? _self.subject : subject // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,groups: null == groups ? _self._groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,roles: null == roles ? _self._roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,claims: null == claims ? _self._claims : claims // ignore: cast_nullable_to_non_nullable
as List<SsoClaim>,attributes: null == attributes ? _self._attributes : attributes // ignore: cast_nullable_to_non_nullable
as List<AttrRead>,
  ));
}


}

/// @nodoc
mixin _$RoleMapRow {

 String get group; String get role;
/// Create a copy of RoleMapRow
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RoleMapRowCopyWith<RoleMapRow> get copyWith => _$RoleMapRowCopyWithImpl<RoleMapRow>(this as RoleMapRow, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as RoleMapRow;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RoleMapRow&&(identical(other.group, _this.group) || other.group == _this.group)&&(identical(other.role, _this.role) || other.role == _this.role));
}


@override
int get hashCode {
  final _this = this as RoleMapRow;
  return Object.hash(runtimeType,_this.group,_this.role);
}

@override
String toString() {
  final _this = this as RoleMapRow;
  return 'RoleMapRow(group: ${_this.group}, role: ${_this.role})';
}


}

/// @nodoc
abstract mixin class $RoleMapRowCopyWith<$Res>  {
  factory $RoleMapRowCopyWith(RoleMapRow value, $Res Function(RoleMapRow) _then) = _$RoleMapRowCopyWithImpl;
@useResult
$Res call({
 String group, String role
});




}
/// @nodoc
class _$RoleMapRowCopyWithImpl<$Res>
    implements $RoleMapRowCopyWith<$Res> {
  _$RoleMapRowCopyWithImpl(this._self, this._then);

  final RoleMapRow _self;
  final $Res Function(RoleMapRow) _then;

/// Create a copy of RoleMapRow
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? group = null,Object? role = null,}) {
  return _then(RoleMapRow(
group: null == group ? _self.group : group // ignore: cast_nullable_to_non_nullable
as String,role: null == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}


/// Adds pattern-matching-related methods to [RoleMapRow].
extension RoleMapRowPatterns on RoleMapRow {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _RoleMapRow value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _RoleMapRow() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _RoleMapRow value)  $default,){
final _that = this;
switch (_that) {
case _RoleMapRow():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _RoleMapRow value)?  $default,){
final _that = this;
switch (_that) {
case _RoleMapRow() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String group,  String role)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _RoleMapRow() when $default != null:
return $default(_that.group,_that.role);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String group,  String role)  $default,) {final _that = this;
switch (_that) {
case _RoleMapRow():
return $default(_that.group,_that.role);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String group,  String role)?  $default,) {final _that = this;
switch (_that) {
case _RoleMapRow() when $default != null:
return $default(_that.group,_that.role);case _:
  return null;

}
}

}

/// @nodoc


class _RoleMapRow extends RoleMapRow {
  const _RoleMapRow({required this.group, required this.role}): super._();
  

@override final  String group;
@override final  String role;

/// Create a copy of RoleMapRow
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$RoleMapRowCopyWith<_RoleMapRow> get copyWith => __$RoleMapRowCopyWithImpl<_RoleMapRow>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _RoleMapRow&&(identical(other.group, group) || other.group == group)&&(identical(other.role, role) || other.role == role));
}


@override
int get hashCode {
    return Object.hash(runtimeType,group,role);
}

@override
String toString() {
    return 'RoleMapRow(group: $group, role: $role)';
}


}

/// @nodoc
abstract mixin class _$RoleMapRowCopyWith<$Res> implements $RoleMapRowCopyWith<$Res> {
  factory _$RoleMapRowCopyWith(_RoleMapRow value, $Res Function(_RoleMapRow) _then) = __$RoleMapRowCopyWithImpl;
@override @useResult
$Res call({
 String group, String role
});




}
/// @nodoc
class __$RoleMapRowCopyWithImpl<$Res>
    implements _$RoleMapRowCopyWith<$Res> {
  __$RoleMapRowCopyWithImpl(this._self, this._then);

  final _RoleMapRow _self;
  final $Res Function(_RoleMapRow) _then;

/// Create a copy of RoleMapRow
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? group = null,Object? role = null,}) {
  return _then(_RoleMapRow(
group: null == group ? _self.group : group // ignore: cast_nullable_to_non_nullable
as String,role: null == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$SignInMethodRecord {

 String get id; String get label; SignInIcon get icon; int get reauthDays; List<RoleMapRow> get roleMap; bool get secretSet;/// Seconds since the Unix epoch; null while no secret is set.
 int? get secretAt;/// The method comes from `wyrmd.json5` (a changed file wins).
 bool get fromFile;/// Off: kept with its map and secret, offered to nobody (ADR 0060 §2.6).
 bool get enabled; String? get caPem;/// The identity attributes it reads (ADR 0061); null maps nothing.
 AttrMapping? get attributes;
/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInMethodRecordCopyWith<SignInMethodRecord> get copyWith => _$SignInMethodRecordCopyWithImpl<SignInMethodRecord>(this as SignInMethodRecord, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInMethodRecord;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInMethodRecord&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.label, _this.label) || other.label == _this.label)&&(identical(other.icon, _this.icon) || other.icon == _this.icon)&&(identical(other.reauthDays, _this.reauthDays) || other.reauthDays == _this.reauthDays)&&const DeepCollectionEquality().equals(other.roleMap, _this.roleMap)&&(identical(other.secretSet, _this.secretSet) || other.secretSet == _this.secretSet)&&(identical(other.secretAt, _this.secretAt) || other.secretAt == _this.secretAt)&&(identical(other.fromFile, _this.fromFile) || other.fromFile == _this.fromFile)&&(identical(other.enabled, _this.enabled) || other.enabled == _this.enabled)&&(identical(other.caPem, _this.caPem) || other.caPem == _this.caPem)&&(identical(other.attributes, _this.attributes) || other.attributes == _this.attributes));
}


@override
int get hashCode {
  final _this = this as SignInMethodRecord;
  return Object.hash(runtimeType,_this.id,_this.label,_this.icon,_this.reauthDays,const DeepCollectionEquality().hash(_this.roleMap),_this.secretSet,_this.secretAt,_this.fromFile,_this.enabled,_this.caPem,_this.attributes);
}

@override
String toString() {
  final _this = this as SignInMethodRecord;
  return 'SignInMethodRecord(id: ${_this.id}, label: ${_this.label}, icon: ${_this.icon}, reauthDays: ${_this.reauthDays}, roleMap: ${_this.roleMap}, secretSet: ${_this.secretSet}, secretAt: ${_this.secretAt}, fromFile: ${_this.fromFile}, enabled: ${_this.enabled}, caPem: ${_this.caPem}, attributes: ${_this.attributes})';
}


}

/// @nodoc
abstract mixin class $SignInMethodRecordCopyWith<$Res>  {
  factory $SignInMethodRecordCopyWith(SignInMethodRecord value, $Res Function(SignInMethodRecord) _then) = _$SignInMethodRecordCopyWithImpl;
@useResult
$Res call({
 String id, String label, SignInIcon icon, int reauthDays, List<RoleMapRow> roleMap, bool secretSet, int? secretAt, bool fromFile, bool enabled, String? caPem, AttrMapping? attributes
});


$AttrMappingCopyWith<$Res>? get attributes;

}
/// @nodoc
class _$SignInMethodRecordCopyWithImpl<$Res>
    implements $SignInMethodRecordCopyWith<$Res> {
  _$SignInMethodRecordCopyWithImpl(this._self, this._then);

  final SignInMethodRecord _self;
  final $Res Function(SignInMethodRecord) _then;

/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? label = null,Object? icon = null,Object? reauthDays = null,Object? roleMap = null,Object? secretSet = null,Object? secretAt = freezed,Object? fromFile = null,Object? enabled = null,Object? caPem = freezed,Object? attributes = freezed,}) {
  return _then(_self.copyWith(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,label: null == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String,icon: null == icon ? _self.icon : icon // ignore: cast_nullable_to_non_nullable
as SignInIcon,reauthDays: null == reauthDays ? _self.reauthDays : reauthDays // ignore: cast_nullable_to_non_nullable
as int,roleMap: null == roleMap ? _self.roleMap : roleMap // ignore: cast_nullable_to_non_nullable
as List<RoleMapRow>,secretSet: null == secretSet ? _self.secretSet : secretSet // ignore: cast_nullable_to_non_nullable
as bool,secretAt: freezed == secretAt ? _self.secretAt : secretAt // ignore: cast_nullable_to_non_nullable
as int?,fromFile: null == fromFile ? _self.fromFile : fromFile // ignore: cast_nullable_to_non_nullable
as bool,enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,caPem: freezed == caPem ? _self.caPem : caPem // ignore: cast_nullable_to_non_nullable
as String?,attributes: freezed == attributes ? _self.attributes : attributes // ignore: cast_nullable_to_non_nullable
as AttrMapping?,
  ));
}
/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AttrMappingCopyWith<$Res>? get attributes {
    if (_self.attributes == null) {
    return null;
  }

  return $AttrMappingCopyWith<$Res>(_self.attributes!, (value) {
    return _then(_self.copyWith(attributes: value));
  });
}
}


/// Adds pattern-matching-related methods to [SignInMethodRecord].
extension SignInMethodRecordPatterns on SignInMethodRecord {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( OidcMethodRecord value)?  oidc,TResult Function( LdapMethodRecord value)?  ldap,required TResult orElse(),}){
final _that = this;
switch (_that) {
case OidcMethodRecord() when oidc != null:
return oidc(_that);case LdapMethodRecord() when ldap != null:
return ldap(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( OidcMethodRecord value)  oidc,required TResult Function( LdapMethodRecord value)  ldap,}){
final _that = this;
switch (_that) {
case OidcMethodRecord():
return oidc(_that);case LdapMethodRecord():
return ldap(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( OidcMethodRecord value)?  oidc,TResult? Function( LdapMethodRecord value)?  ldap,}){
final _that = this;
switch (_that) {
case OidcMethodRecord() when oidc != null:
return oidc(_that);case LdapMethodRecord() when ldap != null:
return ldap(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String id,  String label,  SignInIcon icon,  int reauthDays,  List<RoleMapRow> roleMap,  bool secretSet,  int? secretAt,  bool fromFile,  bool enabled,  String? caPem,  String issuer,  String clientId,  List<String> scopes,  String nameClaim,  String groupsClaim,  int recheckH,  String? redirectUri,  int? discoveredAt,  int? keys,  AttrMapping? attributes)?  oidc,TResult Function( String id,  String label,  SignInIcon icon,  int reauthDays,  List<RoleMapRow> roleMap,  bool secretSet,  int? secretAt,  bool fromFile,  bool enabled,  String? caPem,  List<String> urls,  LdapTls tls,  String bindDn,  String userBase,  String userFilter,  LdapGroupsBy groups,  bool nested,  int timeoutS,  String? groupBase,  AttrMapping? attributes)?  ldap,required TResult orElse(),}) {final _that = this;
switch (_that) {
case OidcMethodRecord() when oidc != null:
return oidc(_that.id,_that.label,_that.icon,_that.reauthDays,_that.roleMap,_that.secretSet,_that.secretAt,_that.fromFile,_that.enabled,_that.caPem,_that.issuer,_that.clientId,_that.scopes,_that.nameClaim,_that.groupsClaim,_that.recheckH,_that.redirectUri,_that.discoveredAt,_that.keys,_that.attributes);case LdapMethodRecord() when ldap != null:
return ldap(_that.id,_that.label,_that.icon,_that.reauthDays,_that.roleMap,_that.secretSet,_that.secretAt,_that.fromFile,_that.enabled,_that.caPem,_that.urls,_that.tls,_that.bindDn,_that.userBase,_that.userFilter,_that.groups,_that.nested,_that.timeoutS,_that.groupBase,_that.attributes);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String id,  String label,  SignInIcon icon,  int reauthDays,  List<RoleMapRow> roleMap,  bool secretSet,  int? secretAt,  bool fromFile,  bool enabled,  String? caPem,  String issuer,  String clientId,  List<String> scopes,  String nameClaim,  String groupsClaim,  int recheckH,  String? redirectUri,  int? discoveredAt,  int? keys,  AttrMapping? attributes)  oidc,required TResult Function( String id,  String label,  SignInIcon icon,  int reauthDays,  List<RoleMapRow> roleMap,  bool secretSet,  int? secretAt,  bool fromFile,  bool enabled,  String? caPem,  List<String> urls,  LdapTls tls,  String bindDn,  String userBase,  String userFilter,  LdapGroupsBy groups,  bool nested,  int timeoutS,  String? groupBase,  AttrMapping? attributes)  ldap,}) {final _that = this;
switch (_that) {
case OidcMethodRecord():
return oidc(_that.id,_that.label,_that.icon,_that.reauthDays,_that.roleMap,_that.secretSet,_that.secretAt,_that.fromFile,_that.enabled,_that.caPem,_that.issuer,_that.clientId,_that.scopes,_that.nameClaim,_that.groupsClaim,_that.recheckH,_that.redirectUri,_that.discoveredAt,_that.keys,_that.attributes);case LdapMethodRecord():
return ldap(_that.id,_that.label,_that.icon,_that.reauthDays,_that.roleMap,_that.secretSet,_that.secretAt,_that.fromFile,_that.enabled,_that.caPem,_that.urls,_that.tls,_that.bindDn,_that.userBase,_that.userFilter,_that.groups,_that.nested,_that.timeoutS,_that.groupBase,_that.attributes);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String id,  String label,  SignInIcon icon,  int reauthDays,  List<RoleMapRow> roleMap,  bool secretSet,  int? secretAt,  bool fromFile,  bool enabled,  String? caPem,  String issuer,  String clientId,  List<String> scopes,  String nameClaim,  String groupsClaim,  int recheckH,  String? redirectUri,  int? discoveredAt,  int? keys,  AttrMapping? attributes)?  oidc,TResult? Function( String id,  String label,  SignInIcon icon,  int reauthDays,  List<RoleMapRow> roleMap,  bool secretSet,  int? secretAt,  bool fromFile,  bool enabled,  String? caPem,  List<String> urls,  LdapTls tls,  String bindDn,  String userBase,  String userFilter,  LdapGroupsBy groups,  bool nested,  int timeoutS,  String? groupBase,  AttrMapping? attributes)?  ldap,}) {final _that = this;
switch (_that) {
case OidcMethodRecord() when oidc != null:
return oidc(_that.id,_that.label,_that.icon,_that.reauthDays,_that.roleMap,_that.secretSet,_that.secretAt,_that.fromFile,_that.enabled,_that.caPem,_that.issuer,_that.clientId,_that.scopes,_that.nameClaim,_that.groupsClaim,_that.recheckH,_that.redirectUri,_that.discoveredAt,_that.keys,_that.attributes);case LdapMethodRecord() when ldap != null:
return ldap(_that.id,_that.label,_that.icon,_that.reauthDays,_that.roleMap,_that.secretSet,_that.secretAt,_that.fromFile,_that.enabled,_that.caPem,_that.urls,_that.tls,_that.bindDn,_that.userBase,_that.userFilter,_that.groups,_that.nested,_that.timeoutS,_that.groupBase,_that.attributes);case _:
  return null;

}
}

}

/// @nodoc


class OidcMethodRecord extends SignInMethodRecord {
  const OidcMethodRecord({required this.id, required this.label, this.icon = SignInIcon.generic, this.reauthDays = 30,  List<RoleMapRow> roleMap = const <RoleMapRow>[], this.secretSet = false, this.secretAt, this.fromFile = false, this.enabled = true, this.caPem, required this.issuer, required this.clientId,  List<String> scopes = const <String>[], this.nameClaim = 'preferred_username', this.groupsClaim = 'groups', this.recheckH = 4, this.redirectUri, this.discoveredAt, this.keys, this.attributes}): _roleMap = roleMap,_scopes = scopes,super._();
  

@override final  String id;
@override final  String label;
@override@JsonKey() final  SignInIcon icon;
@override@JsonKey() final  int reauthDays;
 final  List<RoleMapRow> _roleMap;
@override@JsonKey() List<RoleMapRow> get roleMap {
  if (_roleMap is EqualUnmodifiableListView) return _roleMap;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roleMap);
}

@override@JsonKey() final  bool secretSet;
/// Seconds since the Unix epoch; null while no secret is set.
@override final  int? secretAt;
/// The method comes from `wyrmd.json5` (a changed file wins).
@override@JsonKey() final  bool fromFile;
/// Off: kept with its map and secret, offered to nobody (ADR 0060 §2.6).
@override@JsonKey() final  bool enabled;
@override final  String? caPem;
 final  String issuer;
 final  String clientId;
 final  List<String> _scopes;
@JsonKey() List<String> get scopes {
  if (_scopes is EqualUnmodifiableListView) return _scopes;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_scopes);
}

@JsonKey() final  String nameClaim;
@JsonKey() final  String groupsClaim;
@JsonKey() final  int recheckH;
/// What to add in the IdP; null while the gateway has no public URL.
 final  String? redirectUri;
/// When the discovery was last read, and the signing keys it gave.
 final  int? discoveredAt;
 final  int? keys;
/// The identity attributes it reads (ADR 0061); null maps nothing.
@override final  AttrMapping? attributes;

/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$OidcMethodRecordCopyWith<OidcMethodRecord> get copyWith => _$OidcMethodRecordCopyWithImpl<OidcMethodRecord>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is OidcMethodRecord&&(identical(other.id, id) || other.id == id)&&(identical(other.label, label) || other.label == label)&&(identical(other.icon, icon) || other.icon == icon)&&(identical(other.reauthDays, reauthDays) || other.reauthDays == reauthDays)&&const DeepCollectionEquality().equals(other.roleMap, _roleMap)&&(identical(other.secretSet, secretSet) || other.secretSet == secretSet)&&(identical(other.secretAt, secretAt) || other.secretAt == secretAt)&&(identical(other.fromFile, fromFile) || other.fromFile == fromFile)&&(identical(other.enabled, enabled) || other.enabled == enabled)&&(identical(other.caPem, caPem) || other.caPem == caPem)&&(identical(other.issuer, issuer) || other.issuer == issuer)&&(identical(other.clientId, clientId) || other.clientId == clientId)&&const DeepCollectionEquality().equals(other.scopes, _scopes)&&(identical(other.nameClaim, nameClaim) || other.nameClaim == nameClaim)&&(identical(other.groupsClaim, groupsClaim) || other.groupsClaim == groupsClaim)&&(identical(other.recheckH, recheckH) || other.recheckH == recheckH)&&(identical(other.redirectUri, redirectUri) || other.redirectUri == redirectUri)&&(identical(other.discoveredAt, discoveredAt) || other.discoveredAt == discoveredAt)&&(identical(other.keys, keys) || other.keys == keys)&&(identical(other.attributes, attributes) || other.attributes == attributes));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,id,label,icon,reauthDays,const DeepCollectionEquality().hash(_roleMap),secretSet,secretAt,fromFile,enabled,caPem,issuer,clientId,const DeepCollectionEquality().hash(_scopes),nameClaim,groupsClaim,recheckH,redirectUri,discoveredAt,keys,attributes]);
}

@override
String toString() {
    return 'SignInMethodRecord.oidc(id: $id, label: $label, icon: $icon, reauthDays: $reauthDays, roleMap: $roleMap, secretSet: $secretSet, secretAt: $secretAt, fromFile: $fromFile, enabled: $enabled, caPem: $caPem, issuer: $issuer, clientId: $clientId, scopes: $scopes, nameClaim: $nameClaim, groupsClaim: $groupsClaim, recheckH: $recheckH, redirectUri: $redirectUri, discoveredAt: $discoveredAt, keys: $keys, attributes: $attributes)';
}


}

/// @nodoc
abstract mixin class $OidcMethodRecordCopyWith<$Res> implements $SignInMethodRecordCopyWith<$Res> {
  factory $OidcMethodRecordCopyWith(OidcMethodRecord value, $Res Function(OidcMethodRecord) _then) = _$OidcMethodRecordCopyWithImpl;
@override @useResult
$Res call({
 String id, String label, SignInIcon icon, int reauthDays, List<RoleMapRow> roleMap, bool secretSet, int? secretAt, bool fromFile, bool enabled, String? caPem, String issuer, String clientId, List<String> scopes, String nameClaim, String groupsClaim, int recheckH, String? redirectUri, int? discoveredAt, int? keys, AttrMapping? attributes
});


@override $AttrMappingCopyWith<$Res>? get attributes;

}
/// @nodoc
class _$OidcMethodRecordCopyWithImpl<$Res>
    implements $OidcMethodRecordCopyWith<$Res> {
  _$OidcMethodRecordCopyWithImpl(this._self, this._then);

  final OidcMethodRecord _self;
  final $Res Function(OidcMethodRecord) _then;

/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? label = null,Object? icon = null,Object? reauthDays = null,Object? roleMap = null,Object? secretSet = null,Object? secretAt = freezed,Object? fromFile = null,Object? enabled = null,Object? caPem = freezed,Object? issuer = null,Object? clientId = null,Object? scopes = null,Object? nameClaim = null,Object? groupsClaim = null,Object? recheckH = null,Object? redirectUri = freezed,Object? discoveredAt = freezed,Object? keys = freezed,Object? attributes = freezed,}) {
  return _then(OidcMethodRecord(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,label: null == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String,icon: null == icon ? _self.icon : icon // ignore: cast_nullable_to_non_nullable
as SignInIcon,reauthDays: null == reauthDays ? _self.reauthDays : reauthDays // ignore: cast_nullable_to_non_nullable
as int,roleMap: null == roleMap ? _self._roleMap : roleMap // ignore: cast_nullable_to_non_nullable
as List<RoleMapRow>,secretSet: null == secretSet ? _self.secretSet : secretSet // ignore: cast_nullable_to_non_nullable
as bool,secretAt: freezed == secretAt ? _self.secretAt : secretAt // ignore: cast_nullable_to_non_nullable
as int?,fromFile: null == fromFile ? _self.fromFile : fromFile // ignore: cast_nullable_to_non_nullable
as bool,enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,caPem: freezed == caPem ? _self.caPem : caPem // ignore: cast_nullable_to_non_nullable
as String?,issuer: null == issuer ? _self.issuer : issuer // ignore: cast_nullable_to_non_nullable
as String,clientId: null == clientId ? _self.clientId : clientId // ignore: cast_nullable_to_non_nullable
as String,scopes: null == scopes ? _self._scopes : scopes // ignore: cast_nullable_to_non_nullable
as List<String>,nameClaim: null == nameClaim ? _self.nameClaim : nameClaim // ignore: cast_nullable_to_non_nullable
as String,groupsClaim: null == groupsClaim ? _self.groupsClaim : groupsClaim // ignore: cast_nullable_to_non_nullable
as String,recheckH: null == recheckH ? _self.recheckH : recheckH // ignore: cast_nullable_to_non_nullable
as int,redirectUri: freezed == redirectUri ? _self.redirectUri : redirectUri // ignore: cast_nullable_to_non_nullable
as String?,discoveredAt: freezed == discoveredAt ? _self.discoveredAt : discoveredAt // ignore: cast_nullable_to_non_nullable
as int?,keys: freezed == keys ? _self.keys : keys // ignore: cast_nullable_to_non_nullable
as int?,attributes: freezed == attributes ? _self.attributes : attributes // ignore: cast_nullable_to_non_nullable
as AttrMapping?,
  ));
}

/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AttrMappingCopyWith<$Res>? get attributes {
    if (_self.attributes == null) {
    return null;
  }

  return $AttrMappingCopyWith<$Res>(_self.attributes!, (value) {
    return _then(_self.copyWith(attributes: value));
  });
}
}

/// @nodoc


class LdapMethodRecord extends SignInMethodRecord {
  const LdapMethodRecord({required this.id, required this.label, this.icon = SignInIcon.directory, this.reauthDays = 30,  List<RoleMapRow> roleMap = const <RoleMapRow>[], this.secretSet = false, this.secretAt, this.fromFile = false, this.enabled = true, this.caPem,  List<String> urls = const <String>[], this.tls = LdapTls.ldaps, required this.bindDn, required this.userBase, this.userFilter = '', this.groups = LdapGroupsBy.memberOf, this.nested = true, this.timeoutS = 5, this.groupBase, this.attributes}): _roleMap = roleMap,_urls = urls,super._();
  

@override final  String id;
@override final  String label;
@override@JsonKey() final  SignInIcon icon;
@override@JsonKey() final  int reauthDays;
 final  List<RoleMapRow> _roleMap;
@override@JsonKey() List<RoleMapRow> get roleMap {
  if (_roleMap is EqualUnmodifiableListView) return _roleMap;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roleMap);
}

@override@JsonKey() final  bool secretSet;
@override final  int? secretAt;
@override@JsonKey() final  bool fromFile;
@override@JsonKey() final  bool enabled;
@override final  String? caPem;
 final  List<String> _urls;
@JsonKey() List<String> get urls {
  if (_urls is EqualUnmodifiableListView) return _urls;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_urls);
}

@JsonKey() final  LdapTls tls;
 final  String bindDn;
 final  String userBase;
/// Empty: the gateway's default filter.
@JsonKey() final  String userFilter;
@JsonKey() final  LdapGroupsBy groups;
@JsonKey() final  bool nested;
@JsonKey() final  int timeoutS;
 final  String? groupBase;
/// The identity attributes it reads (ADR 0061); null maps nothing.
@override final  AttrMapping? attributes;

/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LdapMethodRecordCopyWith<LdapMethodRecord> get copyWith => _$LdapMethodRecordCopyWithImpl<LdapMethodRecord>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is LdapMethodRecord&&(identical(other.id, id) || other.id == id)&&(identical(other.label, label) || other.label == label)&&(identical(other.icon, icon) || other.icon == icon)&&(identical(other.reauthDays, reauthDays) || other.reauthDays == reauthDays)&&const DeepCollectionEquality().equals(other.roleMap, _roleMap)&&(identical(other.secretSet, secretSet) || other.secretSet == secretSet)&&(identical(other.secretAt, secretAt) || other.secretAt == secretAt)&&(identical(other.fromFile, fromFile) || other.fromFile == fromFile)&&(identical(other.enabled, enabled) || other.enabled == enabled)&&(identical(other.caPem, caPem) || other.caPem == caPem)&&const DeepCollectionEquality().equals(other.urls, _urls)&&(identical(other.tls, tls) || other.tls == tls)&&(identical(other.bindDn, bindDn) || other.bindDn == bindDn)&&(identical(other.userBase, userBase) || other.userBase == userBase)&&(identical(other.userFilter, userFilter) || other.userFilter == userFilter)&&(identical(other.groups, groups) || other.groups == groups)&&(identical(other.nested, nested) || other.nested == nested)&&(identical(other.timeoutS, timeoutS) || other.timeoutS == timeoutS)&&(identical(other.groupBase, groupBase) || other.groupBase == groupBase)&&(identical(other.attributes, attributes) || other.attributes == attributes));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,id,label,icon,reauthDays,const DeepCollectionEquality().hash(_roleMap),secretSet,secretAt,fromFile,enabled,caPem,const DeepCollectionEquality().hash(_urls),tls,bindDn,userBase,userFilter,groups,nested,timeoutS,groupBase,attributes]);
}

@override
String toString() {
    return 'SignInMethodRecord.ldap(id: $id, label: $label, icon: $icon, reauthDays: $reauthDays, roleMap: $roleMap, secretSet: $secretSet, secretAt: $secretAt, fromFile: $fromFile, enabled: $enabled, caPem: $caPem, urls: $urls, tls: $tls, bindDn: $bindDn, userBase: $userBase, userFilter: $userFilter, groups: $groups, nested: $nested, timeoutS: $timeoutS, groupBase: $groupBase, attributes: $attributes)';
}


}

/// @nodoc
abstract mixin class $LdapMethodRecordCopyWith<$Res> implements $SignInMethodRecordCopyWith<$Res> {
  factory $LdapMethodRecordCopyWith(LdapMethodRecord value, $Res Function(LdapMethodRecord) _then) = _$LdapMethodRecordCopyWithImpl;
@override @useResult
$Res call({
 String id, String label, SignInIcon icon, int reauthDays, List<RoleMapRow> roleMap, bool secretSet, int? secretAt, bool fromFile, bool enabled, String? caPem, List<String> urls, LdapTls tls, String bindDn, String userBase, String userFilter, LdapGroupsBy groups, bool nested, int timeoutS, String? groupBase, AttrMapping? attributes
});


@override $AttrMappingCopyWith<$Res>? get attributes;

}
/// @nodoc
class _$LdapMethodRecordCopyWithImpl<$Res>
    implements $LdapMethodRecordCopyWith<$Res> {
  _$LdapMethodRecordCopyWithImpl(this._self, this._then);

  final LdapMethodRecord _self;
  final $Res Function(LdapMethodRecord) _then;

/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? label = null,Object? icon = null,Object? reauthDays = null,Object? roleMap = null,Object? secretSet = null,Object? secretAt = freezed,Object? fromFile = null,Object? enabled = null,Object? caPem = freezed,Object? urls = null,Object? tls = null,Object? bindDn = null,Object? userBase = null,Object? userFilter = null,Object? groups = null,Object? nested = null,Object? timeoutS = null,Object? groupBase = freezed,Object? attributes = freezed,}) {
  return _then(LdapMethodRecord(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,label: null == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String,icon: null == icon ? _self.icon : icon // ignore: cast_nullable_to_non_nullable
as SignInIcon,reauthDays: null == reauthDays ? _self.reauthDays : reauthDays // ignore: cast_nullable_to_non_nullable
as int,roleMap: null == roleMap ? _self._roleMap : roleMap // ignore: cast_nullable_to_non_nullable
as List<RoleMapRow>,secretSet: null == secretSet ? _self.secretSet : secretSet // ignore: cast_nullable_to_non_nullable
as bool,secretAt: freezed == secretAt ? _self.secretAt : secretAt // ignore: cast_nullable_to_non_nullable
as int?,fromFile: null == fromFile ? _self.fromFile : fromFile // ignore: cast_nullable_to_non_nullable
as bool,enabled: null == enabled ? _self.enabled : enabled // ignore: cast_nullable_to_non_nullable
as bool,caPem: freezed == caPem ? _self.caPem : caPem // ignore: cast_nullable_to_non_nullable
as String?,urls: null == urls ? _self._urls : urls // ignore: cast_nullable_to_non_nullable
as List<String>,tls: null == tls ? _self.tls : tls // ignore: cast_nullable_to_non_nullable
as LdapTls,bindDn: null == bindDn ? _self.bindDn : bindDn // ignore: cast_nullable_to_non_nullable
as String,userBase: null == userBase ? _self.userBase : userBase // ignore: cast_nullable_to_non_nullable
as String,userFilter: null == userFilter ? _self.userFilter : userFilter // ignore: cast_nullable_to_non_nullable
as String,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as LdapGroupsBy,nested: null == nested ? _self.nested : nested // ignore: cast_nullable_to_non_nullable
as bool,timeoutS: null == timeoutS ? _self.timeoutS : timeoutS // ignore: cast_nullable_to_non_nullable
as int,groupBase: freezed == groupBase ? _self.groupBase : groupBase // ignore: cast_nullable_to_non_nullable
as String?,attributes: freezed == attributes ? _self.attributes : attributes // ignore: cast_nullable_to_non_nullable
as AttrMapping?,
  ));
}

/// Create a copy of SignInMethodRecord
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AttrMappingCopyWith<$Res>? get attributes {
    if (_self.attributes == null) {
    return null;
  }

  return $AttrMappingCopyWith<$Res>(_self.attributes!, (value) {
    return _then(_self.copyWith(attributes: value));
  });
}
}

/// @nodoc
mixin _$SignInSettings {

 List<SignInMethodRecord> get methods; LocalMode get local;/// False: the mode follows the rule (`on`; `admins_only` once a method
/// exists) and no admin chose it.
 bool get localSet;
/// Create a copy of SignInSettings
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInSettingsCopyWith<SignInSettings> get copyWith => _$SignInSettingsCopyWithImpl<SignInSettings>(this as SignInSettings, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInSettings;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInSettings&&const DeepCollectionEquality().equals(other.methods, _this.methods)&&(identical(other.local, _this.local) || other.local == _this.local)&&(identical(other.localSet, _this.localSet) || other.localSet == _this.localSet));
}


@override
int get hashCode {
  final _this = this as SignInSettings;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.methods),_this.local,_this.localSet);
}

@override
String toString() {
  final _this = this as SignInSettings;
  return 'SignInSettings(methods: ${_this.methods}, local: ${_this.local}, localSet: ${_this.localSet})';
}


}

/// @nodoc
abstract mixin class $SignInSettingsCopyWith<$Res>  {
  factory $SignInSettingsCopyWith(SignInSettings value, $Res Function(SignInSettings) _then) = _$SignInSettingsCopyWithImpl;
@useResult
$Res call({
 List<SignInMethodRecord> methods, LocalMode local, bool localSet
});




}
/// @nodoc
class _$SignInSettingsCopyWithImpl<$Res>
    implements $SignInSettingsCopyWith<$Res> {
  _$SignInSettingsCopyWithImpl(this._self, this._then);

  final SignInSettings _self;
  final $Res Function(SignInSettings) _then;

/// Create a copy of SignInSettings
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? methods = null,Object? local = null,Object? localSet = null,}) {
  return _then(SignInSettings(
methods: null == methods ? _self.methods : methods // ignore: cast_nullable_to_non_nullable
as List<SignInMethodRecord>,local: null == local ? _self.local : local // ignore: cast_nullable_to_non_nullable
as LocalMode,localSet: null == localSet ? _self.localSet : localSet // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}


/// Adds pattern-matching-related methods to [SignInSettings].
extension SignInSettingsPatterns on SignInSettings {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SignInSettings value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SignInSettings() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SignInSettings value)  $default,){
final _that = this;
switch (_that) {
case _SignInSettings():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SignInSettings value)?  $default,){
final _that = this;
switch (_that) {
case _SignInSettings() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( List<SignInMethodRecord> methods,  LocalMode local,  bool localSet)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SignInSettings() when $default != null:
return $default(_that.methods,_that.local,_that.localSet);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( List<SignInMethodRecord> methods,  LocalMode local,  bool localSet)  $default,) {final _that = this;
switch (_that) {
case _SignInSettings():
return $default(_that.methods,_that.local,_that.localSet);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( List<SignInMethodRecord> methods,  LocalMode local,  bool localSet)?  $default,) {final _that = this;
switch (_that) {
case _SignInSettings() when $default != null:
return $default(_that.methods,_that.local,_that.localSet);case _:
  return null;

}
}

}

/// @nodoc


class _SignInSettings extends SignInSettings {
  const _SignInSettings({ List<SignInMethodRecord> methods = const <SignInMethodRecord>[], this.local = LocalMode.on, this.localSet = false}): _methods = methods,super._();
  

 final  List<SignInMethodRecord> _methods;
@override@JsonKey() List<SignInMethodRecord> get methods {
  if (_methods is EqualUnmodifiableListView) return _methods;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_methods);
}

@override@JsonKey() final  LocalMode local;
/// False: the mode follows the rule (`on`; `admins_only` once a method
/// exists) and no admin chose it.
@override@JsonKey() final  bool localSet;

/// Create a copy of SignInSettings
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SignInSettingsCopyWith<_SignInSettings> get copyWith => __$SignInSettingsCopyWithImpl<_SignInSettings>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SignInSettings&&const DeepCollectionEquality().equals(other.methods, _methods)&&(identical(other.local, local) || other.local == local)&&(identical(other.localSet, localSet) || other.localSet == localSet));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_methods),local,localSet);
}

@override
String toString() {
    return 'SignInSettings(methods: $methods, local: $local, localSet: $localSet)';
}


}

/// @nodoc
abstract mixin class _$SignInSettingsCopyWith<$Res> implements $SignInSettingsCopyWith<$Res> {
  factory _$SignInSettingsCopyWith(_SignInSettings value, $Res Function(_SignInSettings) _then) = __$SignInSettingsCopyWithImpl;
@override @useResult
$Res call({
 List<SignInMethodRecord> methods, LocalMode local, bool localSet
});




}
/// @nodoc
class __$SignInSettingsCopyWithImpl<$Res>
    implements _$SignInSettingsCopyWith<$Res> {
  __$SignInSettingsCopyWithImpl(this._self, this._then);

  final _SignInSettings _self;
  final $Res Function(_SignInSettings) _then;

/// Create a copy of SignInSettings
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? methods = null,Object? local = null,Object? localSet = null,}) {
  return _then(_SignInSettings(
methods: null == methods ? _self._methods : methods // ignore: cast_nullable_to_non_nullable
as List<SignInMethodRecord>,local: null == local ? _self.local : local // ignore: cast_nullable_to_non_nullable
as LocalMode,localSet: null == localSet ? _self.localSet : localSet // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc
mixin _$SignInTestStep {

/// Null: a step this client does not know ([name] says which).
 SignInStepKind? get kind; String get name; SignInStepState get state; int get ms; String get detail;
/// Create a copy of SignInTestStep
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInTestStepCopyWith<SignInTestStep> get copyWith => _$SignInTestStepCopyWithImpl<SignInTestStep>(this as SignInTestStep, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInTestStep;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInTestStep&&(identical(other.kind, _this.kind) || other.kind == _this.kind)&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.state, _this.state) || other.state == _this.state)&&(identical(other.ms, _this.ms) || other.ms == _this.ms)&&(identical(other.detail, _this.detail) || other.detail == _this.detail));
}


@override
int get hashCode {
  final _this = this as SignInTestStep;
  return Object.hash(runtimeType,_this.kind,_this.name,_this.state,_this.ms,_this.detail);
}

@override
String toString() {
  final _this = this as SignInTestStep;
  return 'SignInTestStep(kind: ${_this.kind}, name: ${_this.name}, state: ${_this.state}, ms: ${_this.ms}, detail: ${_this.detail})';
}


}

/// @nodoc
abstract mixin class $SignInTestStepCopyWith<$Res>  {
  factory $SignInTestStepCopyWith(SignInTestStep value, $Res Function(SignInTestStep) _then) = _$SignInTestStepCopyWithImpl;
@useResult
$Res call({
 SignInStepKind? kind, String name, SignInStepState state, int ms, String detail
});




}
/// @nodoc
class _$SignInTestStepCopyWithImpl<$Res>
    implements $SignInTestStepCopyWith<$Res> {
  _$SignInTestStepCopyWithImpl(this._self, this._then);

  final SignInTestStep _self;
  final $Res Function(SignInTestStep) _then;

/// Create a copy of SignInTestStep
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? kind = freezed,Object? name = null,Object? state = null,Object? ms = null,Object? detail = null,}) {
  return _then(SignInTestStep(
kind: freezed == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as SignInStepKind?,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as SignInStepState,ms: null == ms ? _self.ms : ms // ignore: cast_nullable_to_non_nullable
as int,detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}


/// Adds pattern-matching-related methods to [SignInTestStep].
extension SignInTestStepPatterns on SignInTestStep {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SignInTestStep value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SignInTestStep() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SignInTestStep value)  $default,){
final _that = this;
switch (_that) {
case _SignInTestStep():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SignInTestStep value)?  $default,){
final _that = this;
switch (_that) {
case _SignInTestStep() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( SignInStepKind? kind,  String name,  SignInStepState state,  int ms,  String detail)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SignInTestStep() when $default != null:
return $default(_that.kind,_that.name,_that.state,_that.ms,_that.detail);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( SignInStepKind? kind,  String name,  SignInStepState state,  int ms,  String detail)  $default,) {final _that = this;
switch (_that) {
case _SignInTestStep():
return $default(_that.kind,_that.name,_that.state,_that.ms,_that.detail);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( SignInStepKind? kind,  String name,  SignInStepState state,  int ms,  String detail)?  $default,) {final _that = this;
switch (_that) {
case _SignInTestStep() when $default != null:
return $default(_that.kind,_that.name,_that.state,_that.ms,_that.detail);case _:
  return null;

}
}

}

/// @nodoc


class _SignInTestStep extends SignInTestStep {
  const _SignInTestStep({required this.kind, required this.name, required this.state, this.ms = 0, this.detail = ''}): super._();
  

/// Null: a step this client does not know ([name] says which).
@override final  SignInStepKind? kind;
@override final  String name;
@override final  SignInStepState state;
@override@JsonKey() final  int ms;
@override@JsonKey() final  String detail;

/// Create a copy of SignInTestStep
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SignInTestStepCopyWith<_SignInTestStep> get copyWith => __$SignInTestStepCopyWithImpl<_SignInTestStep>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SignInTestStep&&(identical(other.kind, kind) || other.kind == kind)&&(identical(other.name, name) || other.name == name)&&(identical(other.state, state) || other.state == state)&&(identical(other.ms, ms) || other.ms == ms)&&(identical(other.detail, detail) || other.detail == detail));
}


@override
int get hashCode {
    return Object.hash(runtimeType,kind,name,state,ms,detail);
}

@override
String toString() {
    return 'SignInTestStep(kind: $kind, name: $name, state: $state, ms: $ms, detail: $detail)';
}


}

/// @nodoc
abstract mixin class _$SignInTestStepCopyWith<$Res> implements $SignInTestStepCopyWith<$Res> {
  factory _$SignInTestStepCopyWith(_SignInTestStep value, $Res Function(_SignInTestStep) _then) = __$SignInTestStepCopyWithImpl;
@override @useResult
$Res call({
 SignInStepKind? kind, String name, SignInStepState state, int ms, String detail
});




}
/// @nodoc
class __$SignInTestStepCopyWithImpl<$Res>
    implements _$SignInTestStepCopyWith<$Res> {
  __$SignInTestStepCopyWithImpl(this._self, this._then);

  final _SignInTestStep _self;
  final $Res Function(_SignInTestStep) _then;

/// Create a copy of SignInTestStep
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? kind = freezed,Object? name = null,Object? state = null,Object? ms = null,Object? detail = null,}) {
  return _then(_SignInTestStep(
kind: freezed == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as SignInStepKind?,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as SignInStepState,ms: null == ms ? _self.ms : ms // ignore: cast_nullable_to_non_nullable
as int,detail: null == detail ? _self.detail : detail // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$SignInTestFound {

 String get name; String get dn; List<String> get groups; List<String> get roles;/// The attribute names the entry holds (those that can hold a secret
/// left out), to map from (ADR 0061).
 List<String> get names;/// The rows of the method's mapping as read for this person.
 List<AttrRead> get attributes;
/// Create a copy of SignInTestFound
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInTestFoundCopyWith<SignInTestFound> get copyWith => _$SignInTestFoundCopyWithImpl<SignInTestFound>(this as SignInTestFound, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInTestFound;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInTestFound&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.dn, _this.dn) || other.dn == _this.dn)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&const DeepCollectionEquality().equals(other.roles, _this.roles)&&const DeepCollectionEquality().equals(other.names, _this.names)&&const DeepCollectionEquality().equals(other.attributes, _this.attributes));
}


@override
int get hashCode {
  final _this = this as SignInTestFound;
  return Object.hash(runtimeType,_this.name,_this.dn,const DeepCollectionEquality().hash(_this.groups),const DeepCollectionEquality().hash(_this.roles),const DeepCollectionEquality().hash(_this.names),const DeepCollectionEquality().hash(_this.attributes));
}

@override
String toString() {
  final _this = this as SignInTestFound;
  return 'SignInTestFound(name: ${_this.name}, dn: ${_this.dn}, groups: ${_this.groups}, roles: ${_this.roles}, names: ${_this.names}, attributes: ${_this.attributes})';
}


}

/// @nodoc
abstract mixin class $SignInTestFoundCopyWith<$Res>  {
  factory $SignInTestFoundCopyWith(SignInTestFound value, $Res Function(SignInTestFound) _then) = _$SignInTestFoundCopyWithImpl;
@useResult
$Res call({
 String name, String dn, List<String> groups, List<String> roles, List<String> names, List<AttrRead> attributes
});




}
/// @nodoc
class _$SignInTestFoundCopyWithImpl<$Res>
    implements $SignInTestFoundCopyWith<$Res> {
  _$SignInTestFoundCopyWithImpl(this._self, this._then);

  final SignInTestFound _self;
  final $Res Function(SignInTestFound) _then;

/// Create a copy of SignInTestFound
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? dn = null,Object? groups = null,Object? roles = null,Object? names = null,Object? attributes = null,}) {
  return _then(SignInTestFound(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,dn: null == dn ? _self.dn : dn // ignore: cast_nullable_to_non_nullable
as String,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,names: null == names ? _self.names : names // ignore: cast_nullable_to_non_nullable
as List<String>,attributes: null == attributes ? _self.attributes : attributes // ignore: cast_nullable_to_non_nullable
as List<AttrRead>,
  ));
}

}


/// Adds pattern-matching-related methods to [SignInTestFound].
extension SignInTestFoundPatterns on SignInTestFound {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SignInTestFound value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SignInTestFound() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SignInTestFound value)  $default,){
final _that = this;
switch (_that) {
case _SignInTestFound():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SignInTestFound value)?  $default,){
final _that = this;
switch (_that) {
case _SignInTestFound() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String name,  String dn,  List<String> groups,  List<String> roles,  List<String> names,  List<AttrRead> attributes)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SignInTestFound() when $default != null:
return $default(_that.name,_that.dn,_that.groups,_that.roles,_that.names,_that.attributes);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String name,  String dn,  List<String> groups,  List<String> roles,  List<String> names,  List<AttrRead> attributes)  $default,) {final _that = this;
switch (_that) {
case _SignInTestFound():
return $default(_that.name,_that.dn,_that.groups,_that.roles,_that.names,_that.attributes);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String name,  String dn,  List<String> groups,  List<String> roles,  List<String> names,  List<AttrRead> attributes)?  $default,) {final _that = this;
switch (_that) {
case _SignInTestFound() when $default != null:
return $default(_that.name,_that.dn,_that.groups,_that.roles,_that.names,_that.attributes);case _:
  return null;

}
}

}

/// @nodoc


class _SignInTestFound implements SignInTestFound {
  const _SignInTestFound({required this.name, required this.dn, required  List<String> groups, required  List<String> roles,  List<String> names = const <String>[],  List<AttrRead> attributes = const <AttrRead>[]}): _groups = groups,_roles = roles,_names = names,_attributes = attributes;
  

@override final  String name;
@override final  String dn;
 final  List<String> _groups;
@override List<String> get groups {
  if (_groups is EqualUnmodifiableListView) return _groups;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groups);
}

 final  List<String> _roles;
@override List<String> get roles {
  if (_roles is EqualUnmodifiableListView) return _roles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roles);
}

/// The attribute names the entry holds (those that can hold a secret
/// left out), to map from (ADR 0061).
 final  List<String> _names;
/// The attribute names the entry holds (those that can hold a secret
/// left out), to map from (ADR 0061).
@override@JsonKey() List<String> get names {
  if (_names is EqualUnmodifiableListView) return _names;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_names);
}

/// The rows of the method's mapping as read for this person.
 final  List<AttrRead> _attributes;
/// The rows of the method's mapping as read for this person.
@override@JsonKey() List<AttrRead> get attributes {
  if (_attributes is EqualUnmodifiableListView) return _attributes;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_attributes);
}


/// Create a copy of SignInTestFound
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SignInTestFoundCopyWith<_SignInTestFound> get copyWith => __$SignInTestFoundCopyWithImpl<_SignInTestFound>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SignInTestFound&&(identical(other.name, name) || other.name == name)&&(identical(other.dn, dn) || other.dn == dn)&&const DeepCollectionEquality().equals(other.groups, _groups)&&const DeepCollectionEquality().equals(other.roles, _roles)&&const DeepCollectionEquality().equals(other.names, _names)&&const DeepCollectionEquality().equals(other.attributes, _attributes));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,dn,const DeepCollectionEquality().hash(_groups),const DeepCollectionEquality().hash(_roles),const DeepCollectionEquality().hash(_names),const DeepCollectionEquality().hash(_attributes));
}

@override
String toString() {
    return 'SignInTestFound(name: $name, dn: $dn, groups: $groups, roles: $roles, names: $names, attributes: $attributes)';
}


}

/// @nodoc
abstract mixin class _$SignInTestFoundCopyWith<$Res> implements $SignInTestFoundCopyWith<$Res> {
  factory _$SignInTestFoundCopyWith(_SignInTestFound value, $Res Function(_SignInTestFound) _then) = __$SignInTestFoundCopyWithImpl;
@override @useResult
$Res call({
 String name, String dn, List<String> groups, List<String> roles, List<String> names, List<AttrRead> attributes
});




}
/// @nodoc
class __$SignInTestFoundCopyWithImpl<$Res>
    implements _$SignInTestFoundCopyWith<$Res> {
  __$SignInTestFoundCopyWithImpl(this._self, this._then);

  final _SignInTestFound _self;
  final $Res Function(_SignInTestFound) _then;

/// Create a copy of SignInTestFound
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? dn = null,Object? groups = null,Object? roles = null,Object? names = null,Object? attributes = null,}) {
  return _then(_SignInTestFound(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,dn: null == dn ? _self.dn : dn // ignore: cast_nullable_to_non_nullable
as String,groups: null == groups ? _self._groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,roles: null == roles ? _self._roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,names: null == names ? _self._names : names // ignore: cast_nullable_to_non_nullable
as List<String>,attributes: null == attributes ? _self._attributes : attributes // ignore: cast_nullable_to_non_nullable
as List<AttrRead>,
  ));
}


}

/// @nodoc
mixin _$SignInTestResult {

 List<SignInTestStep> get steps; SignInTestFound? get found;
/// Create a copy of SignInTestResult
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInTestResultCopyWith<SignInTestResult> get copyWith => _$SignInTestResultCopyWithImpl<SignInTestResult>(this as SignInTestResult, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInTestResult;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInTestResult&&const DeepCollectionEquality().equals(other.steps, _this.steps)&&(identical(other.found, _this.found) || other.found == _this.found));
}


@override
int get hashCode {
  final _this = this as SignInTestResult;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.steps),_this.found);
}

@override
String toString() {
  final _this = this as SignInTestResult;
  return 'SignInTestResult(steps: ${_this.steps}, found: ${_this.found})';
}


}

/// @nodoc
abstract mixin class $SignInTestResultCopyWith<$Res>  {
  factory $SignInTestResultCopyWith(SignInTestResult value, $Res Function(SignInTestResult) _then) = _$SignInTestResultCopyWithImpl;
@useResult
$Res call({
 List<SignInTestStep> steps, SignInTestFound? found
});


$SignInTestFoundCopyWith<$Res>? get found;

}
/// @nodoc
class _$SignInTestResultCopyWithImpl<$Res>
    implements $SignInTestResultCopyWith<$Res> {
  _$SignInTestResultCopyWithImpl(this._self, this._then);

  final SignInTestResult _self;
  final $Res Function(SignInTestResult) _then;

/// Create a copy of SignInTestResult
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? steps = null,Object? found = freezed,}) {
  return _then(SignInTestResult(
steps: null == steps ? _self.steps : steps // ignore: cast_nullable_to_non_nullable
as List<SignInTestStep>,found: freezed == found ? _self.found : found // ignore: cast_nullable_to_non_nullable
as SignInTestFound?,
  ));
}
/// Create a copy of SignInTestResult
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SignInTestFoundCopyWith<$Res>? get found {
    if (_self.found == null) {
    return null;
  }

  return $SignInTestFoundCopyWith<$Res>(_self.found!, (value) {
    return _then(_self.copyWith(found: value));
  });
}
}


/// Adds pattern-matching-related methods to [SignInTestResult].
extension SignInTestResultPatterns on SignInTestResult {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _SignInTestResult value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _SignInTestResult() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _SignInTestResult value)  $default,){
final _that = this;
switch (_that) {
case _SignInTestResult():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _SignInTestResult value)?  $default,){
final _that = this;
switch (_that) {
case _SignInTestResult() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( List<SignInTestStep> steps,  SignInTestFound? found)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _SignInTestResult() when $default != null:
return $default(_that.steps,_that.found);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( List<SignInTestStep> steps,  SignInTestFound? found)  $default,) {final _that = this;
switch (_that) {
case _SignInTestResult():
return $default(_that.steps,_that.found);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( List<SignInTestStep> steps,  SignInTestFound? found)?  $default,) {final _that = this;
switch (_that) {
case _SignInTestResult() when $default != null:
return $default(_that.steps,_that.found);case _:
  return null;

}
}

}

/// @nodoc


class _SignInTestResult extends SignInTestResult {
  const _SignInTestResult({required  List<SignInTestStep> steps, this.found}): _steps = steps,super._();
  

 final  List<SignInTestStep> _steps;
@override List<SignInTestStep> get steps {
  if (_steps is EqualUnmodifiableListView) return _steps;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_steps);
}

@override final  SignInTestFound? found;

/// Create a copy of SignInTestResult
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SignInTestResultCopyWith<_SignInTestResult> get copyWith => __$SignInTestResultCopyWithImpl<_SignInTestResult>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SignInTestResult&&const DeepCollectionEquality().equals(other.steps, _steps)&&(identical(other.found, found) || other.found == found));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_steps),found);
}

@override
String toString() {
    return 'SignInTestResult(steps: $steps, found: $found)';
}


}

/// @nodoc
abstract mixin class _$SignInTestResultCopyWith<$Res> implements $SignInTestResultCopyWith<$Res> {
  factory _$SignInTestResultCopyWith(_SignInTestResult value, $Res Function(_SignInTestResult) _then) = __$SignInTestResultCopyWithImpl;
@override @useResult
$Res call({
 List<SignInTestStep> steps, SignInTestFound? found
});


@override $SignInTestFoundCopyWith<$Res>? get found;

}
/// @nodoc
class __$SignInTestResultCopyWithImpl<$Res>
    implements _$SignInTestResultCopyWith<$Res> {
  __$SignInTestResultCopyWithImpl(this._self, this._then);

  final _SignInTestResult _self;
  final $Res Function(_SignInTestResult) _then;

/// Create a copy of SignInTestResult
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? steps = null,Object? found = freezed,}) {
  return _then(_SignInTestResult(
steps: null == steps ? _self._steps : steps // ignore: cast_nullable_to_non_nullable
as List<SignInTestStep>,found: freezed == found ? _self.found : found // ignore: cast_nullable_to_non_nullable
as SignInTestFound?,
  ));
}

/// Create a copy of SignInTestResult
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SignInTestFoundCopyWith<$Res>? get found {
    if (_self.found == null) {
    return null;
  }

  return $SignInTestFoundCopyWith<$Res>(_self.found!, (value) {
    return _then(_self.copyWith(found: value));
  });
}
}

/// @nodoc
mixin _$AccessRequest {

 String get id; String get user; String get message;/// Seconds since the Unix epoch.
 int get at; AccessRequestState get state; String? get answeredBy; int? get answeredAt;/// The role given.
 String? get role;/// When the role ends; null: no end.
 int? get until;/// The sign-in method of the person, and the groups it sent (the admin
/// list only).
 String? get source; List<String> get groups;
/// Create a copy of AccessRequest
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AccessRequestCopyWith<AccessRequest> get copyWith => _$AccessRequestCopyWithImpl<AccessRequest>(this as AccessRequest, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AccessRequest;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AccessRequest&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.user, _this.user) || other.user == _this.user)&&(identical(other.message, _this.message) || other.message == _this.message)&&(identical(other.at, _this.at) || other.at == _this.at)&&(identical(other.state, _this.state) || other.state == _this.state)&&(identical(other.answeredBy, _this.answeredBy) || other.answeredBy == _this.answeredBy)&&(identical(other.answeredAt, _this.answeredAt) || other.answeredAt == _this.answeredAt)&&(identical(other.role, _this.role) || other.role == _this.role)&&(identical(other.until, _this.until) || other.until == _this.until)&&(identical(other.source, _this.source) || other.source == _this.source)&&const DeepCollectionEquality().equals(other.groups, _this.groups));
}


@override
int get hashCode {
  final _this = this as AccessRequest;
  return Object.hash(runtimeType,_this.id,_this.user,_this.message,_this.at,_this.state,_this.answeredBy,_this.answeredAt,_this.role,_this.until,_this.source,const DeepCollectionEquality().hash(_this.groups));
}

@override
String toString() {
  final _this = this as AccessRequest;
  return 'AccessRequest(id: ${_this.id}, user: ${_this.user}, message: ${_this.message}, at: ${_this.at}, state: ${_this.state}, answeredBy: ${_this.answeredBy}, answeredAt: ${_this.answeredAt}, role: ${_this.role}, until: ${_this.until}, source: ${_this.source}, groups: ${_this.groups})';
}


}

/// @nodoc
abstract mixin class $AccessRequestCopyWith<$Res>  {
  factory $AccessRequestCopyWith(AccessRequest value, $Res Function(AccessRequest) _then) = _$AccessRequestCopyWithImpl;
@useResult
$Res call({
 String id, String user, String message, int at, AccessRequestState state, String? answeredBy, int? answeredAt, String? role, int? until, String? source, List<String> groups
});




}
/// @nodoc
class _$AccessRequestCopyWithImpl<$Res>
    implements $AccessRequestCopyWith<$Res> {
  _$AccessRequestCopyWithImpl(this._self, this._then);

  final AccessRequest _self;
  final $Res Function(AccessRequest) _then;

/// Create a copy of AccessRequest
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? user = null,Object? message = null,Object? at = null,Object? state = null,Object? answeredBy = freezed,Object? answeredAt = freezed,Object? role = freezed,Object? until = freezed,Object? source = freezed,Object? groups = null,}) {
  return _then(AccessRequest(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,user: null == user ? _self.user : user // ignore: cast_nullable_to_non_nullable
as String,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as AccessRequestState,answeredBy: freezed == answeredBy ? _self.answeredBy : answeredBy // ignore: cast_nullable_to_non_nullable
as String?,answeredAt: freezed == answeredAt ? _self.answeredAt : answeredAt // ignore: cast_nullable_to_non_nullable
as int?,role: freezed == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String?,until: freezed == until ? _self.until : until // ignore: cast_nullable_to_non_nullable
as int?,source: freezed == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}

}


/// Adds pattern-matching-related methods to [AccessRequest].
extension AccessRequestPatterns on AccessRequest {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _AccessRequest value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _AccessRequest() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _AccessRequest value)  $default,){
final _that = this;
switch (_that) {
case _AccessRequest():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _AccessRequest value)?  $default,){
final _that = this;
switch (_that) {
case _AccessRequest() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String id,  String user,  String message,  int at,  AccessRequestState state,  String? answeredBy,  int? answeredAt,  String? role,  int? until,  String? source,  List<String> groups)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _AccessRequest() when $default != null:
return $default(_that.id,_that.user,_that.message,_that.at,_that.state,_that.answeredBy,_that.answeredAt,_that.role,_that.until,_that.source,_that.groups);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String id,  String user,  String message,  int at,  AccessRequestState state,  String? answeredBy,  int? answeredAt,  String? role,  int? until,  String? source,  List<String> groups)  $default,) {final _that = this;
switch (_that) {
case _AccessRequest():
return $default(_that.id,_that.user,_that.message,_that.at,_that.state,_that.answeredBy,_that.answeredAt,_that.role,_that.until,_that.source,_that.groups);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String id,  String user,  String message,  int at,  AccessRequestState state,  String? answeredBy,  int? answeredAt,  String? role,  int? until,  String? source,  List<String> groups)?  $default,) {final _that = this;
switch (_that) {
case _AccessRequest() when $default != null:
return $default(_that.id,_that.user,_that.message,_that.at,_that.state,_that.answeredBy,_that.answeredAt,_that.role,_that.until,_that.source,_that.groups);case _:
  return null;

}
}

}

/// @nodoc


class _AccessRequest extends AccessRequest {
  const _AccessRequest({required this.id, required this.user, this.message = '', required this.at, required this.state, this.answeredBy, this.answeredAt, this.role, this.until, this.source,  List<String> groups = const <String>[]}): _groups = groups,super._();
  

@override final  String id;
@override final  String user;
@override@JsonKey() final  String message;
/// Seconds since the Unix epoch.
@override final  int at;
@override final  AccessRequestState state;
@override final  String? answeredBy;
@override final  int? answeredAt;
/// The role given.
@override final  String? role;
/// When the role ends; null: no end.
@override final  int? until;
/// The sign-in method of the person, and the groups it sent (the admin
/// list only).
@override final  String? source;
 final  List<String> _groups;
@override@JsonKey() List<String> get groups {
  if (_groups is EqualUnmodifiableListView) return _groups;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groups);
}


/// Create a copy of AccessRequest
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AccessRequestCopyWith<_AccessRequest> get copyWith => __$AccessRequestCopyWithImpl<_AccessRequest>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AccessRequest&&(identical(other.id, id) || other.id == id)&&(identical(other.user, user) || other.user == user)&&(identical(other.message, message) || other.message == message)&&(identical(other.at, at) || other.at == at)&&(identical(other.state, state) || other.state == state)&&(identical(other.answeredBy, answeredBy) || other.answeredBy == answeredBy)&&(identical(other.answeredAt, answeredAt) || other.answeredAt == answeredAt)&&(identical(other.role, role) || other.role == role)&&(identical(other.until, until) || other.until == until)&&(identical(other.source, source) || other.source == source)&&const DeepCollectionEquality().equals(other.groups, _groups));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,user,message,at,state,answeredBy,answeredAt,role,until,source,const DeepCollectionEquality().hash(_groups));
}

@override
String toString() {
    return 'AccessRequest(id: $id, user: $user, message: $message, at: $at, state: $state, answeredBy: $answeredBy, answeredAt: $answeredAt, role: $role, until: $until, source: $source, groups: $groups)';
}


}

/// @nodoc
abstract mixin class _$AccessRequestCopyWith<$Res> implements $AccessRequestCopyWith<$Res> {
  factory _$AccessRequestCopyWith(_AccessRequest value, $Res Function(_AccessRequest) _then) = __$AccessRequestCopyWithImpl;
@override @useResult
$Res call({
 String id, String user, String message, int at, AccessRequestState state, String? answeredBy, int? answeredAt, String? role, int? until, String? source, List<String> groups
});




}
/// @nodoc
class __$AccessRequestCopyWithImpl<$Res>
    implements _$AccessRequestCopyWith<$Res> {
  __$AccessRequestCopyWithImpl(this._self, this._then);

  final _AccessRequest _self;
  final $Res Function(_AccessRequest) _then;

/// Create a copy of AccessRequest
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? user = null,Object? message = null,Object? at = null,Object? state = null,Object? answeredBy = freezed,Object? answeredAt = freezed,Object? role = freezed,Object? until = freezed,Object? source = freezed,Object? groups = null,}) {
  return _then(_AccessRequest(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,user: null == user ? _self.user : user // ignore: cast_nullable_to_non_nullable
as String,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as AccessRequestState,answeredBy: freezed == answeredBy ? _self.answeredBy : answeredBy // ignore: cast_nullable_to_non_nullable
as String?,answeredAt: freezed == answeredAt ? _self.answeredAt : answeredAt // ignore: cast_nullable_to_non_nullable
as int?,role: freezed == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String?,until: freezed == until ? _self.until : until // ignore: cast_nullable_to_non_nullable
as int?,source: freezed == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self._groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc
mixin _$AccessAsk {

 AccessAskState get state; List<String> get roles; AccessRequest? get request;
/// Create a copy of AccessAsk
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AccessAskCopyWith<AccessAsk> get copyWith => _$AccessAskCopyWithImpl<AccessAsk>(this as AccessAsk, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AccessAsk;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AccessAsk&&(identical(other.state, _this.state) || other.state == _this.state)&&const DeepCollectionEquality().equals(other.roles, _this.roles)&&(identical(other.request, _this.request) || other.request == _this.request));
}


@override
int get hashCode {
  final _this = this as AccessAsk;
  return Object.hash(runtimeType,_this.state,const DeepCollectionEquality().hash(_this.roles),_this.request);
}

@override
String toString() {
  final _this = this as AccessAsk;
  return 'AccessAsk(state: ${_this.state}, roles: ${_this.roles}, request: ${_this.request})';
}


}

/// @nodoc
abstract mixin class $AccessAskCopyWith<$Res>  {
  factory $AccessAskCopyWith(AccessAsk value, $Res Function(AccessAsk) _then) = _$AccessAskCopyWithImpl;
@useResult
$Res call({
 AccessAskState state, List<String> roles, AccessRequest? request
});


$AccessRequestCopyWith<$Res>? get request;

}
/// @nodoc
class _$AccessAskCopyWithImpl<$Res>
    implements $AccessAskCopyWith<$Res> {
  _$AccessAskCopyWithImpl(this._self, this._then);

  final AccessAsk _self;
  final $Res Function(AccessAsk) _then;

/// Create a copy of AccessAsk
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? state = null,Object? roles = null,Object? request = freezed,}) {
  return _then(AccessAsk(
state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as AccessAskState,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,request: freezed == request ? _self.request : request // ignore: cast_nullable_to_non_nullable
as AccessRequest?,
  ));
}
/// Create a copy of AccessAsk
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AccessRequestCopyWith<$Res>? get request {
    if (_self.request == null) {
    return null;
  }

  return $AccessRequestCopyWith<$Res>(_self.request!, (value) {
    return _then(_self.copyWith(request: value));
  });
}
}


/// Adds pattern-matching-related methods to [AccessAsk].
extension AccessAskPatterns on AccessAsk {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _AccessAsk value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _AccessAsk() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _AccessAsk value)  $default,){
final _that = this;
switch (_that) {
case _AccessAsk():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _AccessAsk value)?  $default,){
final _that = this;
switch (_that) {
case _AccessAsk() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( AccessAskState state,  List<String> roles,  AccessRequest? request)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _AccessAsk() when $default != null:
return $default(_that.state,_that.roles,_that.request);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( AccessAskState state,  List<String> roles,  AccessRequest? request)  $default,) {final _that = this;
switch (_that) {
case _AccessAsk():
return $default(_that.state,_that.roles,_that.request);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( AccessAskState state,  List<String> roles,  AccessRequest? request)?  $default,) {final _that = this;
switch (_that) {
case _AccessAsk() when $default != null:
return $default(_that.state,_that.roles,_that.request);case _:
  return null;

}
}

}

/// @nodoc


class _AccessAsk extends AccessAsk {
  const _AccessAsk({required this.state,  List<String> roles = const <String>[], this.request}): _roles = roles,super._();
  

@override final  AccessAskState state;
 final  List<String> _roles;
@override@JsonKey() List<String> get roles {
  if (_roles is EqualUnmodifiableListView) return _roles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roles);
}

@override final  AccessRequest? request;

/// Create a copy of AccessAsk
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AccessAskCopyWith<_AccessAsk> get copyWith => __$AccessAskCopyWithImpl<_AccessAsk>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AccessAsk&&(identical(other.state, state) || other.state == state)&&const DeepCollectionEquality().equals(other.roles, _roles)&&(identical(other.request, request) || other.request == request));
}


@override
int get hashCode {
    return Object.hash(runtimeType,state,const DeepCollectionEquality().hash(_roles),request);
}

@override
String toString() {
    return 'AccessAsk(state: $state, roles: $roles, request: $request)';
}


}

/// @nodoc
abstract mixin class _$AccessAskCopyWith<$Res> implements $AccessAskCopyWith<$Res> {
  factory _$AccessAskCopyWith(_AccessAsk value, $Res Function(_AccessAsk) _then) = __$AccessAskCopyWithImpl;
@override @useResult
$Res call({
 AccessAskState state, List<String> roles, AccessRequest? request
});


@override $AccessRequestCopyWith<$Res>? get request;

}
/// @nodoc
class __$AccessAskCopyWithImpl<$Res>
    implements _$AccessAskCopyWith<$Res> {
  __$AccessAskCopyWithImpl(this._self, this._then);

  final _AccessAsk _self;
  final $Res Function(_AccessAsk) _then;

/// Create a copy of AccessAsk
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? state = null,Object? roles = null,Object? request = freezed,}) {
  return _then(_AccessAsk(
state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as AccessAskState,roles: null == roles ? _self._roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,request: freezed == request ? _self.request : request // ignore: cast_nullable_to_non_nullable
as AccessRequest?,
  ));
}

/// Create a copy of AccessAsk
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AccessRequestCopyWith<$Res>? get request {
    if (_self.request == null) {
    return null;
  }

  return $AccessRequestCopyWith<$Res>(_self.request!, (value) {
    return _then(_self.copyWith(request: value));
  });
}
}

/// @nodoc
mixin _$HandRole {

 String get role;/// `user:<admin>`.
 String get by; int get at;/// When it ends; null: no end.
 int? get until;
/// Create a copy of HandRole
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$HandRoleCopyWith<HandRole> get copyWith => _$HandRoleCopyWithImpl<HandRole>(this as HandRole, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as HandRole;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is HandRole&&(identical(other.role, _this.role) || other.role == _this.role)&&(identical(other.by, _this.by) || other.by == _this.by)&&(identical(other.at, _this.at) || other.at == _this.at)&&(identical(other.until, _this.until) || other.until == _this.until));
}


@override
int get hashCode {
  final _this = this as HandRole;
  return Object.hash(runtimeType,_this.role,_this.by,_this.at,_this.until);
}

@override
String toString() {
  final _this = this as HandRole;
  return 'HandRole(role: ${_this.role}, by: ${_this.by}, at: ${_this.at}, until: ${_this.until})';
}


}

/// @nodoc
abstract mixin class $HandRoleCopyWith<$Res>  {
  factory $HandRoleCopyWith(HandRole value, $Res Function(HandRole) _then) = _$HandRoleCopyWithImpl;
@useResult
$Res call({
 String role, String by, int at, int? until
});




}
/// @nodoc
class _$HandRoleCopyWithImpl<$Res>
    implements $HandRoleCopyWith<$Res> {
  _$HandRoleCopyWithImpl(this._self, this._then);

  final HandRole _self;
  final $Res Function(HandRole) _then;

/// Create a copy of HandRole
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? role = null,Object? by = null,Object? at = null,Object? until = freezed,}) {
  return _then(HandRole(
role: null == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String,by: null == by ? _self.by : by // ignore: cast_nullable_to_non_nullable
as String,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,until: freezed == until ? _self.until : until // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}

}


/// Adds pattern-matching-related methods to [HandRole].
extension HandRolePatterns on HandRole {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _HandRole value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _HandRole() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _HandRole value)  $default,){
final _that = this;
switch (_that) {
case _HandRole():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _HandRole value)?  $default,){
final _that = this;
switch (_that) {
case _HandRole() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String role,  String by,  int at,  int? until)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _HandRole() when $default != null:
return $default(_that.role,_that.by,_that.at,_that.until);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String role,  String by,  int at,  int? until)  $default,) {final _that = this;
switch (_that) {
case _HandRole():
return $default(_that.role,_that.by,_that.at,_that.until);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String role,  String by,  int at,  int? until)?  $default,) {final _that = this;
switch (_that) {
case _HandRole() when $default != null:
return $default(_that.role,_that.by,_that.at,_that.until);case _:
  return null;

}
}

}

/// @nodoc


class _HandRole implements HandRole {
  const _HandRole({required this.role, required this.by, required this.at, this.until});
  

@override final  String role;
/// `user:<admin>`.
@override final  String by;
@override final  int at;
/// When it ends; null: no end.
@override final  int? until;

/// Create a copy of HandRole
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$HandRoleCopyWith<_HandRole> get copyWith => __$HandRoleCopyWithImpl<_HandRole>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _HandRole&&(identical(other.role, role) || other.role == role)&&(identical(other.by, by) || other.by == by)&&(identical(other.at, at) || other.at == at)&&(identical(other.until, until) || other.until == until));
}


@override
int get hashCode {
    return Object.hash(runtimeType,role,by,at,until);
}

@override
String toString() {
    return 'HandRole(role: $role, by: $by, at: $at, until: $until)';
}


}

/// @nodoc
abstract mixin class _$HandRoleCopyWith<$Res> implements $HandRoleCopyWith<$Res> {
  factory _$HandRoleCopyWith(_HandRole value, $Res Function(_HandRole) _then) = __$HandRoleCopyWithImpl;
@override @useResult
$Res call({
 String role, String by, int at, int? until
});




}
/// @nodoc
class __$HandRoleCopyWithImpl<$Res>
    implements _$HandRoleCopyWith<$Res> {
  __$HandRoleCopyWithImpl(this._self, this._then);

  final _HandRole _self;
  final $Res Function(_HandRole) _then;

/// Create a copy of HandRole
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? role = null,Object? by = null,Object? at = null,Object? until = freezed,}) {
  return _then(_HandRole(
role: null == role ? _self.role : role // ignore: cast_nullable_to_non_nullable
as String,by: null == by ? _self.by : by // ignore: cast_nullable_to_non_nullable
as String,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as int,until: freezed == until ? _self.until : until // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

/// @nodoc
mixin _$GatewayUserDetail {

 String get name; bool get disabled;/// The roles in force now (groups and by hand).
 List<String> get roles; int get devices;/// `local`, or the id of a sign-in method.
 String get source; String? get sourceLabel;/// Null for a local account and for a method that was removed;
/// [SourceKind.unknown] for a kind this client does not know.
 SourceKind? get sourceKind; String? get subject; List<String> get groups; List<String> get groupRoles;/// The last sign-in and the last re-check, seconds since the Unix
/// epoch; null for a local account.
 int? get signedIn; int? get checked; List<HandRole> get byHand;/// The identity attributes the gateway holds for the person now
/// (ADR 0061), when they were read, and how they stand.
 Map<String, IdentityAttr> get attrs; int? get attrsAt; AttrState get attrsState;
/// Create a copy of GatewayUserDetail
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$GatewayUserDetailCopyWith<GatewayUserDetail> get copyWith => _$GatewayUserDetailCopyWithImpl<GatewayUserDetail>(this as GatewayUserDetail, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as GatewayUserDetail;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is GatewayUserDetail&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.disabled, _this.disabled) || other.disabled == _this.disabled)&&const DeepCollectionEquality().equals(other.roles, _this.roles)&&(identical(other.devices, _this.devices) || other.devices == _this.devices)&&(identical(other.source, _this.source) || other.source == _this.source)&&(identical(other.sourceLabel, _this.sourceLabel) || other.sourceLabel == _this.sourceLabel)&&(identical(other.sourceKind, _this.sourceKind) || other.sourceKind == _this.sourceKind)&&(identical(other.subject, _this.subject) || other.subject == _this.subject)&&const DeepCollectionEquality().equals(other.groups, _this.groups)&&const DeepCollectionEquality().equals(other.groupRoles, _this.groupRoles)&&(identical(other.signedIn, _this.signedIn) || other.signedIn == _this.signedIn)&&(identical(other.checked, _this.checked) || other.checked == _this.checked)&&const DeepCollectionEquality().equals(other.byHand, _this.byHand)&&const DeepCollectionEquality().equals(other.attrs, _this.attrs)&&(identical(other.attrsAt, _this.attrsAt) || other.attrsAt == _this.attrsAt)&&(identical(other.attrsState, _this.attrsState) || other.attrsState == _this.attrsState));
}


@override
int get hashCode {
  final _this = this as GatewayUserDetail;
  return Object.hash(runtimeType,_this.name,_this.disabled,const DeepCollectionEquality().hash(_this.roles),_this.devices,_this.source,_this.sourceLabel,_this.sourceKind,_this.subject,const DeepCollectionEquality().hash(_this.groups),const DeepCollectionEquality().hash(_this.groupRoles),_this.signedIn,_this.checked,const DeepCollectionEquality().hash(_this.byHand),const DeepCollectionEquality().hash(_this.attrs),_this.attrsAt,_this.attrsState);
}

@override
String toString() {
  final _this = this as GatewayUserDetail;
  return 'GatewayUserDetail(name: ${_this.name}, disabled: ${_this.disabled}, roles: ${_this.roles}, devices: ${_this.devices}, source: ${_this.source}, sourceLabel: ${_this.sourceLabel}, sourceKind: ${_this.sourceKind}, subject: ${_this.subject}, groups: ${_this.groups}, groupRoles: ${_this.groupRoles}, signedIn: ${_this.signedIn}, checked: ${_this.checked}, byHand: ${_this.byHand}, attrs: ${_this.attrs}, attrsAt: ${_this.attrsAt}, attrsState: ${_this.attrsState})';
}


}

/// @nodoc
abstract mixin class $GatewayUserDetailCopyWith<$Res>  {
  factory $GatewayUserDetailCopyWith(GatewayUserDetail value, $Res Function(GatewayUserDetail) _then) = _$GatewayUserDetailCopyWithImpl;
@useResult
$Res call({
 String name, bool disabled, List<String> roles, int devices, String source, String? sourceLabel, SourceKind? sourceKind, String? subject, List<String> groups, List<String> groupRoles, int? signedIn, int? checked, List<HandRole> byHand, Map<String, IdentityAttr> attrs, int? attrsAt, AttrState attrsState
});




}
/// @nodoc
class _$GatewayUserDetailCopyWithImpl<$Res>
    implements $GatewayUserDetailCopyWith<$Res> {
  _$GatewayUserDetailCopyWithImpl(this._self, this._then);

  final GatewayUserDetail _self;
  final $Res Function(GatewayUserDetail) _then;

/// Create a copy of GatewayUserDetail
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? disabled = null,Object? roles = null,Object? devices = null,Object? source = null,Object? sourceLabel = freezed,Object? sourceKind = freezed,Object? subject = freezed,Object? groups = null,Object? groupRoles = null,Object? signedIn = freezed,Object? checked = freezed,Object? byHand = null,Object? attrs = null,Object? attrsAt = freezed,Object? attrsState = null,}) {
  return _then(GatewayUserDetail(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,disabled: null == disabled ? _self.disabled : disabled // ignore: cast_nullable_to_non_nullable
as bool,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as int,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String,sourceLabel: freezed == sourceLabel ? _self.sourceLabel : sourceLabel // ignore: cast_nullable_to_non_nullable
as String?,sourceKind: freezed == sourceKind ? _self.sourceKind : sourceKind // ignore: cast_nullable_to_non_nullable
as SourceKind?,subject: freezed == subject ? _self.subject : subject // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,groupRoles: null == groupRoles ? _self.groupRoles : groupRoles // ignore: cast_nullable_to_non_nullable
as List<String>,signedIn: freezed == signedIn ? _self.signedIn : signedIn // ignore: cast_nullable_to_non_nullable
as int?,checked: freezed == checked ? _self.checked : checked // ignore: cast_nullable_to_non_nullable
as int?,byHand: null == byHand ? _self.byHand : byHand // ignore: cast_nullable_to_non_nullable
as List<HandRole>,attrs: null == attrs ? _self.attrs : attrs // ignore: cast_nullable_to_non_nullable
as Map<String, IdentityAttr>,attrsAt: freezed == attrsAt ? _self.attrsAt : attrsAt // ignore: cast_nullable_to_non_nullable
as int?,attrsState: null == attrsState ? _self.attrsState : attrsState // ignore: cast_nullable_to_non_nullable
as AttrState,
  ));
}

}


/// Adds pattern-matching-related methods to [GatewayUserDetail].
extension GatewayUserDetailPatterns on GatewayUserDetail {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>(TResult Function( _GatewayUserDetail value)?  $default,{required TResult orElse(),}){
final _that = this;
switch (_that) {
case _GatewayUserDetail() when $default != null:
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

@optionalTypeArgs TResult map<TResult extends Object?>(TResult Function( _GatewayUserDetail value)  $default,){
final _that = this;
switch (_that) {
case _GatewayUserDetail():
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>(TResult? Function( _GatewayUserDetail value)?  $default,){
final _that = this;
switch (_that) {
case _GatewayUserDetail() when $default != null:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>(TResult Function( String name,  bool disabled,  List<String> roles,  int devices,  String source,  String? sourceLabel,  SourceKind? sourceKind,  String? subject,  List<String> groups,  List<String> groupRoles,  int? signedIn,  int? checked,  List<HandRole> byHand,  Map<String, IdentityAttr> attrs,  int? attrsAt,  AttrState attrsState)?  $default,{required TResult orElse(),}) {final _that = this;
switch (_that) {
case _GatewayUserDetail() when $default != null:
return $default(_that.name,_that.disabled,_that.roles,_that.devices,_that.source,_that.sourceLabel,_that.sourceKind,_that.subject,_that.groups,_that.groupRoles,_that.signedIn,_that.checked,_that.byHand,_that.attrs,_that.attrsAt,_that.attrsState);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>(TResult Function( String name,  bool disabled,  List<String> roles,  int devices,  String source,  String? sourceLabel,  SourceKind? sourceKind,  String? subject,  List<String> groups,  List<String> groupRoles,  int? signedIn,  int? checked,  List<HandRole> byHand,  Map<String, IdentityAttr> attrs,  int? attrsAt,  AttrState attrsState)  $default,) {final _that = this;
switch (_that) {
case _GatewayUserDetail():
return $default(_that.name,_that.disabled,_that.roles,_that.devices,_that.source,_that.sourceLabel,_that.sourceKind,_that.subject,_that.groups,_that.groupRoles,_that.signedIn,_that.checked,_that.byHand,_that.attrs,_that.attrsAt,_that.attrsState);case _:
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>(TResult? Function( String name,  bool disabled,  List<String> roles,  int devices,  String source,  String? sourceLabel,  SourceKind? sourceKind,  String? subject,  List<String> groups,  List<String> groupRoles,  int? signedIn,  int? checked,  List<HandRole> byHand,  Map<String, IdentityAttr> attrs,  int? attrsAt,  AttrState attrsState)?  $default,) {final _that = this;
switch (_that) {
case _GatewayUserDetail() when $default != null:
return $default(_that.name,_that.disabled,_that.roles,_that.devices,_that.source,_that.sourceLabel,_that.sourceKind,_that.subject,_that.groups,_that.groupRoles,_that.signedIn,_that.checked,_that.byHand,_that.attrs,_that.attrsAt,_that.attrsState);case _:
  return null;

}
}

}

/// @nodoc


class _GatewayUserDetail extends GatewayUserDetail {
  const _GatewayUserDetail({required this.name, this.disabled = false, required  List<String> roles, this.devices = 0, required this.source, this.sourceLabel, this.sourceKind, this.subject,  List<String> groups = const <String>[],  List<String> groupRoles = const <String>[], this.signedIn, this.checked,  List<HandRole> byHand = const <HandRole>[],  Map<String, IdentityAttr> attrs = const <String, IdentityAttr>{}, this.attrsAt, this.attrsState = AttrState.none}): _roles = roles,_groups = groups,_groupRoles = groupRoles,_byHand = byHand,_attrs = attrs,super._();
  

@override final  String name;
@override@JsonKey() final  bool disabled;
/// The roles in force now (groups and by hand).
 final  List<String> _roles;
/// The roles in force now (groups and by hand).
@override List<String> get roles {
  if (_roles is EqualUnmodifiableListView) return _roles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_roles);
}

@override@JsonKey() final  int devices;
/// `local`, or the id of a sign-in method.
@override final  String source;
@override final  String? sourceLabel;
/// Null for a local account and for a method that was removed;
/// [SourceKind.unknown] for a kind this client does not know.
@override final  SourceKind? sourceKind;
@override final  String? subject;
 final  List<String> _groups;
@override@JsonKey() List<String> get groups {
  if (_groups is EqualUnmodifiableListView) return _groups;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groups);
}

 final  List<String> _groupRoles;
@override@JsonKey() List<String> get groupRoles {
  if (_groupRoles is EqualUnmodifiableListView) return _groupRoles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_groupRoles);
}

/// The last sign-in and the last re-check, seconds since the Unix
/// epoch; null for a local account.
@override final  int? signedIn;
@override final  int? checked;
 final  List<HandRole> _byHand;
@override@JsonKey() List<HandRole> get byHand {
  if (_byHand is EqualUnmodifiableListView) return _byHand;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_byHand);
}

/// The identity attributes the gateway holds for the person now
/// (ADR 0061), when they were read, and how they stand.
 final  Map<String, IdentityAttr> _attrs;
/// The identity attributes the gateway holds for the person now
/// (ADR 0061), when they were read, and how they stand.
@override@JsonKey() Map<String, IdentityAttr> get attrs {
  if (_attrs is EqualUnmodifiableMapView) return _attrs;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableMapView(_attrs);
}

@override final  int? attrsAt;
@override@JsonKey() final  AttrState attrsState;

/// Create a copy of GatewayUserDetail
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$GatewayUserDetailCopyWith<_GatewayUserDetail> get copyWith => __$GatewayUserDetailCopyWithImpl<_GatewayUserDetail>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _GatewayUserDetail&&(identical(other.name, name) || other.name == name)&&(identical(other.disabled, disabled) || other.disabled == disabled)&&const DeepCollectionEquality().equals(other.roles, _roles)&&(identical(other.devices, devices) || other.devices == devices)&&(identical(other.source, source) || other.source == source)&&(identical(other.sourceLabel, sourceLabel) || other.sourceLabel == sourceLabel)&&(identical(other.sourceKind, sourceKind) || other.sourceKind == sourceKind)&&(identical(other.subject, subject) || other.subject == subject)&&const DeepCollectionEquality().equals(other.groups, _groups)&&const DeepCollectionEquality().equals(other.groupRoles, _groupRoles)&&(identical(other.signedIn, signedIn) || other.signedIn == signedIn)&&(identical(other.checked, checked) || other.checked == checked)&&const DeepCollectionEquality().equals(other.byHand, _byHand)&&const DeepCollectionEquality().equals(other.attrs, _attrs)&&(identical(other.attrsAt, attrsAt) || other.attrsAt == attrsAt)&&(identical(other.attrsState, attrsState) || other.attrsState == attrsState));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,disabled,const DeepCollectionEquality().hash(_roles),devices,source,sourceLabel,sourceKind,subject,const DeepCollectionEquality().hash(_groups),const DeepCollectionEquality().hash(_groupRoles),signedIn,checked,const DeepCollectionEquality().hash(_byHand),const DeepCollectionEquality().hash(_attrs),attrsAt,attrsState);
}

@override
String toString() {
    return 'GatewayUserDetail(name: $name, disabled: $disabled, roles: $roles, devices: $devices, source: $source, sourceLabel: $sourceLabel, sourceKind: $sourceKind, subject: $subject, groups: $groups, groupRoles: $groupRoles, signedIn: $signedIn, checked: $checked, byHand: $byHand, attrs: $attrs, attrsAt: $attrsAt, attrsState: $attrsState)';
}


}

/// @nodoc
abstract mixin class _$GatewayUserDetailCopyWith<$Res> implements $GatewayUserDetailCopyWith<$Res> {
  factory _$GatewayUserDetailCopyWith(_GatewayUserDetail value, $Res Function(_GatewayUserDetail) _then) = __$GatewayUserDetailCopyWithImpl;
@override @useResult
$Res call({
 String name, bool disabled, List<String> roles, int devices, String source, String? sourceLabel, SourceKind? sourceKind, String? subject, List<String> groups, List<String> groupRoles, int? signedIn, int? checked, List<HandRole> byHand, Map<String, IdentityAttr> attrs, int? attrsAt, AttrState attrsState
});




}
/// @nodoc
class __$GatewayUserDetailCopyWithImpl<$Res>
    implements _$GatewayUserDetailCopyWith<$Res> {
  __$GatewayUserDetailCopyWithImpl(this._self, this._then);

  final _GatewayUserDetail _self;
  final $Res Function(_GatewayUserDetail) _then;

/// Create a copy of GatewayUserDetail
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? disabled = null,Object? roles = null,Object? devices = null,Object? source = null,Object? sourceLabel = freezed,Object? sourceKind = freezed,Object? subject = freezed,Object? groups = null,Object? groupRoles = null,Object? signedIn = freezed,Object? checked = freezed,Object? byHand = null,Object? attrs = null,Object? attrsAt = freezed,Object? attrsState = null,}) {
  return _then(_GatewayUserDetail(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,disabled: null == disabled ? _self.disabled : disabled // ignore: cast_nullable_to_non_nullable
as bool,roles: null == roles ? _self._roles : roles // ignore: cast_nullable_to_non_nullable
as List<String>,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as int,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as String,sourceLabel: freezed == sourceLabel ? _self.sourceLabel : sourceLabel // ignore: cast_nullable_to_non_nullable
as String?,sourceKind: freezed == sourceKind ? _self.sourceKind : sourceKind // ignore: cast_nullable_to_non_nullable
as SourceKind?,subject: freezed == subject ? _self.subject : subject // ignore: cast_nullable_to_non_nullable
as String?,groups: null == groups ? _self._groups : groups // ignore: cast_nullable_to_non_nullable
as List<String>,groupRoles: null == groupRoles ? _self._groupRoles : groupRoles // ignore: cast_nullable_to_non_nullable
as List<String>,signedIn: freezed == signedIn ? _self.signedIn : signedIn // ignore: cast_nullable_to_non_nullable
as int?,checked: freezed == checked ? _self.checked : checked // ignore: cast_nullable_to_non_nullable
as int?,byHand: null == byHand ? _self._byHand : byHand // ignore: cast_nullable_to_non_nullable
as List<HandRole>,attrs: null == attrs ? _self._attrs : attrs // ignore: cast_nullable_to_non_nullable
as Map<String, IdentityAttr>,attrsAt: freezed == attrsAt ? _self.attrsAt : attrsAt // ignore: cast_nullable_to_non_nullable
as int?,attrsState: null == attrsState ? _self.attrsState : attrsState // ignore: cast_nullable_to_non_nullable
as AttrState,
  ));
}


}

// dart format on
