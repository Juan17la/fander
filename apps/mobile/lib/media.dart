// Read-aloud as a media session: keeps narration going with the screen off (media-playback
// foreground service) and gives lock-screen, notification and headset controls.
// The audio itself still comes from the Rust narrator; this only mirrors its state.

import 'package:audio_service/audio_service.dart';
import 'package:audio_session/audio_session.dart';

/// What the open reader does for each control (null when no book is open).
typedef ReadAloudControls = ({
  void Function() play,
  void Function() pause,
  void Function() next,
  void Function() previous,
  void Function() stop,
});

late final ReadAloudHandler media;

Future<void> initMedia() async {
  media = await AudioService.init(
    builder: ReadAloudHandler.new,
    config: const AudioServiceConfig(
      androidNotificationChannelId: 'app.fander.read_aloud',
      androidNotificationChannelName: 'Read aloud',
      androidNotificationIcon: 'drawable/ic_stat_fander',
      // Leave the foreground (and release the plugin's wake lock) on pause and stop, so a paused
      // or stopped reader costs no battery. Its notification then becomes dismissable.
      androidStopForegroundOnPause: true,
    ),
  );
  final session = await AudioSession.instance;
  await session.configure(const AudioSessionConfiguration.speech());
  // Headphones unplugged, or a call / other app takes the audio: pause rather than talk on.
  session.becomingNoisyEventStream.listen((_) => media.controls?.pause());
  session.interruptionEventStream.listen((e) {
    if (e.begin && e.type != AudioInterruptionType.duck) media.controls?.pause();
  });
}

class ReadAloudHandler extends BaseAudioHandler {
  ReadAloudControls? controls;

  @override
  Future<void> play() async => controls?.play();

  @override
  Future<void> pause() async => controls?.pause();

  @override
  Future<void> skipToNext() async => controls?.next();

  @override
  Future<void> skipToPrevious() async => controls?.previous();

  @override
  Future<void> stop() async => controls?.stop();

  /// Shows (or updates) the session: chapter, book and voice, playing or paused.
  Future<void> show({required String chapter, required String book, required String voice, required bool playing, bool preparing = false}) async {
    if (playing) await (await AudioSession.instance).setActive(true);
    mediaItem.add(MediaItem(id: '$book/$chapter', title: chapter, album: book, artist: voice));
    playbackState.add(PlaybackState(
      controls: [MediaControl.skipToPrevious, playing ? MediaControl.pause : MediaControl.play, MediaControl.skipToNext, MediaControl.stop],
      androidCompactActionIndices: const [0, 1, 2],
      systemActions: const {MediaAction.play, MediaAction.pause, MediaAction.skipToNext, MediaAction.skipToPrevious, MediaAction.stop},
      processingState: preparing ? AudioProcessingState.loading : AudioProcessingState.ready,
      playing: playing,
    ));
  }

  /// Ends the session (narration stopped or the book closed); the service leaves the foreground.
  Future<void> hide() async {
    playbackState.add(PlaybackState(processingState: AudioProcessingState.idle, playing: false));
    await (await AudioSession.instance).setActive(false);
  }
}
