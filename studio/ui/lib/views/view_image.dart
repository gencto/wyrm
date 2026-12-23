import 'dart:async';

import 'package:equatable/equatable.dart';
import 'package:extended_image/extended_image.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/typography.dart';
import 'view_style.dart';

/// How a picture fills its area.
enum ViewImageFit {
  /// The whole picture, inside the area.
  contain('contain', BoxFit.contain),

  /// The whole area, the picture cut to it.
  cover('cover', BoxFit.cover),

  /// The whole area, the picture stretched to it.
  fill('fill', BoxFit.fill);

  const ViewImageFit(this.wire, this.fit);

  /// The name in a document.
  final String wire;
  final BoxFit fit;

  /// The fit [name] names; [contain] for anything else.
  static ViewImageFit fromWire(String? name) =>
      values.where((f) => f.wire == name).firstOrNull ?? contain;
}

/// What [ViewImage] draws: the picture at [src], how it fills its area,
/// and how often it is read again.
final class ViewImageVm extends Equatable {
  const ViewImageVm({
    required this.src,
    this.fit = ViewImageFit.contain,
    this.refresh,
  });

  /// An `http` or `https` address; anything else draws the "no picture"
  /// note.
  final String src;
  final ViewImageFit fit;

  /// Read again this often (a camera's snapshot, a rendered chart); null:
  /// once, then from the cache.
  final Duration? refresh;

  /// [src] as an address this part reads; null when it is none.
  Uri? get address => switch (Uri.tryParse(src.trim())) {
    final u?
        when (u.isScheme('http') || u.isScheme('https')) && u.host.isNotEmpty =>
      u,
    _ => null,
  };

  @override
  List<Object?> get props => [src, fit, refresh];
}

/// Makes the provider of the picture at an address kept for an age (a
/// test passes its own, with no network).
typedef ViewImageSource = ImageProvider Function(Uri address, Duration age);

/// `Image` of `wyrm:views` (docs/design/specs/genui-views.md §3.6): a
/// picture from an address, kept in a cache on the disk so it is shown at
/// once the next time and when the address does not answer. With
/// `refresh` it is read again on that period and the new picture replaces
/// the old one without a blank between them. Where the surface may not
/// use the network ([ViewScope.network]) the address stands as text.
class ViewImage extends StatefulWidget {
  const ViewImage({required this.vm, this.source = network, super.key});

  /// How long a picture without `refresh` stays in the cache.
  static const kept = Duration(days: 1);

  /// How long one read may take.
  static const patience = Duration(seconds: 10);

  /// The shortest period a picture is read again on.
  static const quickest = Duration(seconds: 1);

  final ViewImageVm vm;
  final ViewImageSource source;

  /// The picture at [address] over the network, kept on the disk for
  /// [age].
  static ImageProvider network(Uri address, Duration age) =>
      ExtendedNetworkImageProvider(
        '$address',
        cache: true,
        cacheMaxAge: age,
        retries: 1,
        timeLimit: patience,
        printError: false,
      );

  @override
  State<ViewImage> createState() => _ViewImageState();
}

class _ViewImageState extends State<ViewImage> {
  ImageStream? _stream;
  late final _listener = ImageStreamListener(_shown, onError: _failed);
  ImageInfo? _info;
  Timer? _again;
  var _missing = false;
  var _network = true;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final network = ViewScope.networkOf(context);
    if (_stream == null || network != _network) {
      _network = network;
      _start();
    }
  }

  @override
  void didUpdateWidget(ViewImage old) {
    super.didUpdateWidget(old);
    if (old.vm.src != widget.vm.src || old.vm.refresh != widget.vm.refresh) {
      _start();
    }
  }

  /// Reads the picture, and sets the period it is read again on.
  void _start() {
    _again?.cancel();
    _again = null;
    final address = widget.vm.address;
    if (address == null || !_network) {
      _stop();
      setState(() {
        _info?.dispose();
        _info = null;
        _missing = true;
      });
      return;
    }
    final every = switch (widget.vm.refresh) {
      final r? when r < ViewImage.quickest => ViewImage.quickest,
      final r => r,
    };
    _read(address, every);
    if (every != null) {
      _again = Timer.periodic(every, (_) => _read(address, every));
    }
  }

  void _read(Uri address, Duration? every) {
    final provider = widget.source(address, every ?? ViewImage.kept);
    if (every != null) {
      // The picture in memory is the old one: this read asks again.
      unawaited(provider.evict());
    }
    _stop();
    _stream = provider.resolve(createLocalImageConfiguration(context))
      ..addListener(_listener);
  }

  void _stop() {
    _stream?.removeListener(_listener);
    _stream = null;
  }

  void _shown(ImageInfo info, bool sync) {
    if (!mounted) {
      info.dispose();
      return;
    }
    setState(() {
      _info?.dispose();
      _info = info;
      _missing = false;
    });
  }

  void _failed(Object error, StackTrace? stack) {
    // The last picture stays while the address does not answer.
    if (mounted && _info == null) {
      setState(() => _missing = true);
    }
  }

  @override
  void dispose() {
    _again?.cancel();
    _stop();
    _info?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final d = ViewScope.densityOf(context);
    return ClipRRect(
      borderRadius: Radii.card,
      child: switch (_info) {
        final info? => RawImage(
          image: info.image,
          scale: info.scale,
          fit: widget.vm.fit.fit,
        ),
        null => ColoredBox(
          color: c.ground2,
          child: Center(
            child: Text(
              switch (widget.vm.address) {
                final address? when !_network => '$address',
                _ => _missing ? S.current.viewsNoImage : '',
              },
              maxLines: 3,
              overflow: .ellipsis,
              textAlign: .center,
              style: boardText(size: d.type.label, color: c.text4),
            ),
          ),
        ),
      },
    );
  }
}
