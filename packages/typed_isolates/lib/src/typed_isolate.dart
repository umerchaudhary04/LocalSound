import 'dart:async';
import 'dart:isolate';

/// Entrypoint signature executed inside the background Dart worker isolate.
typedef TypedIsolateEntrypoint<Cmd, Event> = Future<void> Function(Stream<Cmd> commands, void Function(Event event) emit);

/// Pure Dart typed bidirectional wrapper over a single background `Isolate`.
final class TypedIsolate<Cmd, Event> {
  TypedIsolate._({
    required Isolate isolate,
    required SendPort commandPort,
    required ReceivePort eventPort,
    required StreamController<Event> eventsController,
  }) : _isolate = isolate,
       _commandPort = commandPort,
       _eventPort = eventPort,
       _eventsController = eventsController;

  final Isolate _isolate;
  final SendPort _commandPort;
  final ReceivePort _eventPort;
  final StreamController<Event> _eventsController;
  bool _disposed = false;

  /// Stream of typed events emitted by the worker isolate.
  Stream<Event> get events => _eventsController.stream;

  /// Spawns a dedicated background `Isolate` running [entrypoint].
  static Future<TypedIsolate<Cmd, Event>> spawn<Cmd, Event>(
    TypedIsolateEntrypoint<Cmd, Event> entrypoint, {
    String debugName = 'typed_isolate',
  }) async {
    final handshakePort = ReceivePort();
    // Ownership transfers to the returned TypedIsolate instance and is closed in dispose().
    // ignore: close_sinks
    final eventsController = StreamController<Event>.broadcast();

    try {
      final isolate = await Isolate.spawn(
        _isolateBootstrap<Cmd, Event>,
        _BootstrapPayload<Cmd, Event>(mainPort: handshakePort.sendPort, entrypoint: entrypoint),
        debugName: debugName,
      );

      final commandCompleter = Completer<SendPort>();
      late final StreamSubscription<dynamic> subscription;
      subscription = handshakePort.listen(
        (dynamic message) {
          if (!commandCompleter.isCompleted && message is SendPort) {
            commandCompleter.complete(message);
            return;
          }
          if (message is Event) {
            if (!eventsController.isClosed) {
              eventsController.add(message);
            }
          } else if (message is _IsolateErrorEnvelope) {
            if (!eventsController.isClosed) {
              eventsController.addError(StateError(message.error), StackTrace.fromString(message.stackTrace));
            }
          }
        },
        onDone: () {
          unawaited(subscription.cancel());
        },
      );

      final commandPort = await commandCompleter.future;
      return TypedIsolate._(isolate: isolate, commandPort: commandPort, eventPort: handshakePort, eventsController: eventsController);
    } catch (_) {
      handshakePort.close();
      await eventsController.close();
      rethrow;
    }
  }

  /// Dispatches a typed command to the worker isolate.
  void send(Cmd command) {
    if (_disposed) {
      throw StateError('Cannot send command to a disposed TypedIsolate');
    }
    _commandPort.send(command);
  }

  /// Closes the isolate and releases underlying ports.
  Future<void> dispose() async {
    if (_disposed) {
      return;
    }
    _disposed = true;
    _eventPort.close();
    await _eventsController.close();
    _isolate.kill(priority: Isolate.immediate);
  }
}

final class _BootstrapPayload<Cmd, Event> {
  const _BootstrapPayload({required this.mainPort, required this.entrypoint});

  final SendPort mainPort;
  final TypedIsolateEntrypoint<Cmd, Event> entrypoint;
}

final class _IsolateErrorEnvelope {
  const _IsolateErrorEnvelope(this.error, this.stackTrace);

  final String error;
  final String stackTrace;
}

Future<void> _isolateBootstrap<Cmd, Event>(_BootstrapPayload<Cmd, Event> payload) async {
  final commandReceivePort = ReceivePort();
  payload.mainPort.send(commandReceivePort.sendPort);

  final commandController = StreamController<Cmd>();
  final subscription = commandReceivePort.listen(
    (dynamic raw) {
      if (raw is Cmd) {
        commandController.add(raw);
      }
    },
    onDone: () {
      unawaited(commandController.close());
    },
  );

  try {
    await payload.entrypoint(commandController.stream, (Event event) {
      payload.mainPort.send(event);
    });
  } catch (err, st) {
    payload.mainPort.send(_IsolateErrorEnvelope(err.toString(), st.toString()));
  } finally {
    await subscription.cancel();
    commandReceivePort.close();
  }
}
