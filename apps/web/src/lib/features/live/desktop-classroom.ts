import { LogicalSize, type Window } from "@tauri-apps/api/window";

type ClassroomWindow = Pick<
  Window,
  | "isMaximized"
  | "isAlwaysOnTop"
  | "unmaximize"
  | "maximize"
  | "scaleFactor"
  | "innerSize"
  | "setMinSize"
  | "setSize"
  | "setAlwaysOnTop"
>;

/** Resize the existing media window so the camera and capture session stay in the same WebView. */
export async function pinClassroom(win: ClassroomWindow) {
  const [maximized, onTop, scale] = await Promise.all([
    win.isMaximized(),
    win.isAlwaysOnTop(),
    win.scaleFactor(),
  ]);
  if (maximized) await win.unmaximize();

  let size;
  try {
    size = await win.innerSize();
  } catch (error) {
    if (maximized) await win.maximize();
    throw error;
  }
  const previous = size.toLogical(scale);
  // Main and standalone windows use 760x520, clamped to the available workspace.
  const minSize = new LogicalSize(
    Math.min(760, previous.width),
    Math.min(520, previous.height),
  );

  async function restore() {
    await win.setAlwaysOnTop(onTop);
    await win.setMinSize(minSize);
    await win.setSize(previous);
    if (maximized) await win.maximize();
  }

  try {
    await win.setMinSize(new LogicalSize(360, 260));
    await win.setSize(new LogicalSize(448, 332));
    await win.setAlwaysOnTop(true);
  } catch (error) {
    await restore();
    throw error;
  }
  return restore;
}
