import 'dart:typed_data';

import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// How the identity attributes of a person stand (ADR 0061 §2.5).
enum AttrStanding {
  /// Read when [IdentityAttrsVm.readAt] says.
  fresh,

  /// The last read failed: the values are from [IdentityAttrsVm.readAt].
  stale,

  /// No values yet: a read runs.
  loading,

  /// No values, and no way to read them now.
  unavailable;

  /// The words under the values; null when the time says it all.
  String? get note => switch (this) {
    fresh => null,
    stale => S.current.attrsStale,
    loading => S.current.attrsLoading,
    unavailable => S.current.attrsUnavailable,
  };

  Tone get tone => switch (this) {
    fresh => Tone.neutral,
    stale || loading => Tone.warn,
    unavailable => Tone.neutral,
  };
}

/// One attribute value, typed: `ui` words it.
sealed class AttrShownVm extends Equatable {
  const AttrShownVm();
}

final class AttrTextVm extends AttrShownVm {
  const AttrTextVm(this.text);

  final String text;

  @override
  List<Object?> get props => [text];
}

final class AttrListVm extends AttrShownVm {
  const AttrListVm(this.items);

  final List<String> items;

  @override
  List<Object?> get props => [items];
}

final class AttrFlagVm extends AttrShownVm {
  const AttrFlagVm({required this.on});

  final bool on;

  @override
  List<Object?> get props => [on];
}

final class AttrNumberVm extends AttrShownVm {
  const AttrNumberVm(this.number);

  final num number;

  @override
  List<Object?> get props => [number];
}

/// A photo: drawn from its bytes, never fetched.
final class AttrImageVm extends AttrShownVm {
  const AttrImageVm(this.bytes);

  final Uint8List bytes;

  @override
  List<Object?> get props => [bytes];
}

/// One mapped attribute: its WYRM name and its value.
final class IdentityAttrVm extends Equatable {
  const IdentityAttrVm({required this.name, required this.value});

  final String name;
  final AttrShownVm value;

  @override
  List<Object?> get props => [name, value];
}

/// What [IdentityAttrs] draws: the attributes the gateway holds for one
/// person, where they come from and when they were read.
final class IdentityAttrsVm extends Equatable {
  const IdentityAttrsVm({
    required this.attrs,
    required this.standing,
    this.from = '',
    this.readAt,
  });

  final List<IdentityAttrVm> attrs;
  final AttrStanding standing;

  /// The label of the sign-in method they come from.
  final String from;
  final DateTime? readAt;

  @override
  List<Object?> get props => [attrs, standing, from, readAt];
}

/// The identity attributes of a person (ADR 0061 §2.9): name and value in
/// two columns, a photo drawn from its bytes, and a line that says where
/// they come from, when they were read and that they live in memory only.
/// Values are text: nothing in them is a link or markup.
class IdentityAttrs extends StatelessWidget {
  const IdentityAttrs({required this.vm, super.key});

  final IdentityAttrsVm vm;

  /// [v] in words; a photo has none (it is drawn).
  static String word(AttrShownVm v) => switch (v) {
    AttrTextVm(:final text) => text,
    AttrListVm(:final items) => items.join(', '),
    AttrFlagVm(:final on) => on ? S.current.attrYes : S.current.attrNo,
    AttrNumberVm(:final number) => '$number',
    AttrImageVm() => '',
  };

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final label = TextStyle(fontSize: FontSizes.md, color: c.text4);
    final value = TextStyle(fontSize: FontSizes.md, color: c.text1);
    final note = vm.standing.note;
    final at = vm.readAt;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        for (final a in vm.attrs)
          Row(
            crossAxisAlignment: .start,
            children: [
              SizedBox(
                width: AppSizes.factLabel,
                child: Text(a.name, style: label),
              ),
              Expanded(
                child: switch (a.value) {
                  AttrImageVm(:final bytes) => Align(
                    alignment: .centerLeft,
                    child: ClipRRect(
                      borderRadius: Radii.card,
                      child: Image.memory(
                        bytes,
                        width: AppSizes.attrPhoto,
                        height: AppSizes.attrPhoto,
                        fit: BoxFit.cover,
                        gaplessPlayback: true,
                        errorBuilder: (_, _, _) => Text(
                          S.current.attrPhotoUnreadable,
                          style: label,
                        ),
                      ),
                    ),
                  ),
                  final v => SelectableText(word(v), style: value),
                },
              ),
            ],
          ),
        if (note != null)
          Notice(
            vm: NoticeVm(message: note, tone: vm.standing.tone),
          ),
        Text(
          switch (at) {
            final t? when vm.from.isNotEmpty => S.current.attrsReadFrom(
              vm.from,
              Formats.dateTime(t),
            ),
            final t? => S.current.attrsRead(Formats.dateTime(t)),
            null => S.current.attrsMemoryOnly,
          },
          style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
        ),
      ],
    );
  }
}
