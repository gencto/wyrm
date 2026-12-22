/// WYRM client: `list` / `subscribe` as streams, `set`, `invoke`, `meta`,
/// `children`, over the user gateway (WebSocket) or any [FrameTransport]
/// (the FFI binding in `wyrm_ffi` is one).
library;

export 'package:wyrm_core/wyrm_core.dart';

export 'src/agent.dart';
export 'src/agent_types.dart';
export 'src/api.dart';
export 'src/attr_types.dart';
export 'src/frames.dart';
// The gateway client is one class everywhere; its network is `dart:io`,
// and in a browser `fetch` and the browser's WebSocket
// (`src/gateway_net.dart`).
export 'src/gateway.dart';
export 'src/gateway_net.dart';
export 'src/gateway_net_io.dart'
    if (dart.library.js_interop) 'src/gateway_net_web.dart'
    show WebSocketTransport, platformNet;
export 'src/gateway_types.dart';
export 'src/reconnect.dart';
export 'src/sign_in_types.dart';
export 'src/viewer_types.dart';
