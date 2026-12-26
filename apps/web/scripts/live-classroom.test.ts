import { describe, expect, it } from "bun:test";
import { LogicalSize, PhysicalSize } from "@tauri-apps/api/window";
import { pinClassroom } from "../src/lib/features/live/desktop-classroom";

function classroom(maximized = false, pinned = false) {
  const state = {
    maximized,
    pinned,
    width: 1100,
    height: 720,
    minWidth: 760,
    minHeight: 520,
  };
  const win = {
    isAlwaysOnTop: async () => state.pinned,
    isMaximized: async () => state.maximized,
    scaleFactor: async () => 2,
    innerSize: async () => new PhysicalSize(state.width * 2, state.height * 2),
    unmaximize: async () => {
      state.maximized = false;
    },
    maximize: async () => {
      state.maximized = true;
    },
    setAlwaysOnTop: async (value: boolean) => {
      state.pinned = value;
    },
    setMinSize: async ({ width, height }: LogicalSize) => {
      state.minWidth = width;
      state.minHeight = height;
    },
    setSize: async ({ width, height }: LogicalSize) => {
      state.width = width;
      state.height = height;
    },
  };
  return { state, win };
}

describe("Desktop live classroom", () => {
  it("restores the previous logical size on a high-DPI display", async () => {
    const { win, state } = classroom();
    const before = { ...state };
    const restore = await pinClassroom(win);
    expect(state.pinned).toBe(true);
    expect(state.width).toBeLessThan(before.minWidth);
    expect(state.height).toBeLessThan(before.minHeight);
    await restore();
    expect(state).toEqual(before);
  });

  it("retains an existing pin and maximized state", async () => {
    const { win, state } = classroom(true, true);
    const before = { ...state };
    const restore = await pinClassroom(win);
    expect(state.maximized).toBe(false);
    await restore();
    expect(state).toEqual(before);
  });

  it("rolls back a partial resize if the compositor refuses pinning", async () => {
    const { state, win } = classroom(true);
    const before = { ...state };
    win.setAlwaysOnTop = async (value) => {
      if (value) throw new Error("Pinning denied");
      state.pinned = false;
    };
    await expect(pinClassroom(win)).rejects.toThrow("Pinning denied");
    expect(state).toEqual(before);
  });

  it("does not lock a small monitor to a larger minimum size", async () => {
    const { state, win } = classroom();
    state.width = state.minWidth = 640;
    state.height = state.minHeight = 460;
    const before = { ...state };
    const restore = await pinClassroom(win);
    await restore();
    expect(state).toEqual(before);
  });
});
