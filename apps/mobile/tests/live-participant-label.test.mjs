import assert from "node:assert/strict";
import { test } from "node:test";
import { participantLabel } from "../src/lib/live/participant-label.ts";

const identity = "12345678-1234-1234-1234-123456789abc";
const label = (person, profile) =>
  participantLabel(person, "أنت", "مشارك", profile);

test("displays the room name and marks the local participant once", () => {
  assert.equal(label({ name: " محمد ", isLocal: true }), "محمد (أنت)");
  assert.equal(label({ name: "سارة", identity }), "سارة");
});

test("handles sessions issued without a display name", () => {
  assert.equal(label({ identity, isLocal: true }, "علي"), "علي (أنت)");
  assert.equal(label({ identity, isLocal: true }), "أنت");
  assert.equal(label({ identity, name: "  " }), "مشارك");
  assert.equal(label({ name: identity }), "مشارك");
  assert.equal(label(undefined), "مشارك");
});
