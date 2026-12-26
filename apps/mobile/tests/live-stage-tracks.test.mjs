import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { Track } from "livekit-client";
import { selectStageTracks } from "../src/lib/live/stage-tracks.ts";

const camera = Track.Source.Camera;
const screen = Track.Source.ScreenShare;
const me = { identity: "me", isLocal: true };
const peer = { identity: "peer", isLocal: false };
const selfView = { participant: me, source: camera };
const capture = { participant: me, source: screen };
const speaker = { participant: peer, source: camera };
const slides = { participant: peer, source: screen };
const tracks = Object.freeze([selfView, speaker, capture, slides]);

describe("live classroom video selection", () => {
  test("prioritizes a remote presentation and preserves camera order", () => {
    const { orderedTracks, pipTrack } = selectStageTracks(tracks, null, true);
    assert.deepEqual(orderedTracks, [slides, selfView, speaker]);
    assert.equal(pipTrack, slides);
  });

  test("honors an explicit remote pin in both layouts", () => {
    const result = selectStageTracks(tracks, "peer-camera", false);
    assert.deepEqual(result.orderedTracks, [speaker, slides]);
    assert.equal(result.pipTrack, speaker);
  });

  test("local pins do not replace remote content in the floating window", () => {
    const result = selectStageTracks(tracks, "me-camera", true);
    assert.equal(result.orderedTracks[0], selfView);
    assert.equal(result.pipTrack, slides);
  });

  test("falls back when a participant leaves or turns off their camera", () => {
    const result = selectStageTracks([selfView, speaker], "gone-camera", false);
    assert.deepEqual(result.orderedTracks, [speaker]);
    assert.equal(result.pipTrack, speaker);
  });

  test("never renders the local screen inside its own capture", () => {
    const result = selectStageTracks([capture], "me-screen_share", true);
    assert.deepEqual(result.orderedTracks, []);
    assert.equal(result.pipTrack, undefined);
  });
});
