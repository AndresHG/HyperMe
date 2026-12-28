// History's one audio player (Play on a row and in the details sheet). The audio comes from the
// app's `hyperme-audio` scheme in ranges (home.rs, `serve_audio`), so the page never holds a
// dictation's file; when playing stops the element lets it go, and idle memory is unchanged.

export const player = $state<{ id: number | null; playing: boolean; at: number; length: number; held: boolean }>({
  id: null,
  playing: false,
  at: 0,
  length: 0,
  // A meeting is recorded: nothing plays, since what this page plays would be recorded with it.
  held: false,
});

/** Why nothing plays while it is held. */
export const HELD = 'Nothing plays while a meeting is recorded, or it would be in the recording.';

/** Holds the player while a meeting is recorded, and stops what is playing (spec 1293, R-22). */
export function hold(held: boolean) {
  player.held = held;
  if (held) stop();
}

let audio: HTMLAudioElement | null = null;
// A seek asked for before the audio's length is known: WebKit may drop it, so it waits.
let pending: number | null = null;

/** Where a dictation's audio is served (macOS WebKit's form of a custom scheme). */
export const audioUrl = (id: number) => `hyperme-audio://localhost/${id}`;

function element(): HTMLAudioElement {
  if (audio) return audio;
  const a = new Audio();
  a.preload = 'none';
  a.ontimeupdate = () => (player.at = a.currentTime);
  a.onloadedmetadata = () => {
    player.length = Number.isFinite(a.duration) ? a.duration : player.length;
    if (pending !== null) a.currentTime = pending;
    pending = null;
  };
  a.onpause = () => (player.playing = false);
  a.onplay = () => (player.playing = true);
  a.onended = () => stop();
  a.onerror = () => stop();
  audio = a;
  return a;
}

/** Plays a dictation, or pauses it when it is the one playing. */
export function toggle(id: number, seconds = 0) {
  if (player.held) return;
  const a = element();
  if (player.id === id) {
    if (a.paused) void a.play();
    else a.pause();
    return;
  }
  player.id = id;
  player.at = 0;
  pending = null;
  player.length = seconds;
  a.src = audioUrl(id);
  void a.play().catch(() => stop());
}

/** Jumps to a point of the dictation playing or paused. */
export function seek(seconds: number) {
  if (!audio || player.id === null) return;
  // Just short of the end, so a step forward does not end and reset the player.
  const to = Math.max(0, player.length ? Math.min(player.length - 0.05, seconds) : seconds);
  if (audio.readyState < HTMLMediaElement.HAVE_METADATA) pending = to;
  else audio.currentTime = to;
  player.at = to;
}

/** Stops and frees the audio. */
export function stop() {
  if (audio) {
    audio.pause();
    audio.removeAttribute('src');
    audio.load();
  }
  player.id = null;
  player.playing = false;
  player.at = 0;
}
