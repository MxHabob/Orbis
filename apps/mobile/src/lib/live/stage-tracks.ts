import { Track } from "livekit-client";

interface StageTrack {
  participant: { identity: string; isLocal: boolean };
  source: Track.Source;
}

export function selectStageTracks<T extends StageTrack>(
  tracks: readonly T[],
  pinnedKey: string | null,
  showCamera: boolean,
) {
  const orderedTracks: T[] = [];
  let pinned: T | undefined;
  let firstShare: T | undefined;
  let remoteCamera: T | undefined;
  let localCamera: T | undefined;

  for (const track of tracks) {
    const { participant, source } = track;
    const screen = source === Track.Source.ScreenShare;
    // Never feed the local display capture back into the captured surface.
    if (participant.isLocal && (screen || !showCamera)) continue;
    if (screen) firstShare ??= track;
    else if (participant.isLocal) localCamera ??= track;
    else remoteCamera ??= track;
    if (pinnedKey === `${participant.identity}-${source}`) pinned = track;
    orderedTracks.push(track);
  }

  const primary = pinned ?? firstShare;
  if (primary && orderedTracks[0] !== primary) {
    orderedTracks.splice(orderedTracks.indexOf(primary), 1);
    orderedTracks.unshift(primary);
  }

  const pipTrack =
    pinned && !pinned.participant.isLocal
      ? pinned
      : (firstShare ?? remoteCamera ?? localCamera);
  return { orderedTracks, pipTrack };
}
